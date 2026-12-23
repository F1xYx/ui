//! Glass Overlay — центр управления в стиле iOS 26 Liquid Glass
//! поверх всех окон, включая полноэкранные.

mod commands;
mod notifications;
mod overlay;
mod settings_store;
mod shortcuts;
mod system;

use settings_store::SettingsState;
use std::time::Duration;
use tauri::{Emitter, Manager};

fn tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let toggle = MenuItem::with_id(app, "toggle", "Показать / скрыть", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Настройки", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &settings, &quit])?;
    TrayIconBuilder::new()
        .icon(tauri::include_image!("icons/32x32.png"))
        .tooltip("Glass Overlay")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => overlay::toggle(app),
            "settings" => overlay::open_settings(app),
            "quit" => {
                // Восстанавливаем гамму (ночной свет) перед выходом.
                let state = app.state::<system::SystemState>();
                let mut night = state.night.lock().unwrap();
                let _ = system::night_set_state(&mut night, false);
                overlay::quit(app);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                overlay::toggle(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn start_pollers(app: tauri::AppHandle) {
    // Медиа: опрос активной сессии раз в секунду (позиция обновляется отдельно).
    let a1 = app.clone();
    std::thread::spawn(move || loop {
        let (prefer, cover, selected) = {
            let st = a1.state::<system::SystemState>();
            let np_sel = st.selected.lock().unwrap().clone();
            let s = a1.state::<SettingsState>();
            let g = s.0.lock().unwrap();
            (g.media_prefer.clone(), g.cover_art, np_sel)
        };
        let np = tauri::async_runtime::block_on(system::now_playing(
            &prefer,
            cover,
            selected.as_deref(),
        ));
        {
            let st = a1.state::<system::SystemState>();
            *st.np.lock().unwrap() = np.clone();
        }
        let _ = a1.emit("media://now-playing", np);
        std::thread::sleep(Duration::from_secs(1));
    });

    // Список сессий плееров: раз в 3 секунды.
    let a1b = app.clone();
    std::thread::spawn(move || loop {
        let sessions = tauri::async_runtime::block_on(system::media_sessions());
        {
            let st = a1b.state::<system::SystemState>();
            *st.sessions.lock().unwrap() = sessions.clone();
        }
        let _ = a1b.emit("media://sessions", sessions);
        std::thread::sleep(Duration::from_secs(3));
    });

    // Статистика системы: раз в 3 секунды.
    let a2 = app.clone();
    std::thread::spawn(move || loop {
        let st = a2.state::<system::SystemState>();
        let stats = system::update_stats(&st);
        let _ = a2.emit("system://stats", stats);
        std::thread::sleep(Duration::from_secs(3));
    });

    // Уведомления: раз в 2 секунды.
    let a3 = app.clone();
    std::thread::spawn(move || loop {
        notifications::poll(&a3);
        std::thread::sleep(Duration::from_secs(2));
    });
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let settings = settings_store::load(app.handle());
            app.manage(SettingsState(std::sync::Mutex::new(settings.clone())));
            app.manage(system::SystemState::new());
            app.manage(notifications::NotificationsState::default());
            app.manage(overlay::OverlayState {
                shown: std::sync::atomic::AtomicBool::new(false),
            });
            app.manage(shortcuts::Suspended(std::sync::atomic::AtomicBool::new(
                false,
            )));

            overlay::create_overlay(app.handle())?;
            if let Err(e) = shortcuts::register_all(app.handle()) {
                eprintln!("[glass-overlay] хоткеи: {e}");
            }

            if settings.autostart {
                use tauri_plugin_autostart::ManagerExt;
                let _ = app.autolaunch().enable();
            }

            tray(app.handle())?;
            start_pollers(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings_get,
            commands::settings_set,
            commands::settings_export,
            commands::settings_import,
            commands::overlay_hide,
            commands::overlay_toggle,
            commands::open_settings,
            commands::media_get,
            commands::media_action,
            commands::media_sessions,
            commands::media_select,
            commands::night_set,
            commands::night_get,
            commands::quit_app,
            commands::volume_get,
            commands::volume_set,
            commands::volume_mute,
            commands::brightness_get,
            commands::brightness_set,
            commands::stats_get,
            commands::notifications_get,
            commands::notifications_dismiss,
            commands::notifications_clear,
            commands::dnd_toggle,
            commands::dnd_set,
            commands::conn_status,
            commands::conn_toggle,
            commands::tile_action,
            commands::version_get,
            commands::open_url,
            commands::shortcuts_suspend,
            commands::autostart_set,
        ])
        .run(tauri::generate_context!())
        .expect("Glass Overlay не смог запуститься");
}
