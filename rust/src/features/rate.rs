//! 0x8060 reports USB intervals in milliseconds, not frequencies.
use crate::{device::G502Device, hidpp::HidppError};
use super::onboard::{get_onboard_mode, OnboardMode};
use std::sync::atomic::{AtomicU32, Ordering};

pub const HZ: [u16; 4] = [125, 250, 500, 1000];
static CACHE: AtomicU32 = AtomicU32::new(0);

fn invalid(s: &str) -> HidppError { HidppError::Invalid(s.into()) }

pub fn supported(bits: u8, hz: u16) -> bool {
    HZ.contains(&hz) && bits & (1 << (1000 / hz - 1)) != 0
}

pub fn cached() -> (u8, u16) {
    let n = CACHE.load(Ordering::Acquire);
    ((n >> 16) as u8, n as u16)
}

pub fn clear() { CACHE.store(0, Ordering::Release); }

fn decode(ms: u8) -> Result<u16,HidppError> {
    if !(1..=8).contains(&ms) { return Err(invalid("无效报告周期")); }
    Ok(1000 / u16::from(ms))
}

pub fn access(dev: &G502Device, wanted: Option<u16>) -> Result<u16,HidppError> {
    let index = dev.feature(0x8060)?;
    let byte = |f| dev.request(index, f, &[])?.get(4).copied().ok_or_else(|| invalid("报告率响应过短"));
    let bits = byte(0)?;
    let mut hz = decode(byte(1)?)?;
    let host = matches!(get_onboard_mode(dev), Some(Ok(OnboardMode::Host)));
    let publish = |hz: u16| CACHE.store(((if host {bits as u32} else {0}) << 16) | hz as u32, Ordering::Release);
    publish(hz);
    if let Some(target) = wanted {
        if !host { return Err(invalid("请先切换至主机模式")); }
        if !supported(bits, target) { return Err(invalid("设备不支持该报告率")); }
        if target != hz {
            dev.request(index, 2, &[(1000 / target) as u8])?;
            hz = decode(byte(1)?)?;
            publish(hz);
            if hz != target { return Err(invalid("报告率读回不一致")); }
        }
    }
    Ok(hz)
}

#[test]
fn report_interval_mask() {
    assert!(supported(0x81, 125) && supported(0x81, 1000));
    assert!(!supported(0x81, 500) && !supported(255, 0));
    assert_eq!(decode(2).unwrap(), 500);
    assert!(decode(0).is_err());
}
