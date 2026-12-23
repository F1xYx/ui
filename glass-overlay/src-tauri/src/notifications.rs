//! Уведомления: Windows — UserNotificationListener (с согласия пользователя),
//! Linux — dunstctl/makoctl, macOS — ограничение (см. README).

use serde::Serialize;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone, Debug)]
pub struct NotificationItem {
    pub id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub ts: i64,
}

#[derive(Serialize, Clone, Default)]
pub struct NotifState {
    pub items: Vec<NotificationItem>,
    pub dnd: bool,
    pub supported: bool,
}

pub struct NotificationsState {
    pub items: Mutex<Vec<NotificationItem>>,
    pub dnd: Mutex<bool>,
    pub dismissed: Mutex<HashSet<String>>,
    pub access_granted: AtomicBool,
}

impl Default for NotificationsState {
    fn default() -> Self {
        Self {
            items: Mutex::new(Vec::new()),
            dnd: Mutex::new(false),
            dismissed: Mutex::new(HashSet::new()),
            access_granted: AtomicBool::new(false),
        }
    }
}

pub fn current_state(app: &AppHandle) -> NotifState {
    let ns = app.state::<NotificationsState>();
    // Guards сохраняем в переменные: временные MutexGuard не должны
    // дропнуться раньше, чем соберётся итоговая структура.
    let items = ns.items.lock().unwrap().clone();
    let dnd = *ns.dnd.lock().unwrap();
    let state = NotifState {
        items,
        dnd,
        supported: true,
    };
    state
}

fn emit(app: &AppHandle) {
    let _ = app.emit("notifications://updated", current_state(app));
}

/// Периодический опрос новых уведомлений.
pub fn poll(app: &AppHandle) {
    let (enabled, max, muted) = {
        let s = app.state::<crate::settings_store::SettingsState>();
        let g = s.0.lock().unwrap();
        (g.notifications_enabled, g.notifications_max, g.muted_apps.clone())
    };
    let ns = app.state::<NotificationsState>();
    if !enabled {
        let mut items = ns.items.lock().unwrap();
        if !items.is_empty() {
            items.clear();
            drop(items);
            emit(app);
        }
        return;
    }
    let dnd_on = *ns.dnd.lock().unwrap();
    let fetched = tauri::async_runtime::block_on(fetch_new(app, &muted));
    match fetched {
        Ok(list) => {
            let mut items = ns.items.lock().unwrap();
            let dismissed = ns.dismissed.lock().unwrap();
            let known: HashSet<String> = items.iter().map(|i| i.id.clone()).collect();
            for item in list {
                // Режим «Не беспокоить»: сразу убираем тосты из Центра уведомлений,
                // чтобы они не висели ни в системе, ни в панели.
                if dnd_on {
                    #[cfg(target_os = "windows")]
                    if let Ok(num) = item.id.parse::<u32>() {
                        if let Ok(listener) = windows::UI::Notifications::Management::UserNotificationListener::Current() {
                            let _ = listener.RemoveNotification(num);
                        }
                    }
                    continue;
                }
                if known.contains(&item.id) || dismissed.contains(&item.id) {
                    continue;
                }
                if muted.iter().any(|m| !m.is_empty() && item.app.to_lowercase().contains(&m.to_lowercase())) {
                    continue;
                }
                items.push(item);
            }
            items.sort_by(|a, b| b.ts.cmp(&a.ts));
            items.truncate(max.max(1));
            drop(items);
            drop(dismissed);
            emit(app);
        }
        Err(e) => {
            // На этой ОС/у этого демона чтение недоступно — сообщаем фронтенду.
            let items = ns.items.lock().unwrap();
            if items.is_empty() {
                drop(items);
                let st = current_state(app);
                let _ = app.emit(
                    "notifications://updated",
                    NotifState { items: vec![], dnd: st.dnd, supported: false },
                );
                eprintln!("[glass-overlay] notifications: {e}");
            }
        }
    }
}

#[cfg(target_os = "windows")]
async fn fetch_new(_app: &AppHandle, _muted: &[String]) -> Result<Vec<NotificationItem>, String> {
    use windows::UI::Notifications::Management::{
        UserNotificationListener, UserNotificationListenerAccessStatus,
    };
    use windows::UI::Notifications::NotificationKinds;
    let listener = UserNotificationListener::Current().map_err(|e| e.to_string())?;
    let ns = _app.state::<NotificationsState>();
    if !ns.access_granted.load(Ordering::Relaxed) {
        // IAsyncOperation в windows 0.58 не реализует Future: ждём блокирующе через .get()
        // (функция вызывается из блокирующего poll-потока через block_on).
        let status = listener
            .RequestAccessAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        let ok = status == UserNotificationListenerAccessStatus::Allowed;
        ns.access_granted.store(ok, Ordering::Relaxed);
        if !ok {
            return Err("доступ к уведомлениям не выдан (Настройки Windows -> Уведомления)".into());
        }
    }
    let list = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let count = list.Size().map_err(|e| e.to_string())?;
    let generic = windows::core::HSTRING::from("ToastGeneric");
    let mut out = Vec::new();
    for i in 0..count {
        let n = list.GetAt(i).map_err(|e| e.to_string())?;
        let id = n.Id().map_err(|e| e.to_string())?.to_string();
        let ts_unix = if let Ok(t) = n.CreationTime() {
            (t.UniversalTime - 116_444_736_000_000_000) / 10_000_000
        } else {
            0
        };
        // Реальное имя приложения: в windows-rs 0.58 AUMID даёт пара
        // UserNotification::AppInfo -> AppUserModelId (нужна feature
        // "ApplicationModel"); DisplayName берём из реестра по AUMID.
        let app = {
            let aumid = n
                .AppInfo()
                .ok()
                .and_then(|info| {
                    info.AppUserModelId()
                        .ok()
                        .map(|a| a.to_string_lossy().to_string())
                })
                .unwrap_or_default();
            if aumid.is_empty() {
                "Windows".to_string()
            } else {
                crate::system::friendly_name(&aumid)
            }
        };
        let (mut title, mut body) = (String::new(), String::new());
        if let Ok(notification) = n.Notification() {
            if let Ok(visual) = notification.Visual() {
                if let Ok(binding) = visual.GetBinding(&generic) {
                    if let Ok(segments) = binding.GetTextElements() {
                        let seg_count = segments.Size().unwrap_or(0);
                        for j in 0..seg_count {
                            if let Ok(seg) = segments.GetAt(j) {
                                if let Ok(t) = seg.Text() {
                                    let text = t.to_string();
                                    if text.is_empty() {
                                        continue;
                                    }
                                    if title.is_empty() {
                                        title = text;
                                    } else {
                                        if !body.is_empty() {
                                            body.push(' ');
                                        }
                                        body.push_str(&text);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        out.push(NotificationItem {
            id,
            app,
            title,
            body,
            ts: ts_unix,
        });
    }
    Ok(out)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn json_val(o: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> String {
    for k in keys {
        if let Some(v) = o.get(*k) {
            match v {
                serde_json::Value::String(s) => return s.clone(),
                serde_json::Value::Number(n) => return n.to_string(),
                serde_json::Value::Object(m) => {
                    if let Some(d) = m.get("data") {
                        match d {
                            serde_json::Value::String(s) => return s.clone(),
                            serde_json::Value::Number(n) => return n.to_string(),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
    String::new()
}

#[cfg(all(unix, not(target_os = "macos")))]
async fn fetch_new(_app: &AppHandle, _muted: &[String]) -> Result<Vec<NotificationItem>, String> {
    // dunst: dunstctl history; mako: makoctl list
    let mut raw = None;
    if let Ok(out) = crate::system::run_out("dunstctl", &["history"]) {
        raw = Some(out);
    } else if let Ok(out) = crate::system::run_out("makoctl", &["list"]) {
        raw = Some(out);
    }
    let Some(out) = raw else {
        return Err("нет поддерживаемого демона уведомлений (установите dunst или mako)".into());
    };
    let v: serde_json::Value = serde_json::from_str(&out).map_err(|e| format!("json: {e}"))?;
    let mut items = Vec::new();
    fn walk(v: &serde_json::Value, items: &mut Vec<NotificationItem>) {
        match v {
            serde_json::Value::Array(arr) => {
                for e in arr {
                    walk(e, items);
                }
            }
            serde_json::Value::Object(o) => {
                if o.contains_key("id") && (o.contains_key("summary") || o.contains_key("body") || o.contains_key("appname") || o.contains_key("app-name")) {
                    items.push(NotificationItem {
                        id: json_val(o, &["id"]),
                        app: {
                            let a = json_val(o, &["appname", "app-name", "app_name"]);
                            if a.is_empty() { "System".into() } else { a }
                        },
                        title: json_val(o, &["summary", "summary.data"]),
                        body: json_val(o, &["body"]),
                        ts: json_val(o, &["timestamp", "time", "ts"])
                            .parse()
                            .unwrap_or(0),
                    });
                }
                for (_, sub) in o {
                    walk(sub, items);
                }
            }
            _ => {}
        }
    }
    walk(&v, &mut items);
    Ok(items)
}

#[cfg(target_os = "macos")]
async fn fetch_new(_app: &AppHandle, _muted: &[String]) -> Result<Vec<NotificationItem>, String> {
    Err("macOS не предоставляет публичный API чтения уведомлений других приложений (см. README, раздел Ограничения)".into())
}

pub fn dismiss(app: &AppHandle, id: &str) {
    let ns = app.state::<NotificationsState>();
    ns.dismissed.lock().unwrap().insert(id.to_string());
    ns.items.lock().unwrap().retain(|i| i.id != id);
    #[cfg(target_os = "windows")]
    if let Ok(num) = id.parse::<u32>() {
        if let Ok(listener) = windows::UI::Notifications::Management::UserNotificationListener::Current() {
            let _ = listener.RemoveNotification(num);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if crate::system::run_out("makoctl", &["dismiss", "-n", id]).is_err() {
            let _ = crate::system::run_out("dunstctl", &["close", id]);
        }
    }
    emit(app);
}

pub fn clear_all(app: &AppHandle) {
    let ns = app.state::<NotificationsState>();
    #[cfg(target_os = "windows")]
    {
        // Реально удаляем тосты из Центра уведомлений Windows.
        let ids: Vec<String> = ns.items.lock().unwrap().iter().map(|i| i.id.clone()).collect();
        for id in ids {
            if let Ok(num) = id.parse::<u32>() {
                if let Ok(listener) = windows::UI::Notifications::Management::UserNotificationListener::Current() {
                    let _ = listener.RemoveNotification(num);
                }
            }
            ns.dismissed.lock().unwrap().insert(id);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let items = ns.items.lock().unwrap();
        let mut dismissed = ns.dismissed.lock().unwrap();
        for i in items.iter() {
            dismissed.insert(i.id.clone());
        }
    }
    ns.items.lock().unwrap().clear();
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = crate::system::run_out("dunstctl", &["close-all"]);
        let _ = crate::system::run_out("makoctl", &["dismiss", "-a"]);
    }
    emit(app);
}

pub fn toggle_dnd(app: &AppHandle) -> Result<bool, String> {
    let ns = app.state::<NotificationsState>();
    let mut dnd = ns.dnd.lock().unwrap();
    *dnd = !*dnd;
    // При включении сразу убираем накопленные уведомления (см. set_dnd).
    if *dnd {
        #[cfg(target_os = "windows")]
        {
            let ids: Vec<String> = ns.items.lock().unwrap().iter().map(|i| i.id.clone()).collect();
            for id in ids {
                if let Ok(num) = id.parse::<u32>() {
                    if let Ok(listener) = windows::UI::Notifications::Management::UserNotificationListener::Current() {
                        let _ = listener.RemoveNotification(num);
                    }
                }
            }
        }
        ns.items.lock().unwrap().clear();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if *dnd { "true" } else { "false" };
        let _ = crate::system::run_out("dunstctl", &["set-paused", target]);
    }
    let v = *dnd;
    drop(dnd);
    emit(app);
    Ok(v)
}

pub fn set_dnd(app: &AppHandle, on: bool) {
    let ns = app.state::<NotificationsState>();
    {
        let mut dnd = ns.dnd.lock().unwrap();
        *dnd = on;
        // При включении сразу убираем уже накопленные уведомления.
        if on {
            #[cfg(target_os = "windows")]
            {
                let ids: Vec<String> = ns.items.lock().unwrap().iter().map(|i| i.id.clone()).collect();
                for id in ids {
                    if let Ok(num) = id.parse::<u32>() {
                        if let Ok(listener) = windows::UI::Notifications::Management::UserNotificationListener::Current() {
                            let _ = listener.RemoveNotification(num);
                        }
                    }
                }
            }
            ns.items.lock().unwrap().clear();
        }
    }
    emit(app);
}
