//! Хранилище настроек: JSON-файл в каталоге данных приложения.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub hotkey_overlay: String,
    pub hotkey_play_pause: String,
    pub hotkey_next: String,
    pub hotkey_prev: String,
    pub hotkey_dnd: String,
    pub hotkey_clear: String,
    pub hold_mode: bool,
    pub language: String,
    pub theme: String,
    pub blur: f64,
    pub transparency: f64,
    pub grain: f64,
    pub radius: f64,
    pub accent: String,
    pub position: String,
    pub screen_mask: bool,
    pub autostart: bool,
    pub monitor: String,
    pub tiles: Vec<String>,
    pub notifications_enabled: bool,
    pub notifications_max: usize,
    pub muted_apps: Vec<String>,
    pub media_prefer: Vec<String>,
    pub cover_art: bool,
    pub city: String,
}

impl Default for Settings {
    fn default() -> Self {
        let overlay_hotkey = if cfg!(target_os = "macos") {
            "alt+space".to_string()
        } else {
            "ctrl+shift+space".to_string()
        };
        Self {
            hotkey_overlay: overlay_hotkey,
            hotkey_play_pause: String::new(),
            hotkey_next: String::new(),
            hotkey_prev: String::new(),
            hotkey_dnd: String::new(),
            hotkey_clear: String::new(),
            hold_mode: false,
            language: "ru".to_string(),
            theme: "auto".to_string(),
            blur: 40.0,
            transparency: 1.0,
            grain: 0.05,
            radius: 32.0,
            accent: "#0A84FF".to_string(),
            position: "center".to_string(),
            screen_mask: true,
            autostart: false,
            monitor: "cursor".to_string(),
            tiles: vec![
                "shot".to_string(),
                "sleep".to_string(),
                "desk".to_string(),
                "lock".to_string(),
            ],
            notifications_enabled: true,
            notifications_max: 20,
            muted_apps: vec![],
            media_prefer: vec![],
            cover_art: true,
            city: "Москва".to_string(),
        }
    }
}

pub struct SettingsState(pub Mutex<Settings>);

fn config_path(app: &tauri::AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    let _ = fs::create_dir_all(&dir);
    dir.join("settings.json")
}

pub fn load(app: &tauri::AppHandle) -> Settings {
    let path = config_path(app);
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save(app: &tauri::AppHandle, settings: &Settings) {
    let path = config_path(app);
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}
