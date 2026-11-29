use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

fn default_activity_type() -> String {
    "playing".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PresenceButton {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceData {
    #[serde(default = "default_activity_type")]
    pub activity_type: String, // "playing" | "listening" | "watching" | "competing"
    #[serde(default)]
    pub party_size: Option<i32>,
    #[serde(default)]
    pub party_max: Option<i32>,
    pub details: String,
    pub state: String,
    pub timer_mode: String, // "none" | "elapsed" | "countdown"
    pub countdown_minutes: u64,
    pub large_image: String,
    pub large_text: String,
    pub small_image: String,
    pub small_text: String,
    pub button1: PresenceButton,
    pub button2: PresenceButton,
}

impl Default for PresenceData {
    fn default() -> Self {
        Self {
            activity_type: default_activity_type(),
            party_size: None,
            party_max: None,
            details: "Grinding Ranked".into(),
            state: "In Lobby • Open Mic".into(),
            timer_mode: "elapsed".into(),
            countdown_minutes: 30,
            large_image: String::new(),
            large_text: "Presence Studio".into(),
            small_image: String::new(),
            small_text: String::new(),
            button1: PresenceButton {
                label: "Watch Live".into(),
                url: "https://youtube.com".into(),
            },
            button2: PresenceButton::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub presence: PresenceData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoRule {
    pub keyword: String,
    pub preset_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub app_id: String,
    pub license_key: String,
    pub active_presence: PresenceData,
    pub presets: Vec<Preset>,
    pub auto_rules: Vec<AutoRule>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_presence = PresenceData::default();
        Self {
            app_id: String::new(),
            license_key: String::new(),
            active_presence: default_presence.clone(),
            presets: vec![
                Preset {
                    id: "ranked".into(),
                    name: "Ranked Grind".into(),
                    presence: default_presence,
                },
                Preset {
                    id: "editing".into(),
                    name: "Editing Videos".into(),
                    presence: PresenceData {
                        activity_type: default_activity_type(),
                        party_size: None,
                        party_max: None,
                        details: "Cutting Highlights".into(),
                        state: "Rendering Timeline".into(),
                        timer_mode: "elapsed".into(),
                        countdown_minutes: 30,
                        large_image: String::new(),
                        large_text: "Video Editing".into(),
                        small_image: String::new(),
                        small_text: String::new(),
                        button1: PresenceButton::default(),
                        button2: PresenceButton::default(),
                    },
                },
            ],
            auto_rules: vec![],
        }
    }
}

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to locate app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    Ok(dir.join("config.json"))
}

pub fn load_config(app: &AppHandle) -> AppConfig {
    let Ok(path) = config_path(app) else {
        return AppConfig::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_config(app: &AppHandle, config: &AppConfig) -> Result<(), String> {
    let path = config_path(app)?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed to write config: {e}"))
}

/// Offline key check format: PS-XXXX-CCCC
/// Replace SECRET_SALT with your own private number before shipping builds.
pub fn verify_offline_key(key: &str) -> bool {
    const SECRET_SALT: u32 = 7391;
    let parts: Vec<&str> = key.trim().split('-').collect();
    if parts.len() != 3 || parts[0] != "PS" || parts[1].len() != 4 || parts[2].len() != 4 {
        return false;
    }
    let Ok(seed) = u32::from_str_radix(parts[1], 16) else {
        return false;
    };
    let expected = ((seed.wrapping_mul(2654435761)) ^ SECRET_SALT) & 0xFFFF;
    format!("{:04X}", expected) == parts[2].to_uppercase()
}
