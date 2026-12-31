//! Foreground overrides are in memory. Never save a merged Config over the user's defaults.
use crate::{config::{self, Config}, controller, features::{dpi::Dpi, led, mouse_button_spy::capture, onboard, rate}, hidpp::HidppError};
use std::sync::Mutex;

static FRONT: Mutex<String> = Mutex::new(String::new());
static BASE: Mutex<(Option<u16>,Option<u16>)> = Mutex::new((None,None));

fn overlay(mut cfg: Config, bundle: &str) -> Config {
    if let Some(p) = cfg.applications.get(bundle).and_then(|name| cfg.profiles.get(name)) {
        cfg.macros.extend(p.macros.clone());
        cfg.desired_dpi = p.active_dpi.or(cfg.desired_dpi);
        cfg.rate_hz = p.rate_hz.or(cfg.rate_hz);
        if let Some(spec) = &p.led { cfg.led_zones.insert("primary".into(), spec.clone()); }
    }
    cfg
}

pub fn current(cfg: Config) -> Config {
    let bundle = FRONT.lock().map(|b| b.clone()).unwrap_or_default();
    overlay(cfg, &bundle)
}

pub fn remember(dpi: Option<u16>, hz: u16) {
    if let Ok(mut base) = BASE.lock() {
        if base.0.is_none() { base.0 = dpi; }
        if base.1.is_none() && hz > 0 { base.1 = Some(hz); }
    }
}

pub fn activate(bundle: &str) -> anyhow::Result<Option<u16>> {
    let cfg = config::load()?;
    let old = {
        let mut front = FRONT.lock().map_err(|_| anyhow::anyhow!("前台应用锁失败"))?;
        if cfg.applications.get(&*front) == cfg.applications.get(bundle) {
            *front = bundle.to_owned();
            return Ok(None);
        }
        std::mem::replace(&mut *front, bundle.to_owned())
    };
    let before = overlay(cfg.clone(), &old);
    let next = overlay(cfg, bundle);
    crate::macro_engine::update_bindings(next.macros.clone());
    if next.desired_mode != config::DesiredMode::Host { return Ok(None); }
    let change_dpi = before.desired_dpi != next.desired_dpi;
    let change_rate = before.rate_hz != next.rate_hz;
    let change_led = before.led_zones.get("primary") != next.led_zones.get("primary");
    if !(change_dpi || change_rate || change_led || next.hardware_capture) { return Ok(None); }
    let dev = crate::device::get_conn(0)?;
    if change_dpi { controller::temporary_dpi(None)?; }
    Ok(controller::with_device_lock(|| {
        if !matches!(onboard::get_onboard_mode(&dev), Some(Ok(onboard::OnboardMode::Host))) {
            return Ok(None);
        }
        let mut base = BASE.lock().map_err(|_| HidppError::Io("默认设置锁失败".into()))?;
        if change_rate {
            if base.1.is_none() { base.1 = rate::access(&dev, None).ok(); }
            if let Some(hz) = next.rate_hz.or(base.1) { rate::access(&dev, Some(hz))?; }
        }
        let mut result = None;
        if change_dpi {
            let dpi = Dpi::new(&dev)?;
            if base.0.is_none() { base.0 = Some(dpi.get_dpi()?); }
            if let Some(v) = next.desired_dpi.or(base.0) { result = Some(dpi.set_dpi(v)?); }
        }
        drop(base);
        if change_led {
            if let Some(spec) = next.led_zones.get("primary") {
                controller::apply_led_spec_inner(&dev, &led::Led::new(&dev)?, led::ZONE_PRIMARY, spec)?;
            }
        }
        if next.hardware_capture { capture::sync(&dev, &next)?; }
        Ok(result)
    })?)
}

#[test]
fn overlay_is_reversible_and_never_changes_defaults() {
    let mut cfg = Config::default();
    cfg.desired_dpi = Some(1600);
    cfg.applications.insert("com.googlecode.iterm2".into(), "terminal".into());
    cfg.profiles.insert("terminal".into(), serde_json::from_str(
        r#"{"active_dpi":800,"rate_hz":250,"macros":{"mouse3":{"actions":[{"keys":"cmd+c"}]}}}"#
    ).unwrap());
    let active = overlay(cfg.clone(), "com.googlecode.iterm2");
    assert_eq!((active.desired_dpi,active.rate_hz),(Some(800),Some(250)));
    assert!(active.macros.contains_key("mouse3"));
    assert_eq!(overlay(cfg.clone(), "other").desired_dpi, Some(1600));
    assert_eq!(cfg.rate_hz, None);
}

// Keep only the last non-G502Hub bundle in memory for the profile editor.
static RECENT: Mutex<String> = Mutex::new(String::new());
pub fn remember_recent(bundle: &str) {
    if let Ok(mut recent) = RECENT.lock() { *recent = bundle.to_owned(); }
}
pub fn recent() -> String { RECENT.lock().map(|b| b.clone()).unwrap_or_default() }
