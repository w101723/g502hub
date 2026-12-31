//! Selective G502 LIGHTSPEED Host mapping. All device I/O runs under DEVICE_OP.
//! Save the exact Host table before muting anything, including across crashes.
use super::{button_count, button_map, logical_button, FEATURE_MOUSE_BUTTON_SPY};
use crate::{config, device::G502Device, hidpp::HidppError, macro_engine};
use crate::features::onboard::{get_onboard_mode, OnboardMode};
use std::sync::atomic::{AtomicU16, Ordering};
use std::path::PathBuf;

type Map = [u8; 16];
const SET_MAPPING: u8 = 4;
#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static OWNED: AtomicU16 = AtomicU16::new(0);

pub fn owns(button: u32) -> bool {
    button < 16 && OWNED.load(Ordering::Acquire) & (1u16 << button) != 0
}

pub fn reset() {
    OWNED.store(0, Ordering::Release);
}

fn invalid(reason: &str) -> HidppError {
    HidppError::Invalid(format!("MouseButtonSpy: {reason}"))
}

fn io(error: impl std::fmt::Display) -> HidppError {
    HidppError::Io(format!("MouseButtonSpy: {error}"))
}

fn unit(report: &[u8]) -> Result<u32, HidppError> {
    // 0x0003 GetDeviceInfo: unit id at payload 1, model ids at 7.
    if report.len() < 18 || report[11..15] != [0x40, 0x7f, 0xc0, 0x8d]
        || report[17] > 2
    {
        return Err(invalid("非已知 G502 LIGHTSPEED，拒绝写入"));
    }
    let id = u32::from_be_bytes([report[5], report[6], report[7], report[8]]);
    if id == 0 || id == u32::MAX {
        return Err(invalid("设备标识无效"));
    }
    Ok(id)
}

fn identity(dev: &G502Device) -> Result<u32, HidppError> {
    unit(&dev.request_long(dev.feature(0x0003)?, 0, &[])?)
}

fn backup(id: u32) -> PathBuf {
    config::config_path().with_file_name(format!("spy-{id:08x}.json"))
}

fn target(mut map: Map, mask: u16) -> Map {
    for slot in 3..11 {
        if mask & (1 << logical_button(slot as u32)) != 0 {
            map[slot] = 0;
        }
    }
    map
}

fn valid(map: &Map) -> bool {
    map[..3] == [1, 2, 3] && map.iter().all(|&v| v <= 16)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Journal {
    unit: u32,
    original: Map,
    before: Map,
    after: Map,
}

impl Journal {
    fn accepts(&self, id: u32, current: Map) -> bool {
        self.unit == id && valid(&self.original)
            && [self.original, self.before, self.after].contains(&current)
            && (0..16).all(|i| {
                current[i] == self.original[i] || ((3..11).contains(&i) && current[i] == 0)
            })
    }

    fn save(&self) -> Result<(), HidppError> {
        use std::io::Write;
        let path = backup(self.unit);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(io)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = std::fs::File::create(&tmp).map_err(io)?;
        f.write_all(&serde_json::to_vec(self).map_err(io)?).map_err(io)?;
        f.sync_all().map_err(io)?;
        std::fs::rename(tmp, path).map_err(io)
    }
}

fn write(dev: &G502Device, index: u8, map: &Map) -> Result<(), HidppError> {
    dev.request_long(index, SET_MAPPING, map)?;
    if button_map(dev, index)? != *map {
        return Err(invalid("映射读回不一致"));
    }
    Ok(())
}

pub fn restore(dev: &G502Device) -> Result<(), HidppError> {
    reconcile(dev, 0)
}

fn reconcile(dev: &G502Device, mask: u16) -> Result<(), HidppError> {
    let id = identity(dev)?;
    let path = backup(id);
    let saved: Option<Journal> = match std::fs::read(&path) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).map_err(io)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(io(e)),
    };
    if saved.is_none() && mask == 0 {
        reset();
        return Ok(());
    }
    if !matches!(get_onboard_mode(dev), Some(Ok(OnboardMode::Host))) {
        return Err(invalid("仅在主机模式下操作映射"));
    }
    let index = dev.feature(FEATURE_MOUSE_BUTTON_SPY)?;
    if button_count(dev, index)? != 11 {
        return Err(invalid("槽位数量不符"));
    }
    let current = button_map(dev, index)?;
    if !valid(&current) || saved.as_ref().is_some_and(|j| !j.accepts(id, current)) {
        return Err(invalid("映射异常或已由其他程序修改，拒绝覆盖"));
    }
    let known = BASELINE.lock().ok().and_then(|b| *b)
        .filter(|(unit, _)| *unit == id).map(|(_, map)| map);
    let original = saved.as_ref().map(|j| j.original).or(known).unwrap_or(current);
    if original != current && saved.is_none() {
        return Err(invalid("切换模式后映射发生变化，暂停接管"));
    }
    let after = target(original, mask);
    if after != current {
        Journal { unit: id, original, before: current, after }.save()?;
        if identity(dev)? != id {
            return Err(invalid("设备已切换"));
        }
        if let Err(e) = write(dev, index, &after) {
            reset();
            // A timeout may happen after a successful SET. Never overwrite an unknown map.
            if identity(dev)? == id && [current, after].contains(&button_map(dev, index)?) {
                write(dev, index, &original)?;
                std::fs::remove_file(&path).map_err(io)?;
            }
            return Err(e);
        }
        macro_engine::mlog(&format!("MouseButtonSpy 硬件接管 mask={mask:#06x}"));
    }
    OWNED.store(mask, Ordering::Release);
    if after == original && (saved.is_some() || after != current) {
        std::fs::remove_file(path).map_err(io)?;
    }
    Ok(())
}

#[cfg(test)]
pub fn set_test_mask(mask: u16) {
    OWNED.store(mask, Ordering::Release);
}

pub fn active() -> bool {
    OWNED.load(Ordering::Acquire) != 0
}

pub fn pending() -> bool {
    active() || config::config_path().parent()
        .and_then(|p| std::fs::read_dir(p).ok())
        .is_some_and(|mut dir| dir.any(|entry| entry.is_ok_and(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with("spy-") && name.ends_with(".json")
        })))
}

// Called only by the menu process. A CLI read or DPI change must never arm capture.
pub fn sync(dev: &G502Device, cfg: &config::Config) -> Result<(), HidppError> {
    super::buttons::configure(&cfg.buttons);
    let mut mask = 0u16;
    if cfg.hardware_capture && cfg.macro_engine_enabled && macro_engine::is_tap_running()
        && cfg.desired_mode == config::DesiredMode::Host
    {
        for key in macro_engine::G_KEYS {
            let bound = cfg.macros.get(key.id).is_some_and(|m| m.enabled && !m.actions.is_empty());
            let special = cfg.buttons.get(key.id).is_some_and(|r| r.usable() &&
                (r.g_shift || r.dpi_shift.is_some() || r.hold_keys.is_some() || !r.long_press.is_empty()));
            if bound || special {
                mask |= 1 << key.default_btn;
            }
        }
    }
    // Avoid re-reading five features on every battery refresh. Always
    // reconcile changed bindings and re-check stable ownership once a minute.
    static CHECK: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if mask != 0 && mask == OWNED.load(Ordering::Acquire)
        && CHECK.lock().is_ok_and(|t| t.is_some_and(|last| last.elapsed().as_secs() < 60)) {
        return Ok(());
    }
    if mask == 0 && !pending() {
        return Ok(());
    }
    if mask != 0 {
        if !matches!(get_onboard_mode(dev), Some(Ok(OnboardMode::Host))) {
            reset();
            return Err(invalid("请先进入主机模式"));
        }
        if let Err(e) = super::start(dev) {
            reset();
            restore(dev)?;
            return Err(e);
        }
    }
    let result = reconcile(dev, mask);
    if result.is_ok() {
        if let Ok(mut last) = CHECK.lock() { *last = Some(std::time::Instant::now()); }
    }
    if result.is_err() {
        reset();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: Map = [1,2,3,4,5,0,0,0,0,6,7,0,0,0,0,0];

    #[test]
    fn all_binding_combinations_preserve_unbound_slots() {
        let map: Map = [1,2,3,4,5,6,7,8,9,10,11,0,0,0,0,0];
        for bits in 0u16..256 {
            let mask = bits << 3;
            let out = target(map, mask);
            assert_eq!(out[..3], map[..3]);
            assert_eq!(out[11..], map[11..]);
            for (i, slot) in [3usize,4,5,6,7,8,10,9].into_iter().enumerate() {
                let expected = if bits & (1 << i) == 0 { map[slot] } else { 0 };
                assert_eq!(out[slot], expected);
            }
            assert_eq!(target(out, mask), out);
        }
    }

    #[test]
    fn protects_primary_and_swaps_tilts() {
        assert_eq!(target(BASE, 7), BASE);
        assert_eq!(target(BASE, 1 << 9)[9..11], [6, 0]);
        assert_eq!(target(BASE, 1 << 10)[9..11], [0, 7]);
        assert_eq!(target(BASE, 1 << 3)[..5], [1,2,3,0,5]);
        assert_eq!(target(BASE, 0), BASE);
    }

    #[test]
    fn recovery_rejects_foreign_or_modified_tables() {
        let j = Journal { unit: 5, original: BASE, before: target(BASE, 8), after: target(BASE, 16) };
        assert!(j.accepts(5, j.before) && j.accepts(5, j.after) && j.accepts(5, BASE));
        assert!(!j.accepts(6, j.after));
        assert!(!j.accepts(5, target(BASE, 24)));
        assert!(!valid(&[0;16]));
    }

    #[test]
    fn checks_device_before_writing() {
        let mut report = [0; 20];
        report[8] = 42;
        report[11..15].copy_from_slice(&[0x40,0x7f,0xc0,0x8d]);
        assert_eq!(unit(&report).unwrap(), 42);
        report[12] = 0x9f;
        assert!(unit(&report).is_err());
        assert!(unit(&report[..5]).is_err());
    }
}

static BASELINE: std::sync::Mutex<Option<(u32, Map)>> = std::sync::Mutex::new(None);

pub fn remember_onboard(dev: &G502Device) {
    if !matches!(get_onboard_mode(dev), Some(Ok(OnboardMode::Onboard))) { return; }
    let read = || -> Option<(u32,Map)> {
        let id = identity(dev).ok()?;
        if backup(id).exists() { return None; }
        let idx = dev.feature(FEATURE_MOUSE_BUTTON_SPY).ok()?;
        let map = button_map(dev, idx).ok()?;
        valid(&map).then_some((id,map))
    };
    if let Ok(mut baseline) = BASELINE.lock() { *baseline = read(); }
}
