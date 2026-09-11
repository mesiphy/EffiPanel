use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BindingType {
    App,
    Folder,
    Url,
    Action,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ActionId {
    // —— 逸扉面板内置 UI ——
    Clipboard,
    Screenshot,
    /// Freeze the screen ~3s later so menus / tooltips can be opened first.
    ScreenshotDelay,
    Draft,
    // —— Windows 设置（ms-settings:）——
    /// 设置首页
    SettingsHome,
    /// 网络和 Internet
    SettingsNetwork,
    /// WLAN / Wi‑Fi
    SettingsWifi,
    /// 以太网
    SettingsEthernet,
    /// 蓝牙和其他设备
    SettingsBluetooth,
    /// 显示
    SettingsDisplay,
    /// 声音
    SettingsSound,
    /// 应用和功能
    SettingsApps,
    /// 关于本机
    SettingsAbout,
    /// Windows 更新
    SettingsUpdate,
    /// 电源和电池 / 电源睡眠
    SettingsPower,
    /// 个性化
    SettingsPersonalization,
    /// 隐私和安全性
    SettingsPrivacy,
    /// 时间和语言
    SettingsTime,
    /// 存储
    SettingsStorage,
    // —— 系统工具 ——
    TaskManager,
    RecycleBin,
    Calculator,
    Notepad,
    ControlPanel,
    Explorer,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Binding {
    pub key: String,
    #[serde(rename = "type")]
    pub binding_type: BindingType,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub action: Option<ActionId>,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecentLaunchKind {
    Binding,
    App,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentLaunch {
    pub kind: RecentLaunchKind,
    pub title: String,
    pub detail: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub binding_type: Option<BindingType>,
    #[serde(default)]
    pub action: Option<ActionId>,
    pub launched_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct RecentLaunchStore {
    #[serde(default)]
    pub items: Vec<RecentLaunch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HotkeySettings {
    pub summon: String,
    pub direct_modifier: String,
}

fn default_true() -> bool {
    true
}

/// Default clipboard ignore list: password managers and remote desktop clients.
fn default_clipboard_ignore_apps() -> Vec<String> {
    [
        "1password.exe",
        "bitwarden.exe",
        "keepass.exe",
        "keepassxc.exe",
        "lastpass.exe",
        "enpass.exe",
        "dashlane.exe",
        "mstsc.exe",
        "msrdc.exe",
        "rustdesk.exe",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn default_clipboard_paste_mode() -> String {
    "auto".into()
}

fn default_screenshot_confirm_action() -> String {
    "copy".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GeneralSettings {
    pub clipboard_limit: u32,
    pub screenshot_dir: String,
    pub launch_on_startup: bool,
    /// When true, launcher panel stays above other windows while visible.
    #[serde(default = "default_true")]
    pub panel_always_on_top: bool,
    /// Extra directories to scan for `.lnk` / `.exe` (in addition to Start Menu / Desktop / Store).
    #[serde(default)]
    pub search_scan_dirs: Vec<String>,
    /// Hide the panel when it loses focus (with a short debounce).
    #[serde(default = "default_true")]
    pub hide_on_blur: bool,
    /// Process exe names (e.g. "keepass.exe") whose clipboard changes are not recorded.
    #[serde(default = "default_clipboard_ignore_apps")]
    pub clipboard_ignore_apps: Vec<String>,
    /// "auto" = write clipboard then paste into previous app; "copy_only" = write clipboard only.
    #[serde(default = "default_clipboard_paste_mode")]
    pub clipboard_paste_mode: String,
    /// Confirm action after a selection: "copy" = copy only, "copy_save" = also save.
    #[serde(default = "default_screenshot_confirm_action")]
    pub screenshot_confirm_action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    pub version: u32,
    pub hotkeys: HotkeySettings,
    pub theme: String,
    /// UI accent color "#rrggbb"; empty = follow the theme default.
    #[serde(default)]
    pub accent: String,
    pub bindings: Vec<Binding>,
    pub settings: GeneralSettings,
}

impl AppConfig {
    pub fn default_v1() -> Self {
        Self {
            version: 1,
            hotkeys: HotkeySettings {
                summon: "Alt+Space".into(),
                direct_modifier: "Ctrl".into(),
            },
            theme: "system".into(),
            accent: String::new(),
            bindings: vec![],
            settings: GeneralSettings {
                clipboard_limit: 100,
                screenshot_dir: String::new(),
                launch_on_startup: false,
                panel_always_on_top: true,
                search_scan_dirs: vec![],
                hide_on_blur: true,
                clipboard_ignore_apps: default_clipboard_ignore_apps(),
                clipboard_paste_mode: default_clipboard_paste_mode(),
                screenshot_confirm_action: default_screenshot_confirm_action(),
            },
        }
    }

    pub fn binding_for_key(&self, key: &str) -> Option<&Binding> {
        let k = key.to_uppercase();
        self.bindings.iter().find(|b| b.key.to_uppercase() == k)
    }

    pub fn upsert_binding(&mut self, binding: Binding) {
        let k = binding.key.to_uppercase();
        if let Some(existing) = self.bindings.iter_mut().find(|b| b.key.to_uppercase() == k) {
            *existing = binding;
        } else {
            self.bindings.push(binding);
        }
    }

    pub fn remove_binding(&mut self, key: &str) {
        let k = key.to_uppercase();
        self.bindings.retain(|b| b.key.to_uppercase() != k);
    }

    pub fn swap_bindings(&mut self, key_a: &str, key_b: &str) {
        let a = key_a.to_uppercase();
        let b = key_b.to_uppercase();
        let mut bind_a = None;
        let mut bind_b = None;
        for bdg in &self.bindings {
            if bdg.key.to_uppercase() == a {
                bind_a = Some(bdg.clone());
            }
            if bdg.key.to_uppercase() == b {
                bind_b = Some(bdg.clone());
            }
        }
        self.remove_binding(&a);
        self.remove_binding(&b);
        if let Some(mut x) = bind_a {
            x.key = b.clone();
            self.bindings.push(x);
        }
        if let Some(mut y) = bind_b {
            y.key = a;
            self.bindings.push(y);
        }
    }
}

/// All keys shown on the main keyboard UI (bindable). Esc is reserved for
/// closing the panel and is never shown or bound.
pub const KEY_LAYOUT: &[&str] = &[
    // Function row
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    // Number row
    "`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", // QWERTY
    "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", // ASDF
    "A", "S", "D", "F", "G", "H", "J", "K", "L", // ZXCV
    "Z", "X", "C", "V", "B", "N", "M", ",", ".", "/",
];

/// Parse a web binding before it reaches the operating system's URL handler.
/// Check the original input: URL parsers may otherwise discard tabs/newlines.
pub fn parse_web_url(raw: &str) -> Result<url::Url, String> {
    if raw.chars().any(char::is_control) {
        return Err("URL 不能包含控制字符".into());
    }
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("URL 不能为空".into());
    }
    let lower = raw.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("URL 须以 http:// 或 https:// 开头".into());
    }
    let parsed = url::Url::parse(raw).map_err(|_| "URL 格式无效".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().map(str::is_empty).unwrap_or(true)
    {
        return Err("URL 必须是包含主机名的 HTTP(S) 网址".into());
    }
    Ok(parsed)
}

/// Validate stored data without requiring applications from an old backup to
/// remain installed. Actual filesystem checks belong to binding/launch actions.
pub fn validate_binding_structure(b: &Binding) -> Result<(), String> {
    if b.key.trim().is_empty() {
        return Err("键位不能为空".into());
    }
    match b.binding_type {
        BindingType::App | BindingType::Folder => {
            b
                .path
                .as_ref()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "路径不能为空".to_string())?;
            Ok(())
        }
        BindingType::Url => {
            let url = b
                .url
                .as_ref()
                .ok_or_else(|| "URL 不能为空".to_string())?;
            parse_web_url(url).map(|_| ())
        }
        BindingType::Action => {
            if b.action.is_none() {
                return Err("内置操作不能为空".into());
            }
            Ok(())
        }
    }
}

/// Validate a newly selected binding, including the current local target.
pub fn validate_binding(b: &Binding) -> Result<(), String> {
    validate_binding_structure(b)?;
    if matches!(b.binding_type, BindingType::App | BindingType::Folder) {
        let path = b.path.as_deref().unwrap_or_default().trim();
        if !std::path::Path::new(path).exists() {
            return Err(format!("路径不存在: {path}"));
        }
    }
    Ok(())
}

pub fn validate_config(cfg: &AppConfig) -> Result<(), String> {
    if cfg.version < 1 {
        return Err(format!("配置版本必须 >= 1，当前为 {}", cfg.version));
    }
    for binding in &cfg.bindings {
        validate_binding_structure(binding)
            .map_err(|error| format!("键位 {} 配置无效: {error}", binding.key))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_summon_is_alt_space() {
        let c = AppConfig::default_v1();
        assert_eq!(c.hotkeys.summon, "Alt+Space");
        assert_eq!(c.hotkeys.direct_modifier, "Ctrl");
        assert_eq!(c.settings.clipboard_limit, 100);
        assert!(c.settings.hide_on_blur);
    }

    #[test]
    fn upsert_and_find_binding_case_insensitive() {
        let mut c = AppConfig::default_v1();
        c.upsert_binding(Binding {
            key: "c".into(),
            binding_type: BindingType::Action,
            path: None,
            url: None,
            action: Some(ActionId::Clipboard),
            title: "剪贴".into(),
        });
        assert!(c.binding_for_key("C").is_some());
        assert_eq!(c.binding_for_key("C").unwrap().title, "剪贴");
    }

    #[test]
    fn swap_bindings_exchanges_keys() {
        let mut c = AppConfig::default_v1();
        c.upsert_binding(Binding {
            key: "A".into(),
            binding_type: BindingType::Url,
            path: None,
            url: Some("https://a.test".into()),
            action: None,
            title: "A".into(),
        });
        c.upsert_binding(Binding {
            key: "B".into(),
            binding_type: BindingType::Url,
            path: None,
            url: Some("https://b.test".into()),
            action: None,
            title: "B".into(),
        });
        c.swap_bindings("A", "B");
        assert_eq!(
            c.binding_for_key("A").unwrap().url.as_deref(),
            Some("https://b.test")
        );
        assert_eq!(
            c.binding_for_key("B").unwrap().url.as_deref(),
            Some("https://a.test")
        );
    }

    #[test]
    fn action_binding_requires_action_id() {
        let b = Binding {
            key: "X".into(),
            binding_type: BindingType::Action,
            path: None,
            url: None,
            action: None,
            title: "bad".into(),
        };
        assert!(validate_binding(&b).is_err());
    }

    #[test]
    fn url_binding_requires_http() {
        let b = Binding {
            key: "U".into(),
            binding_type: BindingType::Url,
            path: None,
            url: Some("ftp://x".into()),
            action: None,
            title: "u".into(),
        };
        assert!(validate_binding(&b).is_err());
        // V1: allow http/https; at least reject empty url
        assert!(validate_binding(&Binding {
            key: "U".into(),
            binding_type: BindingType::Url,
            path: None,
            url: None,
            action: None,
            title: "u".into(),
        })
        .is_err());
    }

    #[test]
    fn url_binding_accepts_https() {
        let b = Binding {
            key: "U".into(),
            binding_type: BindingType::Url,
            path: None,
            url: Some("https://example.com".into()),
            action: None,
            title: "u".into(),
        };
        assert!(validate_binding(&b).is_ok());
    }

    #[test]
    fn web_url_rejects_non_web_schemes_and_invalid_hosts() {
        for raw in [
            "file:///C:/Windows/System32/notepad.exe",
            "javascript:alert(1)",
            "ms-settings:",
            "ftp://example.com",
            r"C:\Windows\System32\notepad.exe",
            "https://",
            "https://:443/path",
            "https://bad host.example/",
            "https://example.com:invalid/",
        ] {
            assert!(parse_web_url(raw).is_err(), "accepted {raw:?}");
        }
    }

    #[test]
    fn web_url_rejects_controls_before_trimming_or_parsing() {
        for raw in [
            "\nhttps://example.com",
            "https://example.com\r",
            "https://exam\tple.com/",
            "https://example.com/\0path",
            "https://example.com/\u{7f}",
            "https://example.com/\u{85}",
        ] {
            assert!(parse_web_url(raw).is_err(), "accepted {raw:?}");
        }
    }

    #[test]
    fn web_url_preserves_normal_addresses_and_normalizes_the_launch_target() {
        let parsed = parse_web_url(" HTTPS://Example.COM/文档?q=hello%20world&n=2#part ")
            .unwrap();
        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("example.com"));
        assert_eq!(parsed.query(), Some("q=hello%20world&n=2"));
        assert_eq!(parsed.fragment(), Some("part"));
        assert!(parse_web_url("http://localhost:1420/").is_ok());
        assert!(parse_web_url("http://[::1]:8080/").is_ok());
    }

    #[test]
    fn structural_validation_keeps_uninstalled_application_bindings() {
        let dir = tempfile::tempdir().unwrap();
        let binding = Binding {
            key: "U".into(),
            binding_type: BindingType::App,
            path: Some(dir.path().join("uninstalled.exe").to_string_lossy().into_owned()),
            url: None,
            action: None,
            title: "已卸载应用".into(),
        };
        assert!(validate_binding_structure(&binding).is_ok());
        assert!(validate_binding(&binding).is_err());
    }

    #[test]
    fn action_binding_ok_with_id() {
        let b = Binding {
            key: "C".into(),
            binding_type: BindingType::Action,
            path: None,
            url: None,
            action: Some(ActionId::Clipboard),
            title: "剪贴".into(),
        };
        assert!(validate_binding(&b).is_ok());
    }
}
