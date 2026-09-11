use std::fs;
use std::path::PathBuf;

use crate::core::model::{validate_config, AppConfig};

const APP_DIR_NAME: &str = "EffiPanel";

/// `%APPDATA%\EffiPanel` on Windows; falls back to `./EffiPanel` if APPDATA is unset.
pub fn config_dir() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(APP_DIR_NAME)
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

/// Load config from disk. If missing, write `default_v1` and return it.
pub fn load_config() -> Result<AppConfig, String> {
    let path = config_path();
    if !path.exists() {
        let cfg = AppConfig::default_v1();
        save_config(&cfg)?;
        return Ok(cfg);
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取配置失败: {e}"))?;
    import_config_json(&content)
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    // Validate before resolving/migrating the data directory or writing files.
    let json = export_config_json(cfg)?;
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
    fs::write(config_path(), json).map_err(|e| format!("写入配置失败: {e}"))
}

pub fn export_config_json(cfg: &AppConfig) -> Result<String, String> {
    validate_config(cfg)?;
    serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))
}

/// Parse config JSON. Requires `version >= 1`. Unknown fields are ignored by serde.
///
/// Esc is reserved for closing the panel and is no longer bindable: any saved
/// `ESC` binding is dropped here so its global hotkey stops being registered.
pub fn import_config_json(json: &str) -> Result<AppConfig, String> {
    let mut cfg: AppConfig =
        serde_json::from_str(json).map_err(|e| format!("配置 JSON 无效: {e}"))?;
    cfg.bindings
        .retain(|b| !b.key.trim().eq_ignore_ascii_case("esc"));
    validate_config(&cfg)?;
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Binding, BindingType};

    #[test]
    fn import_rejects_invalid_json() {
        assert!(import_config_json("not-json").is_err());
    }

    #[test]
    fn import_rejects_missing_version() {
        let json = r#"{
            "hotkeys": { "summon": "Ctrl+Space", "direct_modifier": "Ctrl" },
            "theme": "system",
            "bindings": [],
            "settings": {
                "clipboard_limit": 100,
                "screenshot_dir": "",
                "launch_on_startup": false
            }
        }"#;
        assert!(import_config_json(json).is_err());
    }

    #[test]
    fn import_rejects_version_zero() {
        let json = r#"{
            "version": 0,
            "hotkeys": { "summon": "Ctrl+Space", "direct_modifier": "Ctrl" },
            "theme": "system",
            "bindings": [],
            "settings": {
                "clipboard_limit": 100,
                "screenshot_dir": "",
                "launch_on_startup": false
            }
        }"#;
        assert!(import_config_json(json).is_err());
    }

    #[test]
    fn import_roundtrip_preserves_bindings() {
        let mut c = AppConfig::default_v1();
        c.upsert_binding(Binding {
            key: "G".into(),
            binding_type: BindingType::Url,
            path: None,
            url: Some("https://mesiphy.github.io".into()),
            action: None,
            title: "逸扉面板".into(),
        });
        let json = export_config_json(&c).unwrap();
        let back = import_config_json(&json).unwrap();
        assert_eq!(
            back.binding_for_key("G").unwrap().url.as_deref(),
            Some("https://mesiphy.github.io")
        );
    }

    #[test]
    fn import_and_save_reject_invalid_web_bindings_before_file_io() {
        for raw in [
            "file:///C:/Windows/System32/notepad.exe",
            "ms-settings:",
            "https://",
            "https://exam\tple.com/",
            "https://example.com/\n",
        ] {
            let mut cfg = AppConfig::default_v1();
            cfg.bindings.push(Binding {
                key: "U".into(),
                binding_type: BindingType::Url,
                path: None,
                url: Some(raw.into()),
                action: None,
                title: "网址".into(),
            });
            // Use serde directly to model a file from an untrusted source.
            let json = serde_json::to_string(&cfg).unwrap();
            assert!(import_config_json(&json).is_err(), "import accepted {raw:?}");
            assert!(export_config_json(&cfg).is_err(), "export accepted {raw:?}");
            // Invalid input must return before config_dir(), migration, or writes.
            assert!(save_config(&cfg).is_err(), "save accepted {raw:?}");
        }
    }

    #[test]
    fn imported_backup_preserves_missing_local_targets() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::default_v1();
        for (key, kind, name) in [
            ("A", BindingType::App, "removed.exe"),
            ("F", BindingType::Folder, "old-folder"),
        ] {
            cfg.bindings.push(Binding {
                key: key.into(),
                binding_type: kind,
                path: Some(dir.path().join(name).to_string_lossy().into_owned()),
                url: None,
                action: None,
                title: "历史绑定".into(),
            });
        }
        let json = export_config_json(&cfg).unwrap();
        assert_eq!(import_config_json(&json).unwrap(), cfg);
    }

    #[test]
    fn import_ignores_unknown_fields() {
        let json = r#"{
            "version": 1,
            "hotkeys": { "summon": "Ctrl+Space", "direct_modifier": "Ctrl" },
            "theme": "system",
            "bindings": [],
            "settings": {
                "clipboard_limit": 100,
                "screenshot_dir": "",
                "launch_on_startup": false
            },
            "future_field": true
        }"#;
        let cfg = import_config_json(json).unwrap();
        assert_eq!(cfg.version, 1);
    }

    #[test]
    fn import_drops_esc_binding() {
        let json = r#"{
            "version": 1,
            "hotkeys": { "summon": "Ctrl+Space", "direct_modifier": "Ctrl" },
            "theme": "system",
            "bindings": [
                { "key": "ESC", "type": "action", "action": "clipboard", "title": "剪贴" },
                { "key": "C", "type": "action", "action": "screenshot", "title": "截图" }
            ],
            "settings": {
                "clipboard_limit": 100,
                "screenshot_dir": "",
                "launch_on_startup": false
            }
        }"#;
        let cfg = import_config_json(json).unwrap();
        assert!(cfg.binding_for_key("ESC").is_none());
        assert!(cfg.binding_for_key("C").is_some());
    }
}
