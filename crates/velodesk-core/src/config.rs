use anyhow::Result;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use velodesk_proto::{MacroStep, PrivacyConfig, UnlockCapabilityStatus};

static CONFIG_DIR_OVERRIDE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

fn config_dir_override_slot() -> &'static Mutex<Option<PathBuf>> {
    CONFIG_DIR_OVERRIDE.get_or_init(|| Mutex::new(None))
}

/// Overrides the config directory used by `app_config_dir()` (useful when running as a
/// `LocalSystem` Windows Service so it shares `C:\ProgramData\VeloDesk` or a user profile dir).
pub fn set_config_dir_override(path: PathBuf) {
    let mut slot = config_dir_override_slot()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *slot = Some(path);
}

#[cfg(test)]
fn clear_config_dir_override() {
    let mut slot = config_dir_override_slot()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *slot = None;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostPersistentConfig {
    pub device_id: String,
    pub host_name: String,
    pub listen_port: u16,
    pub relay_url: Option<String>,
    pub temp_code: String,
    pub permanent_password: Option<String>,
    pub privacy: PrivacyConfig,
}

impl Default for HostPersistentConfig {
    fn default() -> Self {
        let mut rng = rand::rng();
        let id_num: u32 = rng.random_range(100_000_000..999_999_999);
        let code_num: u32 = rng.random_range(100_000..999_999);
        let host_name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "VeloDesk-Host".to_string());
        Self {
            device_id: format!("{id_num}"),
            host_name,
            listen_port: 19770,
            relay_url: None,
            temp_code: format!("{code_num}"),
            permanent_password: None,
            privacy: PrivacyConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedDevice {
    pub id: String,
    pub name: String,
    pub device_id: String,
    pub direct_addr: String,
    pub relay_url: Option<String>,
    pub access_code: String,
    pub os: String,
    pub monitor_count: u16,
    pub last_connected_ms: Option<u64>,
    pub preferred_preset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutItem {
    pub id: String,
    pub label: String,
    pub accent: String,
    pub is_macro: bool,
    pub keys: Vec<String>,
    pub hold_ms: u32,
    pub steps: Vec<MacroStep>,
    pub pinned: bool,
}

pub fn app_config_dir() -> Result<PathBuf> {
    let dir = {
        let slot = config_dir_override_slot()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(ref override_dir) = *slot {
            override_dir.clone()
        } else if let Some(env_dir) = std::env::var_os("VELODESK_CONFIG_DIR") {
            let trimmed = env_dir.to_string_lossy().trim().to_string();
            if !trimmed.is_empty() {
                PathBuf::from(trimmed)
            } else {
                default_config_dir()?
            }
        } else {
            default_config_dir()?
        }
    };
    if !dir.exists() {
        fs::create_dir_all(&dir)?;
    }
    Ok(dir)
}

fn default_config_dir() -> Result<PathBuf> {
    let base = dirs::config_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| anyhow::anyhow!("cannot determine user config directory"))?;
    Ok(base.join("velodesk"))
}

fn strip_utf8_bom(s: &str) -> &str {
    s.trim_start_matches('\u{feff}')
}

pub fn load_host_config() -> Result<HostPersistentConfig> {
    let path = app_config_dir()?.join("host_config.json");
    if path.exists() {
        let content = fs::read_to_string(&path)?;
        if let Ok(cfg) = serde_json::from_str::<HostPersistentConfig>(strip_utf8_bom(&content)) {
            return Ok(cfg);
        }
    }
    let cfg = HostPersistentConfig::default();
    save_host_config(&cfg)?;
    Ok(cfg)
}

pub fn save_host_config(cfg: &HostPersistentConfig) -> Result<()> {
    let path = app_config_dir()?.join("host_config.json");
    let json = serde_json::to_string_pretty(cfg)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn load_devices() -> Result<Vec<SavedDevice>> {
    let path = app_config_dir()?.join("devices.json");
    if path.exists() {
        let content = fs::read_to_string(&path)?;
        if let Ok(items) = serde_json::from_str::<Vec<SavedDevice>>(strip_utf8_bom(&content)) {
            return Ok(items);
        }
    }
    Ok(Vec::new())
}

pub fn save_devices(devices: &[SavedDevice]) -> Result<()> {
    let path = app_config_dir()?.join("devices.json");
    fs::write(path, serde_json::to_string_pretty(devices)?)?;
    Ok(())
}

pub fn default_shortcuts() -> Vec<ShortcutItem> {
    vec![
        ShortcutItem {
            id: "preset-cad".into(),
            label: "Ctrl+Alt+Del".into(),
            accent: "amber".into(),
            is_macro: false,
            keys: vec!["ControlLeft".into(), "AltLeft".into(), "Delete".into()],
            hold_ms: 60,
            steps: vec![],
            pinned: true,
        },
        ShortcutItem {
            id: "preset-taskmgr".into(),
            label: "任务管理器".into(),
            accent: "cyan".into(),
            is_macro: false,
            keys: vec!["ControlLeft".into(), "ShiftLeft".into(), "Escape".into()],
            hold_ms: 50,
            steps: vec![],
            pinned: true,
        },
        ShortcutItem {
            id: "preset-desktop".into(),
            label: "显示桌面".into(),
            accent: "cyan".into(),
            is_macro: false,
            keys: vec!["MetaLeft".into(), "KeyD".into()],
            hold_ms: 50,
            steps: vec![],
            pinned: true,
        },
        ShortcutItem {
            id: "preset-alttab".into(),
            label: "切换窗口".into(),
            accent: "slate".into(),
            is_macro: false,
            keys: vec!["AltLeft".into(), "Tab".into()],
            hold_ms: 50,
            steps: vec![],
            pinned: true,
        },
        ShortcutItem {
            id: "preset-lock".into(),
            label: "快速锁屏".into(),
            accent: "rose".into(),
            is_macro: false,
            keys: vec!["MetaLeft".into(), "KeyL".into()],
            hold_ms: 50,
            steps: vec![],
            pinned: true,
        },
        ShortcutItem {
            id: "preset-snip".into(),
            label: "区域截图".into(),
            accent: "cyan".into(),
            is_macro: false,
            keys: vec!["MetaLeft".into(), "ShiftLeft".into(), "KeyS".into()],
            hold_ms: 50,
            steps: vec![],
            pinned: true,
        },
        ShortcutItem {
            id: "preset-close".into(),
            label: "Alt+F4".into(),
            accent: "rose".into(),
            is_macro: false,
            keys: vec!["AltLeft".into(), "F4".into()],
            hold_ms: 50,
            steps: vec![],
            pinned: false,
        },
    ]
}

pub fn load_shortcuts() -> Result<Vec<ShortcutItem>> {
    let path = app_config_dir()?.join("shortcuts.json");
    if path.exists() {
        let content = fs::read_to_string(&path)?;
        if let Ok(items) = serde_json::from_str::<Vec<ShortcutItem>>(strip_utf8_bom(&content)) {
            return Ok(items);
        }
    }
    let items = default_shortcuts();
    save_shortcuts(&items)?;
    Ok(items)
}

pub fn save_shortcuts(items: &[ShortcutItem]) -> Result<()> {
    let path = app_config_dir()?.join("shortcuts.json");
    fs::write(path, serde_json::to_string_pretty(items)?)?;
    Ok(())
}

pub fn store_unlock_credential(secret: &str) -> Result<()> {
    let path = app_config_dir()?.join("unlock_vault.bin");
    let encrypted = crate::platform::protect_secret(secret.as_bytes())?;
    fs::write(&path, encrypted)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn load_unlock_credential() -> Result<Option<String>> {
    let path = app_config_dir()?.join("unlock_vault.bin");
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read(path)?;
    let plain = crate::platform::unprotect_secret(&data)?;
    Ok(Some(String::from_utf8(plain)?))
}

pub fn clear_unlock_credential() -> Result<()> {
    let path = app_config_dir()?.join("unlock_vault.bin");
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn unlock_capability_status() -> UnlockCapabilityStatus {
    let configured = app_config_dir()
        .map(|d| d.join("unlock_vault.bin").exists())
        .unwrap_or(false);
    crate::platform::platform_unlock_status(configured)
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_CFG_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn config_dir_override_and_env_var_take_precedence() {
        let _guard = TEST_CFG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let base_tmp = std::env::temp_dir().join(format!(
            "velodesk_cfg_test_{}",
            std::process::id()
        ));
        let env_dir = base_tmp.join("from_env");
        let override_dir = base_tmp.join("from_override");
        let prev_env = std::env::var_os("VELODESK_CONFIG_DIR");

        clear_config_dir_override();
        std::env::set_var("VELODESK_CONFIG_DIR", &env_dir);
        let resolved_env = app_config_dir().expect("resolve env config dir");
        assert_eq!(resolved_env, env_dir);
        assert!(resolved_env.exists());

        set_config_dir_override(override_dir.clone());
        let resolved_override = app_config_dir().expect("resolve override config dir");
        assert_eq!(resolved_override, override_dir);
        assert!(resolved_override.exists());

        clear_config_dir_override();
        match prev_env {
            Some(v) => std::env::set_var("VELODESK_CONFIG_DIR", v),
            None => std::env::remove_var("VELODESK_CONFIG_DIR"),
        }
        let _ = fs::remove_dir_all(&base_tmp);
    }

    #[test]
    fn load_configs_strip_leading_utf8_bom_without_resetting() {
        let _guard = TEST_CFG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let base_tmp = std::env::temp_dir().join(format!(
            "velodesk_bom_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base_tmp);
        fs::create_dir_all(&base_tmp).unwrap();
        set_config_dir_override(base_tmp.clone());

        let mut cfg = HostPersistentConfig::default();
        cfg.device_id = "987654321".into();
        cfg.temp_code = "654321".into();
        cfg.host_name = "BomHost".into();
        let cfg_json = format!("\u{feff}{}", serde_json::to_string_pretty(&cfg).unwrap());
        fs::write(base_tmp.join("host_config.json"), cfg_json).unwrap();

        let loaded_cfg = load_host_config().unwrap();
        assert_eq!(loaded_cfg.device_id, "987654321");
        assert_eq!(loaded_cfg.temp_code, "654321");
        assert_eq!(loaded_cfg.host_name, "BomHost");

        let devices = vec![SavedDevice {
            id: "d1".into(),
            name: "Dev".into(),
            device_id: "111222333".into(),
            direct_addr: "127.0.0.1:19770".into(),
            relay_url: None,
            access_code: "123456".into(),
            os: "windows".into(),
            monitor_count: 1,
            last_connected_ms: None,
            preferred_preset: "balanced".into(),
        }];
        let dev_json = format!("\u{feff}{}", serde_json::to_string_pretty(&devices).unwrap());
        fs::write(base_tmp.join("devices.json"), dev_json).unwrap();
        let loaded_devs = load_devices().unwrap();
        assert_eq!(loaded_devs.len(), 1);
        assert_eq!(loaded_devs[0].device_id, "111222333");

        let shortcuts = vec![ShortcutItem {
            id: "custom-1".into(),
            label: "Custom".into(),
            accent: "cyan".into(),
            is_macro: false,
            keys: vec!["KeyA".into()],
            hold_ms: 40,
            steps: vec![],
            pinned: true,
        }];
        let sc_json = format!("\u{feff}{}", serde_json::to_string_pretty(&shortcuts).unwrap());
        fs::write(base_tmp.join("shortcuts.json"), sc_json).unwrap();
        let loaded_sc = load_shortcuts().unwrap();
        assert_eq!(loaded_sc.len(), 1);
        assert_eq!(loaded_sc[0].id, "custom-1");

        clear_config_dir_override();
        let _ = fs::remove_dir_all(&base_tmp);
    }
}
