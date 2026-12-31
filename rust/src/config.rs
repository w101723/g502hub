//! 配置:~/Library/Application Support/g502hub/config.json(与 Python 版共用)

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static CONFIG_OP: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LedSpec {
    #[serde(default)]
    pub off: bool,
    #[serde(default = "default_effect")]
    pub effect: String,
    #[serde(default = "default_rgb")]
    pub rgb: [u8; 3],
    #[serde(default = "default_brightness")]
    pub brightness: u8,
    /// 灯效速率:slow/medium/fast;None 表示使用设备默认节奏。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<String>,
}

impl LedSpec {
    pub fn new(effect: &str, rgb: [u8; 3], brightness: u8, rate: Option<&str>) -> Self {
        LedSpec {
            off: effect == "off",
            effect: effect.into(),
            rgb,
            brightness,
            rate: rate.map(|r| r.into()),
        }
    }

    pub fn turn_off(&mut self) {
        self.off = true;
    }

    pub fn turn_on(&mut self) {
        let was_off = self.off;
        self.off = false;
        if was_off && self.brightness == 0 {
            self.brightness = 100;
        }
    }
}

fn default_effect() -> String {
    "solid".into()
}
fn default_rgb() -> [u8; 3] {
    [255, 255, 255]
}
fn default_brightness() -> u8 {
    100
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DesiredMode {
    Host,
    Onboard,
}

impl Default for DesiredMode {
    fn default() -> Self {
        DesiredMode::Host
    }
}

fn default_desired_mode() -> DesiredMode {
    DesiredMode::Host
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub macros: BTreeMap<String, MacroBinding>,
    #[serde(default)]
    pub rate_hz: Option<u16>,
    #[serde(default)]
    pub dpi_levels: Vec<u16>,
    #[serde(default)]
    pub active_dpi: Option<u16>,
    #[serde(default)]
    pub led: Option<LedSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceAction {
    #[serde(rename = "battery_level", alias = "battery")]
    BatteryLevel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_action: Option<DeviceAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keycode: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_down: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<String>,
}

impl Default for Action {
    fn default() -> Self {
        Self {
            device_action: None,
            keys: None,
            text: None,
            keycode: None,
            delay_ms: None,
            key_down: None,
            modifiers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroBinding {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub actions: Vec<Action>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub rate_hz: Option<u16>,
    #[serde(default)]
    pub applications: BTreeMap<String, String>,
    #[serde(default)]
    pub buttons: BTreeMap<String, ButtonRule>,
    #[serde(default = "default_desired_mode")]
    pub desired_mode: DesiredMode,
    #[serde(default)]
    pub desired_dpi: Option<u16>,
    #[serde(default = "default_dpi_levels")]
    pub dpi_levels: Vec<u16>,
    #[serde(default)]
    pub profiles: BTreeMap<String, Profile>,
    #[serde(default)]
    pub macros: BTreeMap<String, MacroBinding>,
    /// 宏引擎全局开关（默认 true，跟随用户在界面/菜单中的启停持久化记忆）
    #[serde(default = "default_true")]
    pub macro_engine_enabled: bool,
    /// Opt in to temporary 0x8110 slot suppression in the menu process.
    #[serde(default)]
    pub hardware_capture: bool,
    /// 分区灯效配置:键 primary(主要) / logo(标志)。
    #[serde(default)]
    pub led_zones: BTreeMap<String, LedSpec>,
    #[serde(default = "default_poll")]
    pub battery_poll_seconds: u64,
    #[serde(default = "default_threshold")]
    pub low_battery_threshold: u8,
    /// 鼠标未连接时是否隐藏菜单栏托盘图标（默认 true）
    #[serde(default = "default_hide_tray_when_disconnected")]
    pub hide_tray_when_disconnected: bool,
}

fn default_dpi_levels() -> Vec<u16> {
    vec![400, 800, 1600, 3200]
}
fn default_poll() -> u64 {
    60
}
fn default_threshold() -> u8 {
    15
}
fn default_hide_tray_when_disconnected() -> bool {
    true
}

impl Config {
    pub fn migrate_legacy(&mut self) -> bool {
        let mut modified = false;
        for binding in self.macros.values_mut() {
            let mut had_battery = false;
            for action in &mut binding.actions {
                if action.keys.as_deref() == Some("action:battery") {
                    action.device_action = Some(DeviceAction::BatteryLevel);
                    action.keys = None;
                    modified = true;
                    had_battery = true;
                } else if action.device_action == Some(DeviceAction::BatteryLevel) {
                    had_battery = true;
                }
                // 修复旧版本中被 trim 截断空格的文字宏展示名称
                if let Some(text) = &action.text {
                    let display_text = if text.chars().count() > 24 {
                        let truncated: String = text.chars().take(24).collect();
                        format!("{truncated}...")
                    } else {
                        text.to_string()
                    };
                    let expected_name = format!("文字: \"{display_text}\"");
                    if binding
                        .name
                        .as_ref()
                        .is_some_and(|n| n.starts_with("文字: ") && n != &expected_name)
                    {
                        binding.name = Some(expected_name);
                        modified = true;
                    }
                }
            }
            if had_battery && binding.name.as_deref() == Some("⚡️ 电池电量") {
                binding.name = Some("设备动作 · 电池电量".into());
                modified = true;
            }
        }
        modified
    }
}

impl Default for Config {
    fn default() -> Self {
        let mut macros = BTreeMap::new();
        macros.insert(
            "mouse8".to_string(),
            MacroBinding {
                name: Some("设备动作 · 电池电量".into()),
                enabled: true,
                actions: vec![Action {
                    device_action: Some(DeviceAction::BatteryLevel),
                    ..Action::default()
                }],
            },
        );
        let profiles = BTreeMap::new();
        let mut led_zones = BTreeMap::new();
        led_zones.insert(
            "primary".into(),
            LedSpec::new("breathing", [255, 204, 0], 100, Some("2000")),
        );
        led_zones.insert(
            "logo".into(),
            LedSpec::new("breathing", [0, 200, 255], 100, Some("2000")),
        );
        Config {
            applications: BTreeMap::new(),
            buttons: BTreeMap::new(),
            rate_hz: None,
            desired_mode: DesiredMode::Host,
            desired_dpi: None,
            dpi_levels: default_dpi_levels(),
            profiles,
            macros,
            macro_engine_enabled: true,
            hardware_capture: false,
            led_zones,
            battery_poll_seconds: default_poll(),
            low_battery_threshold: default_threshold(),
            hide_tray_when_disconnected: true,
        }
    }
}

pub fn config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home)
        .join("Library/Application Support/g502hub")
        .join("config.json")
}

pub fn battery_state_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home)
        .join("Library/Application Support/g502hub")
        .join("battery_state.json")
}

fn load_unlocked() -> Result<Config> {
    let path = config_path();
    if !path.exists() {
        let cfg = Config::default();
        save_unlocked(&cfg)?;
        return Ok(cfg);
    }
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("读取 {}", path.display()))?;
    let mut cfg: Config =
        serde_json::from_str(&text).with_context(|| format!("解析 {}", path.display()))?;
    if cfg.migrate_legacy() {
        save_unlocked(&cfg)?;
    }
    Ok(cfg)
}

fn save_unlocked(cfg: &Config) -> Result<()> {
    let path = config_path();
    let parent = path.parent().unwrap();
    std::fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".config.json.{}.tmp", std::process::id()));
    let mut file =
        std::fs::File::create(&temp).with_context(|| format!("创建临时配置 {}", temp.display()))?;
    file.write_all(serde_json::to_string_pretty(cfg)?.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&temp, &path).with_context(|| format!("替换配置 {}", path.display()))?;
    Ok(())
}

pub fn load() -> Result<Config> {
    let _guard = CONFIG_OP
        .lock()
        .map_err(|_| anyhow::anyhow!("配置锁已损坏"))?;
    load_unlocked()
}

pub fn save(cfg: &Config) -> Result<()> {
    let _guard = CONFIG_OP
        .lock()
        .map_err(|_| anyhow::anyhow!("配置锁已损坏"))?;
    save_unlocked(cfg)
}

/// 在同一把进程内配置锁下完成读取、修改和原子保存，避免线程间覆盖。
pub fn update<T>(f: impl FnOnce(&mut Config) -> T) -> Result<T> {
    let _guard = CONFIG_OP
        .lock()
        .map_err(|_| anyhow::anyhow!("配置锁已损坏"))?;
    let mut cfg = load_unlocked()?;
    let result = f(&mut cfg);
    save_unlocked(&cfg)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backward_compatibility() {
        // 模拟旧版无 desired_mode / desired_dpi / active_dpi 的 JSON
        let old_json = r#"{
            "dpi_levels": [400, 800, 1600],
            "profiles": {
                "test": {
                    "dpi_levels": [800]
                }
            }
        }"#;

        let cfg: Config = serde_json::from_str(old_json).expect("反序列化旧版配置失败");
        assert_eq!(cfg.desired_mode, DesiredMode::Host);
        assert_eq!(cfg.desired_dpi, None);
        assert_eq!(cfg.profiles.get("test").unwrap().active_dpi, None);

        let old_action: Action = serde_json::from_str(r#"{"keys":"cmd+c"}"#).unwrap();
        assert_eq!(old_action.key_down, None);
        assert!(old_action.modifiers.is_empty());

        // 旧版无 led_zones / LedSpec.rate 字段
        let old_json = r#"{
            "profiles": {"办公": {"dpi_levels": [800]}},
            "led_zones": {"primary": {"effect": "solid", "rgb": [255,0,0], "brightness": 80}}
        }"#;
        let cfg: Config = serde_json::from_str(old_json).unwrap();
        let spec = cfg.led_zones.get("primary").unwrap();
        assert_eq!(spec.rate, None);
        assert_eq!(spec.brightness, 80);
        assert!(cfg.hide_tray_when_disconnected);
    }

    #[test]
    fn test_default_has_no_profiles() {
        assert!(Config::default().profiles.is_empty());
        assert!(Config::default().hide_tray_when_disconnected);
    }

    #[test]
    fn test_hide_tray_config_serde() {
        let json = r#"{"hide_tray_when_disconnected": false}"#;
        let cfg: Config = serde_json::from_str(json).unwrap();
        assert!(!cfg.hide_tray_when_disconnected);

        let json_default = r#"{}"#;
        let cfg_default: Config = serde_json::from_str(json_default).unwrap();
        assert!(cfg_default.hide_tray_when_disconnected);
    }

    #[test]
    fn test_led_off_preserves_settings_and_turn_on_repairs_legacy_zero() {
        let mut spec = LedSpec::new("breathing", [10, 20, 30], 75, Some("5000"));
        spec.turn_off();
        assert!(spec.off);
        assert_eq!(spec.effect, "breathing");
        assert_eq!(spec.rgb, [10, 20, 30]);
        assert_eq!(spec.brightness, 75);
        assert_eq!(spec.rate.as_deref(), Some("5000"));

        spec.turn_on();
        assert!(!spec.off);
        assert_eq!(spec.brightness, 75);

        spec.brightness = 0;
        spec.turn_off();
        spec.turn_on();
        assert_eq!(spec.brightness, 100);
    }

    #[test]
    fn test_led_zones_round_trip() {
        let mut cfg = Config::default();
        cfg.led_zones.insert(
            "primary".into(),
            LedSpec::new("breathing", [0, 200, 255], 75, Some("slow")),
        );
        cfg.led_zones
            .insert("logo".into(), LedSpec::new("off", [0, 0, 0], 0, None));
        let serialized = serde_json::to_string_pretty(&cfg).unwrap();
        let decoded: Config = serde_json::from_str(&serialized).unwrap();
        let primary = decoded.led_zones.get("primary").unwrap();
        assert_eq!(primary.effect, "breathing");
        assert_eq!(primary.rate.as_deref(), Some("slow"));
        assert_eq!(decoded.led_zones.get("logo").unwrap().off, true);
    }

    #[test]
    fn test_recorded_action_round_trip() {
        let action = Action {
            device_action: None,
            keys: None,
            text: None,
            keycode: Some(8),
            delay_ms: None,
            key_down: Some(true),
            modifiers: vec!["cmd".into(), "shift".into()],
        };
        let serialized = serde_json::to_string(&action).unwrap();
        let decoded: Action = serde_json::from_str(&serialized).unwrap();
        assert_eq!(decoded.keycode, Some(8));
        assert_eq!(decoded.key_down, Some(true));
        assert_eq!(decoded.modifiers, vec!["cmd", "shift"]);
    }

    #[test]
    fn test_device_action_round_trip() {
        let action = Action {
            device_action: Some(DeviceAction::BatteryLevel),
            ..Action::default()
        };
        let serialized = serde_json::to_string(&action).unwrap();
        assert!(serialized.contains("battery_level"));
        let decoded: Action = serde_json::from_str(&serialized).unwrap();
        assert_eq!(decoded.device_action, Some(DeviceAction::BatteryLevel));
        assert_eq!(decoded.keys, None);

        // also test alias "battery"
        let alias_json = r#"{"device_action":"battery"}"#;
        let decoded_alias: Action = serde_json::from_str(alias_json).unwrap();
        assert_eq!(
            decoded_alias.device_action,
            Some(DeviceAction::BatteryLevel)
        );
    }

    #[test]
    fn test_migrate_legacy_battery_action() {
        let legacy_json = r#"{
            "macros": {
                "mouse8": {
                    "name": "⚡️ 电池电量",
                    "enabled": true,
                    "actions": [
                        {"keys": "action:battery"}
                    ]
                }
            }
        }"#;
        let mut cfg: Config = serde_json::from_str(legacy_json).unwrap();
        assert!(cfg.migrate_legacy());
        let m8 = cfg.macros.get("mouse8").unwrap();
        assert_eq!(m8.name.as_deref(), Some("设备动作 · 电池电量"));
        assert_eq!(
            m8.actions[0].device_action,
            Some(DeviceAction::BatteryLevel)
        );
        assert_eq!(m8.actions[0].keys, None);

        // Migrating again does not re-modify
        assert!(!cfg.migrate_legacy());
    }

    #[test]
    fn test_default_config_uses_typed_battery_action() {
        let cfg = Config::default();
        let m8 = cfg.macros.get("mouse8").unwrap();
        assert_eq!(m8.name.as_deref(), Some("设备动作 · 电池电量"));
        assert_eq!(
            m8.actions[0].device_action,
            Some(DeviceAction::BatteryLevel)
        );
        assert_eq!(m8.actions[0].keys, None);
    }

    #[test]
    fn test_migrate_mixed_macros() {
        let json = r#"{
            "macros": {
                "mouse3": {
                    "name": "快捷键",
                    "enabled": true,
                    "actions": [{"keys": "cmd+c"}]
                },
                "mouse4": {
                    "name": "文本",
                    "enabled": true,
                    "actions": [{"text": "hello"}]
                },
                "mouse8": {
                    "name": "⚡️ 电池电量",
                    "enabled": true,
                    "actions": [{"keys": "action:battery"}]
                }
            }
        }"#;
        let mut cfg: Config = serde_json::from_str(json).unwrap();
        assert!(cfg.migrate_legacy());

        // mouse3 is preserved
        let m3 = cfg.macros.get("mouse3").unwrap();
        assert_eq!(m3.actions[0].keys.as_deref(), Some("cmd+c"));
        assert_eq!(m3.actions[0].device_action, None);

        // mouse4 is preserved
        let m4 = cfg.macros.get("mouse4").unwrap();
        assert_eq!(m4.actions[0].text.as_deref(), Some("hello"));
        assert_eq!(m4.actions[0].device_action, None);

        // mouse8 is migrated
        let m8 = cfg.macros.get("mouse8").unwrap();
        assert_eq!(m8.name.as_deref(), Some("设备动作 · 电池电量"));
        assert_eq!(
            m8.actions[0].device_action,
            Some(DeviceAction::BatteryLevel)
        );
        assert_eq!(m8.actions[0].keys, None);
    }

    #[test]
    fn test_config_round_trip_with_device_action() {
        let cfg = Config::default();
        let serialized = serde_json::to_string_pretty(&cfg).unwrap();
        assert!(serialized.contains("battery_level"));
        let deserialized: Config = serde_json::from_str(&serialized).unwrap();
        let m8 = deserialized.macros.get("mouse8").unwrap();
        assert_eq!(
            m8.actions[0].device_action,
            Some(DeviceAction::BatteryLevel)
        );
        assert_eq!(m8.actions[0].keys, None);
    }

    #[test]
    fn test_migrate_trimmed_text_macro_name() {
        let legacy_json = r#"{
            "macros": {
                "mouse4": {
                    "name": "文字: \"ps aux | grep\"",
                    "enabled": true,
                    "actions": [
                        {"text": "ps aux | grep  "}
                    ]
                }
            }
        }"#;
        let mut cfg: Config = serde_json::from_str(legacy_json).unwrap();
        assert!(cfg.migrate_legacy());
        let m4 = cfg.macros.get("mouse4").unwrap();
        assert_eq!(m4.name.as_deref(), Some("文字: \"ps aux | grep  \""));
        assert_eq!(m4.actions[0].text.as_deref(), Some("ps aux | grep  "));
    }

    #[test]
    fn test_round_trip() {
        let mut cfg = Config::default();
        cfg.desired_mode = DesiredMode::Onboard;
        cfg.desired_dpi = Some(2400);
        let serialized = serde_json::to_string(&cfg).unwrap();
        let deserialized: Config = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.desired_mode, DesiredMode::Onboard);
        assert_eq!(deserialized.desired_dpi, Some(2400));
        assert!(deserialized.macro_engine_enabled);
    }

    #[test]
    fn test_macro_engine_enabled_default_and_persistence() {
        // 遗留 JSON 未显式包含 macro_engine_enabled，反序列化应默认 true
        let legacy_json = r#"{"macros": {}}"#;
        let cfg: Config = serde_json::from_str(legacy_json).unwrap();
        assert!(cfg.macro_engine_enabled);

        // 显式为 false 时能够正确保持
        let disabled_json = r#"{"macro_engine_enabled": false}"#;
        let disabled_cfg: Config = serde_json::from_str(disabled_json).unwrap();
        assert!(!disabled_cfg.macro_engine_enabled);
    }
}

/// Extra behaviours are opt-in. Keys use mouse3..mouse10, as in macros.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ButtonRule {
    pub g_shift: bool,
    pub dpi_shift: Option<u16>,
    pub hold_keys: Option<String>,
    pub long_ms: u64,
    pub long_press: Vec<Action>,
    pub shifted: Vec<Action>,
}

impl ButtonRule {
    pub fn usable(&self) -> bool {
        let hold_count = self.g_shift as usize + self.dpi_shift.is_some() as usize
            + self.hold_keys.is_some() as usize + (!self.long_press.is_empty()) as usize;
        hold_count <= 1 && (hold_count == 1 || !self.shifted.is_empty())
            && self.dpi_shift.map_or(true, |v| (100..=25600).contains(&v) && v % 50 == 0)
            && self.hold_keys.as_ref().map_or(true, |s| crate::macro_engine::valid_hold(s))
    }
}
