//! Команды, вызываемые из фронтенда.

use crate::{
    notifications, overlay, settings_store::{self, Settings, SettingsState}, shortcuts, system,
};
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub fn settings_get(app: AppHandle) -> Settings {
    app.state::<SettingsState>().0.lock().unwrap().clone()
}

#[tauri::command]
pub fn settings_set(app: AppHandle, settings: Settings) -> Result<(), String> {
    {
        let st = app.state::<SettingsState>();
        *st.0.lock().unwrap() = settings.clone();
    }
    settings_store::save(&app, &settings);
    if let Err(e) = shortcuts::register_all(&app) {
        eprintln!("[glass-overlay] перерегистрация хоткеев: {e}");
        let _ = app.emit("shortcuts://error", e);
    }
    {
        use tauri_plugin_autostart::ManagerExt;
        let al = app.autolaunch();
        let result = if settings.autostart {
            al.enable()
        } else {
            al.disable()
        };
        if let Err(e) = result {
            eprintln!("[glass-overlay] autostart: {e}");
        }
    }
    let _ = app.emit("settings://changed", &settings);
    Ok(())
}

#[tauri::command]
pub fn overlay_hide(app: AppHandle) {
    overlay::hide(&app);
}

#[tauri::command]
pub fn overlay_toggle(app: AppHandle) {
    overlay::toggle(&app);
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    overlay::open_settings(&app);
}

#[tauri::command]
pub fn media_get(app: AppHandle) -> Option<system::NowPlaying> {
    app.state::<system::SystemState>().np.lock().unwrap().clone()
}

#[tauri::command]
pub async fn media_action(app: AppHandle, action: String) {
    let selected = app
        .state::<system::SystemState>()
        .selected
        .lock()
        .unwrap()
        .clone();
    system::media_action(&action, selected).await;
}

#[tauri::command]
pub async fn media_sessions(app: AppHandle) -> Vec<system::MediaSessionInfo> {
    let list = system::media_sessions().await;
    *app.state::<system::SystemState>().sessions.lock().unwrap() = list.clone();
    list
}

#[tauri::command]
pub fn media_select(app: AppHandle, id: String) {
    *app.state::<system::SystemState>().selected.lock().unwrap() = Some(id);
}

#[tauri::command]
pub fn night_set(app: AppHandle, on: bool) -> Result<bool, String> {
    let state = app.state::<system::SystemState>();
    let mut night = state.night.lock().unwrap();
    let result = system::night_set_state(&mut night, on);
    drop(night);
    if let Ok(v) = &result {
        let _ = app.emit("system://night", *v);
    }
    result
}

#[tauri::command]
pub fn night_get(app: AppHandle) -> bool {
    app.state::<system::SystemState>().night.lock().unwrap().on
}

#[tauri::command]
pub fn volume_get() -> Result<system::VolumeState, String> {
    system::volume_get()
}

#[tauri::command]
pub fn volume_set(v: f64) -> Result<(), String> {
    system::volume_set(v)
}

#[tauri::command]
pub fn volume_mute() -> Result<bool, String> {
    system::volume_toggle_mute()
}

#[tauri::command]
pub fn brightness_get() -> Result<f64, String> {
    system::brightness_get()
}

#[tauri::command]
pub fn brightness_set(v: f64) -> Result<(), String> {
    system::brightness_set(v)
}

#[tauri::command]
pub fn stats_get(app: AppHandle) -> system::Stats {
    let state = app.state::<system::SystemState>();
    system::update_stats(&state)
}

#[tauri::command]
pub fn notifications_get(app: AppHandle) -> notifications::NotifState {
    notifications::current_state(&app)
}

#[tauri::command]
pub fn notifications_dismiss(app: AppHandle, id: String) {
    notifications::dismiss(&app, &id);
}

#[tauri::command]
pub fn notifications_clear(app: AppHandle) {
    notifications::clear_all(&app);
}

#[tauri::command]
pub fn dnd_toggle(app: AppHandle) -> Result<bool, String> {
    notifications::toggle_dnd(&app)
}

#[tauri::command]
pub fn dnd_set(app: AppHandle, on: bool) {
    notifications::set_dnd(&app, on);
}

#[tauri::command]
pub async fn conn_status(_app: AppHandle) -> Result<std::collections::HashMap<String, String>, String> {
    system::conn_status().await
}

#[tauri::command]
pub async fn conn_toggle(kind: String) -> Result<bool, String> {
    system::conn_toggle(&kind).await
}

#[tauri::command]
pub fn tile_action(name: String) -> Result<String, String> {
    system::tile_action(&name)
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    // Восстанавливаем исходную гамму дисплеев перед выходом.
    {
        let state = app.state::<system::SystemState>();
        let mut night = state.night.lock().unwrap();
        let _ = system::night_set_state(&mut night, false);
    }
    overlay::quit(&app);
}

#[tauri::command]
pub fn version_get(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn shortcuts_suspend(app: AppHandle, on: bool) {
    shortcuts::set_suspended(&app, on);
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, on: bool) -> Result<(), String> {
    {
        let st = app.state::<SettingsState>();
        st.0.lock().unwrap().autostart = on;
    }
    let s = settings_get(app.clone());
    settings_store::save(&app, &s);
    use tauri_plugin_autostart::ManagerExt;
    let al = app.autolaunch();
    if on {
        al.enable().map_err(|e| e.to_string())
    } else {
        al.disable().map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub fn settings_export(app: AppHandle) -> Result<String, String> {
    use tauri_plugin_dialog::DialogExt;
    let s = settings_get(app.clone());
    let json = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    let file = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .set_file_name("glass-overlay-settings.json")
        .blocking_save_file();
    let Some(file) = file else {
        return Err("отменено".into());
    };
    let path = match file {
        tauri_plugin_dialog::FilePath::Path(p) => p,
        tauri_plugin_dialog::FilePath::Url(_) => return Err("недопустимый путь".into()),
    };
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn settings_import(app: AppHandle) -> Result<String, String> {
    use tauri_plugin_dialog::DialogExt;
    let file = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .blocking_pick_file();
    let Some(file) = file else {
        return Err("отменено".into());
    };
    let path = match file {
        tauri_plugin_dialog::FilePath::Path(p) => p,
        tauri_plugin_dialog::FilePath::Url(_) => return Err("недопустимый путь".into()),
    };
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let parsed: Settings = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    settings_set(app, parsed)?;
    Ok("настройки применены".into())
}
