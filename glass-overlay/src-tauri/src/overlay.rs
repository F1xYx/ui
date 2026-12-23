//! Окно-оверлей: предсоздаётся скрытым, показывает/скрывает мгновенно,
//! всегда поверх полноэкранных приложений и без кражи фокуса.

use tauri::{AppHandle, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl};

pub const OVERLAY_LABEL: &str = "overlay";

pub struct OverlayState {
    /// AtomicBool вместо bool: State<'_, T> в tauri 2 не реализует DerefMut,
    /// поэтому управляемое состояние меняется через атомик.
    pub shown: std::sync::atomic::AtomicBool,
}

pub fn create_overlay(app: &AppHandle) -> tauri::Result<()> {
    let win = tauri::WebviewWindowBuilder::new(
        app,
        OVERLAY_LABEL,
        WebviewUrl::App("overlay.html".into()),
    )
    .title("Glass Overlay")
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .closable(false)
    .visible(false)
    .focused(false)
    .build()?;

    // Родное размытие фона за окном (windows: acrylic, macos: vibrancy).
    // В случае ошибки остаётся CSS-полупрозрачность — дизайн сохраняется.
    #[cfg(target_os = "windows")]
    {
        let _ = win.set_effects(tauri::utils::config::WindowEffectsConfig {
            effects: vec![tauri::window::Effect::Acrylic],
            state: None,
            radius: None,
            color: None,
            interactive: false,
        });
    }
    #[cfg(target_os = "macos")]
    {
        let _ = win.set_effects(tauri::utils::config::WindowEffectsConfig {
            effects: vec![tauri::window::Effect::UnderWindowBackground],
            state: None,
            radius: None,
            color: None,
            interactive: false,
        });
    }

    #[cfg(target_os = "windows")]
    if let Err(e) = windows_tweaks(&win) {
        log_warn(&format!("windows tweaks: {e}"));
    }
    #[cfg(target_os = "macos")]
    macos_tweaks(&win);

    win.hide()?;
    Ok(())
}

fn log_warn(msg: &str) {
    eprintln!("[glass-overlay] {msg}");
}

#[cfg(target_os = "windows")]
fn windows_tweaks(win: &tauri::WebviewWindow) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
    };
    // HWND из tauri (свой стек windows-rs) -> HWND текущей версии windows crate.
    let raw = win.hwnd().map_err(|e| e.to_string())?;
    let hwnd = HWND(raw.0 as *mut std::ffi::c_void);
    unsafe {
        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let ex = (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, old | ex);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_tweaks(win: &tauri::WebviewWindow) {
    use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask};
    let Ok(ptr) = win.ns_window() else { return };
    unsafe {
        let w = ptr as *mut NSWindow;
        if let Some(w) = w.as_ref() {
            // NonactivatingPanel: окно не перехватывает фокус приложений.
            let mask = w.styleMask() | NSWindowStyleMask::NonactivatingPanel;
            w.setStyleMask(mask);
            // Виден на всех Space/рабочих столах, в том числе в fullscreen-приложениях.
            w.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
            // Уровень выше полноэкранных окон (NSScreenSaverWindowLevel = 1000).
            w.setLevel(1000);
            let _ = w.setOpaque(false);
        }
    }
    let _ = win.set_always_on_top(true);
}

/// Точка курсора. Windows/Linux — физические пиксели; macOS — точки NSEvent.
pub fn cursor_point() -> (f64, f64) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut p = POINT { x: 0, y: 0 };
        unsafe {
            if GetCursorPos(&mut p).is_ok() {
                return (p.x as f64, p.y as f64);
            }
        }
        (0.0, 0.0)
    }
    #[cfg(target_os = "macos")]
    {
        unsafe {
            use objc2_app_kit::NSEvent;
            let loc = NSEvent::mouseLocation();
            (loc.x as f64, loc.y as f64)
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // Wayland не даёт глобальную позицию курсора без протоколов композитора:
        // используем основной монитор (задокументировано в README).
        (f64::MAX, f64::MAX)
    }
}

fn pick_monitor(app: &AppHandle, monitor_pref: &str) -> Option<Monitor> {
    let monitors: Vec<Monitor> = app.available_monitors().unwrap_or_default();
    if monitors.is_empty() {
        return None;
    }
    let primary = app
        .primary_monitor()
        .ok()
        .flatten()
        .unwrap_or_else(|| monitors[0].clone());
    if monitor_pref == "primary" {
        return Some(primary);
    }
    let (cx, cy) = cursor_point();
    if cx == f64::MAX {
        return Some(primary);
    }
    for m in &monitors {
        let pos = m.position();
        let size = m.size();
        #[cfg(target_os = "macos")]
        {
            // Переводим в координаты NSEvent: точки, y от нижнего края глобального экрана.
            let s = m.scale_factor();
            let total_h: f64 = monitors
                .iter()
                .map(|mm| mm.size().height as f64 / mm.scale_factor())
                .fold(0.0, f64::max);
            let x0 = pos.x as f64 / s;
            let y0 = total_h - (pos.y as f64 + size.height as f64) / s;
            let w = size.width as f64 / s;
            let h = size.height as f64 / s;
            if cx >= x0 && cx <= x0 + w && cy >= y0 && cy <= y0 + h {
                return Some(m.clone());
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let (x0, y0) = (pos.x as f64, pos.y as f64);
            let (w, h) = (size.width as f64, size.height as f64);
            if cx >= x0 && cx <= x0 + w && cy >= y0 && cy <= y0 + h {
                return Some(m.clone());
            }
        }
    }
    Some(primary)
}

pub fn show(app: &AppHandle) {
    let Some(win) = app.get_webview_window(OVERLAY_LABEL) else { return };
    let monitor_pref = app
        .try_state::<crate::settings_store::SettingsState>()
        .map(|s| s.0.lock().unwrap().monitor.clone())
        .unwrap_or_else(|| "cursor".to_string());
    if let Some(m) = pick_monitor(app, &monitor_pref) {
        let _ = win.set_position(PhysicalPosition::new(m.position().x, m.position().y));
        let _ = win.set_size(PhysicalSize::new(m.size().width, m.size().height));
    }
    let _ = win.show();
    if let Some(state) = app.try_state::<OverlayState>() {
        state.shown.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    use tauri::Emitter;
    let _ = app.emit("overlay://visibility", true);
}

pub fn hide(app: &AppHandle) {
    let Some(win) = app.get_webview_window(OVERLAY_LABEL) else { return };
    let _ = win.hide();
    if let Some(state) = app.try_state::<OverlayState>() {
        state.shown.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    use tauri::Emitter;
    let _ = app.emit("overlay://visibility", false);
}

pub fn toggle(app: &AppHandle) {
    let shown = app
        .try_state::<OverlayState>()
        .map(|s| s.shown.load(std::sync::atomic::Ordering::Relaxed))
        .unwrap_or(false);
    if shown {
        hide(app);
    } else {
        show(app);
    }
}

pub fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let _ = tauri::WebviewWindowBuilder::new(
        app,
        "settings",
        WebviewUrl::App("settings.html".into()),
    )
    .title("Glass Overlay — Настройки")
    .inner_size(820.0, 600.0)
    .min_inner_size(760.0, 540.0)
    .resizable(true)
    .build();
}

pub fn quit(app: &AppHandle) {
    app.exit(0);
}
