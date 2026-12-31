//! A narrow, read-only capture format. No serial numbers, paths, input events,
//! text or user profiles. Replay has no device argument and cannot issue SETs.
use crate::device::G502Device;
use anyhow::{ensure,Result};
use serde::{Deserialize,Serialize};
use std::path::Path;

#[derive(Debug,Serialize,Deserialize)]
struct Exchange {
    feature: u16,
    function: u8,
    response: Vec<u8>,
}

#[derive(Debug,PartialEq,Serialize,Deserialize)]
struct Values {
    mode: u8,
    dpi: u16,
    interval_ms: u8,
    slots: u8,
    map: Vec<u8>,
}

#[derive(Serialize,Deserialize)]
struct Trace {
    version: u8,
    source: String,
    reads: Vec<Exchange>,
    expected: Values,
}

// All requests have an all-zero payload. Read only the fields needed for
// assertions. In particular never record 0x0003 device identification.
const PLAN: [(u16,u8,bool);6] = [
    (0x8100,2,false), (0x2201,2,false), (0x8060,0,false),
    (0x8060,1,false), (0x8110,0,false), (0x8110,3,true),
];

fn decode(reads: &[Exchange]) -> Result<Values> {
    ensure!(reads.len() == PLAN.len(), "报文数量不符");
    for (r, (feature, function, _)) in reads.iter().zip(PLAN) {
        ensure!((r.feature,r.function) == (feature,function), "请求顺序不符");
        let p = &r.response;
        ensure!(matches!((p.first().copied(),p.len()),(Some(16),7)|(Some(17),20)), "报文长度不符");
        ensure!(p[1] == reads[0].response[1] && p[2] != 0 && p[3] == (function << 4 | 5),
            "响应不匹配");
    }
    let mode = reads[0].response[4];
    ensure!(matches!(mode,1|2), "未知模式");
    let dpi = crate::features::dpi::decode(&reads[1].response)?;
    let interval_ms = reads[3].response[4];
    ensure!((1..=8).contains(&interval_ms) && reads[2].response[4] & (1 << (interval_ms - 1)) != 0,
        "报告周期不受支持");
    let slots = reads[4].response[4];
    ensure!(slots == 11, "非 11 键布局");
    let map = crate::features::mouse_button_spy::decode_map(&reads[5].response)?;
    ensure!(map[..11].iter().all(|&v| v <= 16), "非法按键映射");
    Ok(Values { mode, dpi, interval_ms, slots, map: map[..11].to_vec() })
}

pub fn record(dev: &G502Device, path: &Path) -> Result<()> {
    use std::io::Write;
    let mut reads = Vec::new();
    for (feature,function,long) in PLAN {
        let index = dev.feature(feature)?;
        let response = if long { dev.request_long(index,function,&[])? }
            else { dev.request(index,function,&[])? };
        reads.push(Exchange { feature, function, response });
    }
    let expected = decode(&reads)?;
    let trace = Trace { version: 1, source: "device".into(), reads, expected };
    let mut f = std::fs::OpenOptions::new().create_new(true).write(true).open(path)?;
    f.write_all(&serde_json::to_vec_pretty(&trace)?)?;
    f.sync_all()?;
    Ok(())
}

fn verify(trace: &Trace) -> Result<()> {
    ensure!(trace.version == 1, "不支持的报文版本");
    let actual = decode(&trace.reads)?;
    ensure!(actual == trace.expected, "回放结果与记录不一致: {actual:?}");
    Ok(())
}

pub fn run(path: &Path) -> Result<()> {
    let trace: Trace = serde_json::from_slice(&std::fs::read(path)?)?;
    verify(&trace)?;
    println!("回放通过 ({}) {:?}", trace.source, trace.expected);
    Ok(())
}

#[test]
fn replay_sample_and_reject_truncation_or_mismatch() {
    let mut t: Trace = serde_json::from_str(include_str!("synthetic.json")).unwrap();
    verify(&t).unwrap();
    t.expected.dpi = 900;
    assert!(verify(&t).is_err());
    t.expected.dpi = 1600;
    for i in 0..t.reads.len() {
        let original = std::mem::take(&mut t.reads[i].response);
        assert!(verify(&t).is_err());
        t.reads[i].response = original;
    }
}
