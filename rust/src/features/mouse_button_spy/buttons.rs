//! Edge handling lives on the Spy reader. Never hold the device lock while
//! joining that reader. DPI operations are serialized on the menu queue.
use crate::{config::{Action, ButtonRule}, macro_engine as macros, menubar::dispatch_menu_action};
use std::collections::BTreeMap;
use std::sync::RwLock;
use std::time::{Duration,Instant};

static RULES: RwLock<BTreeMap<String,ButtonRule>> = RwLock::new(BTreeMap::new());

pub fn configure(rules: &BTreeMap<String,ButtonRule>) {
    if let Ok(mut current) = RULES.write() {
        if *current != *rules { current.clone_from(rules); }
    }
}

enum Press {
    Shift,
    Dpi,
    Keys(String),
    Pending { deadline: Instant, short: Vec<Action>, long: Vec<Action> },
    Consumed,
}

#[derive(Default)]
pub(super) struct Buttons {
    pressed: BTreeMap<u32,Press>,
}

impl Buttons {
    pub fn timeout(&self) -> i32 {
        self.pressed.values().filter_map(|p| match p {
            Press::Pending { deadline, .. } => Some(deadline.saturating_duration_since(Instant::now())
                .as_millis().clamp(1, 200) as i32),
            _ => None,
        }).min().unwrap_or(200)
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        for (&button, p) in &mut self.pressed {
            if let Press::Pending { deadline, long, .. } = p {
                if now >= *deadline {
                    macros::send_actions(&format!("mouse{button}"), std::mem::take(long));
                    *p = Press::Consumed;
                }
            }
        }
    }

    fn release(p: Press) {
        match p {
            Press::Keys(keys) => { let _ = macros::hold_combo(&keys, false); }
            Press::Dpi => { dispatch_menu_action("temporary-dpi:release"); }
            _ => {}
        }
    }

    pub fn cancel(&mut self) {
        for (_, p) in std::mem::take(&mut self.pressed) { Self::release(p); }
    }

    pub fn edge(&mut self, button: u32, down: bool, recording: bool) -> bool {
        let key = format!("mouse{button}");
        if !down {
            let Some(p) = self.pressed.remove(&button) else { return false };
            if let Press::Pending {short, ..} = p { macros::send_actions(&key, short); }
            else { Self::release(p); }
            return true;
        }
        if recording || !super::capture::owns(button) { return false; }
        let Some(rule) = RULES.read().ok().and_then(|r| r.get(&key).cloned()).filter(ButtonRule::usable)
            else { return false };
        let shifted = self.pressed.values().any(|p| matches!(p,Press::Shift));
        let press = if shifted && !rule.shifted.is_empty() {
            macros::send_actions(&key, rule.shifted);
            Press::Consumed
        } else if rule.g_shift {
            Press::Shift
        } else if let Some(dpi) = rule.dpi_shift {
            if self.pressed.values().any(|p| matches!(p,Press::Dpi)) { return true; }
            dispatch_menu_action(&format!("temporary-dpi:{dpi}"));
            Press::Dpi
        } else if let Some(keys) = rule.hold_keys {
            if self.pressed.values().any(|p| matches!(p,Press::Keys(_))) { return true; }
            if macros::hold_combo(&keys, true).is_err() { return false; }
            Press::Keys(keys)
        } else if !rule.long_press.is_empty() {
            let ms = if rule.long_ms == 0 { 600 } else { rule.long_ms.clamp(150,5000) };
            Press::Pending { deadline: Instant::now() + Duration::from_millis(ms),
                short: macros::regular_actions(&key), long: rule.long_press }
        } else { return false };
        self.pressed.insert(button, press);
        true
    }
}

impl Drop for Buttons {
    fn drop(&mut self) { self.cancel(); }
}
