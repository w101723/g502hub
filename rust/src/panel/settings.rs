//! Validation and edits independent of the AppKit view lifetime.
use crate::config::{Action, ButtonRule, Config, MacroBinding, Profile};
use anyhow::{bail, ensure, Result};
use std::collections::BTreeMap;

pub fn shortcut(text: &str) -> Result<Vec<Action>> {
    let keys = text.trim().to_ascii_lowercase();
    if keys.is_empty() { return Ok(vec![]); }
    let parts: Vec<_> = keys.split('+').collect();
    let (key, modifiers) = parts.split_last().unwrap();
    ensure!(modifiers.iter().all(|m| matches!(*m, "cmd"|"ctrl"|"alt"|"opt"|"shift"))
        && crate::macro_engine::valid_hold(key), "请输入有效快捷键，例如 cmd+shift+c");
    Ok(vec![Action { keys: Some(keys), ..Action::default() }])
}

pub fn simple(actions: &[Action]) -> Option<String> {
    match actions {
        [] => Some(String::new()),
        [a] if a.keys.is_some() && a.device_action.is_none() && a.delay_ms.is_none()
            && a.keycode.is_none() && a.text.is_none() => a.keys.clone(),
        _ => None,
    }
}

fn dpi(text: &str) -> Result<u16> {
    let n: u16 = text.trim().parse().unwrap_or(0);
    ensure!((100..=25600).contains(&n) && n % 50 == 0, "DPI 需在 100–25600 之间，步进 50");
    Ok(n)
}

pub fn rule(kind: isize, argument: &str, duration: &str, shifted: &str) -> Result<ButtonRule> {
    let mut r = ButtonRule { shifted: shortcut(shifted)?, ..Default::default() };
    match kind {
        0 => {}
        1 => r.dpi_shift = Some(dpi(argument)?),
        2 => r.g_shift = true,
        3 | 4 => {
            let keys = shortcut(argument)?;
            ensure!(!keys.is_empty(), "请填写动作快捷键");
            if kind == 3 { r.hold_keys = keys[0].keys.clone(); }
            else {
                r.long_press = keys;
                r.long_ms = duration.trim().parse().unwrap_or(0);
                ensure!((150..=5000).contains(&r.long_ms), "长按时间应为 150–5000 ms");
            }
        }
        _ => bail!("请选择动作"),
    }
    ensure!(!r.g_shift || r.shifted.is_empty(), "G-Shift 修饰键本身不能设置第二层动作");
    Ok(r)
}

pub fn save_key(c: &mut Config, id: &str, r: ButtonRule, normal: Option<&str>) -> Result<()> {
    let binding = normal.map(shortcut).transpose()?;
    let bound = binding.as_ref().map_or_else(
        || c.macros.get(id).is_some_and(|m| m.enabled && !m.actions.is_empty()),
        |v| !v.is_empty());
    ensure!(r.shifted.is_empty() || bound, "第二层快捷键需要先配置普通单击动作");
    if let Some(actions) = binding {
        if actions.is_empty() { c.macros.remove(id); }
        else { c.macros.insert(id.into(), MacroBinding { name: None, enabled: true, actions }); }
    }
    if r == ButtonRule::default() { c.buttons.remove(id); }
    else { c.buttons.insert(id.into(), r); }
    Ok(())
}

pub fn save_app(c: &mut Config, bundle: &str, name: &str, sensitivity: &str, hz: &str,
    key: &str, combo: Option<&str>) -> Result<()> {
    ensure!(bundle.contains('.') && !bundle.chars().any(char::is_whitespace)
        && !bundle.contains(':'), "请填写应用的 Bundle ID");
    ensure!(!name.is_empty() && !name.contains(':'), "请填写配置名称");
    let active_dpi = if sensitivity.is_empty() { None } else { Some(dpi(sensitivity)?) };
    let rate_hz = if hz.is_empty() { None } else {
        let v = hz.parse::<u16>().unwrap_or(0);
        ensure!(crate::features::rate::HZ.contains(&v), "可选报告率为 125、250、500、1000 Hz");
        Some(v)
    };
    let binding = combo.map(shortcut).transpose()?;
    let p = c.profiles.entry(name.into()).or_insert_with(|| Profile {
        macros: BTreeMap::new(), rate_hz: None, active_dpi: None, dpi_levels: vec![], led: None,
    });
    p.active_dpi = active_dpi;
    p.rate_hz = rate_hz;
    if let Some(actions) = binding {
        if actions.is_empty() { p.macros.remove(key); }
        else { p.macros.insert(key.into(), MacroBinding { name: None, enabled: true, actions }); }
    }
    c.applications.insert(bundle.into(), name.into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_keeps_complex_binding_and_checks_limits() {
        let mut c = Config::default();
        let initial = c.macros.clone();
        let r = rule(4,"cmd+shift+4","600","").unwrap();
        save_key(&mut c,"mouse8",r,None).unwrap();
        assert_eq!(c.macros, initial);
        assert!(rule(4,"cmd+w","50","").is_err());
        assert!(rule(1,"801","","").is_err());
        assert!(rule(2,"","","cmd+v").is_err());
        assert!(shortcut("unknown+v").is_err());
        assert!(save_key(&mut c,"mouse3",rule(0,"","","cmd+c").unwrap(),Some("")).is_err());
    }

    #[test]
    fn app_edits_preserve_other_keys() {
        let mut c = Config::default();
        for k in ["mouse3","mouse4"] {
            save_app(&mut c,"org.example","Work","800","500",k,Some("cmd+c")).unwrap();
        }
        assert!(save_app(&mut c,"org.example","Work","800","300","mouse3",None).is_err());
        assert_eq!(c.profiles["Work"].macros.len(),2);
        assert_eq!(c.profiles["Work"].rate_hz,Some(500));
    }
}
