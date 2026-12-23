//! Глобальные хоткеи: регистрация, toggle/hold-режимы, ошибки -> откат к старым.

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

pub const ACT_OVERLAY: &str = "overlay";
pub const ACT_PLAY_PAUSE: &str = "play_pause";
pub const ACT_NEXT: &str = "next";
pub const ACT_PREV: &str = "prev";
pub const ACT_DND: &str = "dnd";
pub const ACT_CLEAR: &str = "clear";

/// true, если регистрация хоткеев приостановлена (идёт запись в рекордере).
pub struct Suspended(pub std::sync::atomic::AtomicBool);

fn register_one(app: &AppHandle, action: &'static str, combo: &str) -> Result<(), String> {
    let sc: Shortcut = combo
        .parse()
        .map_err(|e| format!("«{combo}»: {e}"))?;
    let apph = app.clone();
    app.global_shortcut()
        .on_shortcut(sc, move |_app, _sc, event: ShortcutEvent| {
            handle(&apph, action, event);
        })
        .map_err(|e| format!("«{combo}»: {e}"))
}

fn handle(app: &AppHandle, action: &'static str, event: ShortcutEvent) {
    let settings = app
        .try_state::<crate::settings_store::SettingsState>()
        .map(|s| s.0.lock().unwrap().hold_mode)
        .unwrap_or(false);
    match action {
        ACT_OVERLAY => {
            if settings {
                // Hold-режим: показ при нажатии, скрытие при отпускании.
                if event.state == ShortcutState::Pressed {
                    crate::overlay::show(app);
                } else {
                    crate::overlay::hide(app);
                }
            } else if event.state == ShortcutState::Pressed {
                crate::overlay::toggle(app);
            }
        }
        ACT_PLAY_PAUSE => {
            if event.state == ShortcutState::Pressed {
                tauri::async_runtime::spawn(crate::system::media_action("play_pause", None));
            }
        }
        ACT_NEXT => {
            if event.state == ShortcutState::Pressed {
                tauri::async_runtime::spawn(crate::system::media_action("next", None));
            }
        }
        ACT_PREV => {
            if event.state == ShortcutState::Pressed {
                tauri::async_runtime::spawn(crate::system::media_action("prev", None));
            }
        }
        ACT_DND => {
            if event.state == ShortcutState::Pressed {
                let _ = crate::notifications::toggle_dnd(app);
            }
        }
        ACT_CLEAR => {
            if event.state == ShortcutState::Pressed {
                crate::notifications::clear_all(app);
            }
        }
        _ => {}
    }
}

/// Регистрирует все хоткеи из настроек. При ошибке нового комбо возвращается ошибка,
/// остальные (старые) комбинации остаются рабочими.
pub fn register_all(app: &AppHandle) -> Result<(), String> {
    let suspended = app
        .try_state::<Suspended>()
        .map(|s| s.0.load(std::sync::atomic::Ordering::Relaxed))
        .unwrap_or(false);
    if suspended {
        return Ok(());
    }
    let gs = app.global_shortcut();
    gs.unregister_all().map_err(|e| e.to_string())?;
    let s = app.state::<crate::settings_store::SettingsState>();
    let settings = s.0.lock().unwrap().clone();

    let mut errors: Vec<String> = Vec::new();
    if let Err(e) = register_one(app, ACT_OVERLAY, &settings.hotkey_overlay) {
        // Критичный хоткей не встал — пробуем резервный.
        let fallback = "ctrl+alt+g";
        eprintln!("[glass-overlay] overlay hotkey failed ({e}), fallback: {fallback}");
        if let Err(e2) = register_one(app, ACT_OVERLAY, fallback) {
            errors.push(e2);
        }
    }
    let pairs: [(&'static str, &String); 5] = [
        (ACT_PLAY_PAUSE, &settings.hotkey_play_pause),
        (ACT_NEXT, &settings.hotkey_next),
        (ACT_PREV, &settings.hotkey_prev),
        (ACT_DND, &settings.hotkey_dnd),
        (ACT_CLEAR, &settings.hotkey_clear),
    ];
    for (action, combo) in pairs {
        if combo.trim().is_empty() {
            continue;
        }
        if let Err(e) = register_one(app, action, combo) {
            eprintln!("[glass-overlay] hotkey {action} failed: {e}");
            errors.push(e);
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

pub fn set_suspended(app: &AppHandle, on: bool) {
    if let Some(s) = app.try_state::<Suspended>() {
        s.0.store(on, std::sync::atomic::Ordering::Relaxed);
    }
    if on {
        let _ = app.global_shortcut().unregister_all();
    } else {
        let _ = register_all(app);
    }
}
