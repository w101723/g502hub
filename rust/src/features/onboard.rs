//! 板载内存模式:feature 0x8100 (Onboard Profiles)。
//! GetOnboardMode = function 2(返回 1=onboard 2=host,实测)
//! SetOnboardMode = function 1(参数 1=onboard 2=host,libratbag 确认)

use crate::device::G502Device;
use crate::hidpp::HidppError;

const F_ONBOARD_PROFILES: u16 = 0x8100;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OnboardMode {
    Onboard,
    Host,
}

impl OnboardMode {
    pub fn as_u8(self) -> u8 {
        match self {
            OnboardMode::Onboard => 1,
            OnboardMode::Host => 2,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            OnboardMode::Onboard => "板载模式",
            OnboardMode::Host => "主机控制模式",
        }
    }
}

pub fn get_onboard_mode(dev: &G502Device) -> Option<Result<OnboardMode, HidppError>> {
    let idx = dev.feature(F_ONBOARD_PROFILES).ok()?;
    Some((|| {
        let resp = dev.request(idx, 0x02, &[])?;
        match resp.get(4) {
            Some(1) => Ok(OnboardMode::Onboard),
            Some(2) => Ok(OnboardMode::Host),
            _ => Err(HidppError::Invalid("未知板载模式".into())),
        }
    })())
}

/// 切换板载/主机模式，并等待固件状态机稳定后读回确认。
pub fn set_onboard_mode(dev: &G502Device, mode: OnboardMode) -> Result<OnboardMode, HidppError> {
    let idx = dev.feature(F_ONBOARD_PROFILES)?;
    let mut last = None;
    for _ in 0..3 {
        dev.request(idx, 0x01, &[mode.as_u8(), 0x00, 0x00])?;
        std::thread::sleep(std::time::Duration::from_millis(40));
        match get_onboard_mode(dev) {
            Some(Ok(actual)) if actual == mode => return Ok(actual),
            Some(Ok(actual)) => last = Some(format!("实际为 {}", actual.name())),
            Some(Err(e)) => last = Some(e.to_string()),
            None => last = Some("设备不支持板载模式 feature".into()),
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    Err(HidppError::Invalid(format!(
        "模式切换读回不一致: 请求 {}, {}",
        mode.name(),
        last.unwrap_or_else(|| "无读回".into())
    )))
}

fn directory(data: &[u8], limit: usize) -> Vec<(u8,bool)> {
    data.chunks_exact(4).take(limit)
        .take_while(|r| r[..2] != [255,255])
        .filter(|r| r[1] > 0 && r[0] <= 1)
        .map(|r| (r[1], r[2] != 0)).collect()
}

/// Only activate a listed, enabled slot. Never erase or rewrite profile sectors.
pub fn profiles(dev: &G502Device, select: Option<u8>) -> Result<(u8,Vec<(u8,bool)>), HidppError> {
    let idx = dev.feature(F_ONBOARD_PROFILES)?;
    let info = dev.request_long(idx, 0, &[])?;
    let bad = || HidppError::Invalid("板载配置响应异常".into());
    let count = usize::from(*info.get(7..9).and_then(|r| r.iter().max()).ok_or_else(bad)?);
    if !(1..=16).contains(&count) { return Err(bad()); }
    let mut entries = vec![];
    for bank in [0u8, 1] {
        let mut bytes = vec![];
        for offset in (0..count*4).step_by(16) {
            let r = dev.request_long(idx, 5, &[bank,0,0,offset as u8])?;
            bytes.extend_from_slice(r.get(4..20).ok_or_else(bad)?);
        }
        entries = directory(&bytes, count);
        if !entries.is_empty() { break; }
    }
    if let Some(n) = select {
        if !matches!(get_onboard_mode(dev), Some(Ok(OnboardMode::Onboard))) {
            return Err(HidppError::Invalid("请先进入板载模式".into()));
        }
        if !entries.contains(&(n,true)) {
            return Err(HidppError::Invalid("该板载配置不存在或已禁用".into()));
        }
        dev.request(idx, 3, &[0,n,0])?;
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let current = *dev.request(idx,4,&[])?.get(5).ok_or_else(bad)?;
    if select.is_some_and(|n| n != current) { return Err(bad()); }
    Ok((current,entries))
}

#[test]
fn profile_directory_stops_at_sentinel() {
    assert_eq!(directory(&[0,1,1,0,0,2,0,0,255,255,0,0,0,3,1,0],4), vec![(1,true),(2,false)]);
}
