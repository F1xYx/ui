//! Системная интеграция: медиа (SMTC/MPRIS), громкость, яркость (DDC/CI + WMI),
//! ночной свет (гамма), батарея, CPU/RAM, радио (Wi-Fi/Bluetooth/хот-спот/
//! авиарежим) и действия плиток. Всё — через официальные API ОС.

use base64::Engine;
use serde::Serialize;
use std::process::Command;
use std::sync::Mutex;

#[derive(Serialize, Clone, Default, Debug)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Идентификатор сессии (AUMID / MPRIS-dest / имя приложения).
    pub id: String,
    /// Человеческое имя плеера («Spotify», «Google Chrome», …).
    pub app: String,
    /// Перемешивание включено у этой сессии.
    pub shuffle: bool,
    /// Повтор: "off" | "track" | "all".
    pub repeat: String,
    /// Момент последнего обновления позиции (unix, сек) — для плавной прокрутки.
    pub last_updated: f64,
}

#[derive(Serialize, Clone, Default, Debug)]
pub struct MediaSessionInfo {
    pub id: String,
    pub app: String,
    pub playing: bool,
}

#[derive(Serialize, Clone, Default, Debug)]
pub struct Stats {
    pub cpu: f64,
    pub ram_used: u64,
    pub ram_total: u64,
    pub battery: Option<f64>,
    pub charging: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct VolumeState {
    pub volume: f64,
    pub muted: bool,
}

/// Состояние ночного света: применённая гамма по устройствам.
pub struct NightState {
    pub on: bool,
    pub ramps: Vec<(String, [u16; 768])>,
}

impl Default for NightState {
    fn default() -> Self {
        Self {
            on: false,
            ramps: Vec::new(),
        }
    }
}

pub struct SystemState {
    pub np: Mutex<Option<NowPlaying>>,
    pub sessions: Mutex<Vec<MediaSessionInfo>>,
    /// Сессия, выбранная пользователем в переключателе плееров.
    pub selected: Mutex<Option<String>>,
    pub stats: Mutex<Stats>,
    pub sys: Mutex<sysinfo::System>,
    pub night: Mutex<NightState>,
    /// Состояние Wi-Fi/BT до включения авиарежима (для восстановления).
    pub airplane_prev: Mutex<Option<(bool, bool)>>,
}

impl SystemState {
    pub fn new() -> Self {
        Self {
            np: Mutex::new(None),
            sessions: Mutex::new(Vec::new()),
            selected: Mutex::new(None),
            stats: Mutex::new(Stats::default()),
            sys: Mutex::new(sysinfo::System::new()),
            night: Mutex::new(NightState::default()),
            airplane_prev: Mutex::new(None),
        }
    }
}

pub(crate) fn run_out(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("{program} завершился с ошибкой")
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(target_os = "macos")]
fn osascript(script: &str) -> Result<String, String> {
    run_out("osascript", &["-e", script])
}

// ---------------------------------------------------------------------------
// Теперь играющий трек (медиа-сессии)
// ---------------------------------------------------------------------------

/// Текущий трек. Windows: SMTC; Linux: MPRIS; macOS: AppleScript (Music/Spotify).
/// `selected` — идентификатор сессии, выбранный пользователем.
pub async fn now_playing(prefer: &[String], want_cover: bool, selected: Option<&str>) -> Option<NowPlaying> {
    #[cfg(target_os = "windows")]
    {
        np_windows(prefer, want_cover, selected).await
    }
    #[cfg(target_os = "linux")]
    {
        np_linux(prefer, want_cover, selected).await
    }
    #[cfg(target_os = "macos")]
    {
        np_mac(prefer, want_cover, selected)
    }
}

/// Список активных сессий плееров (для переключателя в карточке медиа).
pub async fn media_sessions() -> Vec<MediaSessionInfo> {
    #[cfg(target_os = "windows")]
    {
        sessions_windows().await
    }
    #[cfg(target_os = "linux")]
    {
        sessions_linux().await
    }
    #[cfg(target_os = "macos")]
    {
        Vec::new()
    }
}

fn empty_np_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(target_os = "macos")]
fn np_mac(prefer: &[String], _cover: bool, _selected: Option<&str>) -> Option<NowPlaying> {
    let app = if prefer.iter().any(|p| p.to_lowercase().contains("spotify")) {
        "Spotify"
    } else {
        "Music"
    };
    let script = format!(
        "tell application \"{app}\"\n\
         set st to player state as text\n\
         if st is \"stopped\" then return \"none\"\n\
         set t to current track\n\
         return st & \"|\" & (name of t) & \"|\" & (artist of t) & \"|\" & (album of t) & \"|\" & ((player position as integer) as text) & \"|\" & ((duration of t as integer) as text)\n\
         end tell"
    );
    let out = osascript(&script).ok()?;
    if out.trim() == "none" {
        return None;
    }
    let p: Vec<&str> = out.split('|').collect();
    if p.len() < 6 {
        return None;
    }
    Some(NowPlaying {
        playing: p[0].trim() == "playing",
        title: p[1].trim().to_string(),
        artist: p[2].trim().to_string(),
        album: p[3].trim().to_string(),
        position: p[4].trim().parse().unwrap_or(0.0),
        duration: p[5].trim().parse().unwrap_or(0.0),
        source: app.to_string(),
        id: app.to_string(),
        app: app.to_string(),
        shuffle: false,
        repeat: "off".into(),
        last_updated: empty_np_now(),
        cover: None,
    })
}

#[cfg(target_os = "linux")]
async fn np_linux(prefer: &[String], want_cover: bool, selected: Option<&str>) -> Option<NowPlaying> {
    use zbus::zvariant::Value;
    let conn = zbus::Connection::session().await.ok()?;
    let dbus = zbus::fdo::DBusProxy::new(&conn).await.ok()?;
    let names = dbus.list_names().await.ok()?;
    let mut players: Vec<String> = names
        .iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .map(|s| s.to_string())
        .collect();
    if let Some(sel) = selected {
        players.sort_by_key(|p| {
            if p == sel {
                0
            } else {
                1
            }
        });
    } else {
        players.sort_by_key(|p| {
            let lower = p.to_lowercase();
            prefer
                .iter()
                .position(|pf| lower.contains(&pf.to_lowercase()))
                .unwrap_or(usize::MAX)
        });
    }
    for dest in players {
        let Ok(proxy) = zbus::Proxy::new(
            &conn,
            dest.as_str(),
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
        )
        .await
        else {
            continue;
        };
        let Ok(status) = proxy.get_property::<String>("PlaybackStatus").await else {
            continue;
        };
        let Ok(meta) = proxy
            .get_property::<std::collections::HashMap<String, Value>>("Metadata")
            .await
        else {
            continue;
        };
        let s_field = |k: &str| -> String {
            match meta.get(k) {
                Some(Value::Str(s)) => s.to_string(),
                _ => String::new(),
            }
        };
        let artist = match meta.get("xesam:artist") {
            Some(Value::Str(s)) => s.to_string(),
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|v| v.str().map(String::from))
                .next()
                .unwrap_or_default(),
            _ => String::new(),
        };
        let duration = match meta.get("mpris:length") {
            Some(Value::I64(n)) => (*n as f64) / 1e6,
            Some(Value::U64(n)) => (*n as f64) / 1e6,
            _ => 0.0,
        };
        let position = proxy.get_property::<u64>("Position").await.unwrap_or(0) as f64 / 1e6;
        let mut cover = None;
        if want_cover {
            if let Some(url) = match meta.get("mpris:artUrl") {
                Some(Value::Str(s)) => Some(s.to_string()),
                _ => None,
            } {
                if let Some(path) = url.strip_prefix("file://") {
                    if let Ok(bytes) = std::fs::read(path) {
                        let mime = if path.ends_with(".png") {
                            "image/png"
                        } else {
                            "image/jpeg"
                        };
                        cover = Some(format!(
                            "data:{mime};base64,{}",
                            base64::engine::general_purpose::STANDARD.encode(bytes)
                        ));
                    }
                }
            }
        }
        let app = dest.trim_start_matches("org.mpris.MediaPlayer2.").to_string();
        return Some(NowPlaying {
            title: s_field("xesam:title"),
            artist,
            album: s_field("xesam:album"),
            playing: status == "Playing",
            position,
            duration,
            source: app.clone(),
            id: dest.clone(),
            app,
            shuffle: false,
            repeat: "off".into(),
            last_updated: empty_np_now(),
            cover,
        });
    }
    None
}

// --- Windows: SMTC ---------------------------------------------------------

#[cfg(target_os = "windows")]
fn smtc_sessions(
    manager: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager,
) -> Vec<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    let Ok(sessions) = manager.GetSessions() else {
        return Vec::new();
    };
    let count = sessions.Size().unwrap_or(0);
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        if let Ok(s) = sessions.GetAt(i) {
            out.push(s);
        }
    }
    out
}

/// Приоритет выбора сессии: выбранная пользователем -> из списка prefer ->
/// играющая -> первая.
#[cfg(target_os = "windows")]
fn pick_session<'a>(
    sessions: &'a [windows::Media::Control::GlobalSystemMediaTransportControlsSession],
    selected: Option<&str>,
    prefer: &[String],
) -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    let aumid = |s: &windows::Media::Control::GlobalSystemMediaTransportControlsSession| {
        s.SourceAppUserModelId()
            .map(|v| v.to_string_lossy().to_string())
            .unwrap_or_default()
    };
    if let Some(sel) = selected {
        if let Some(s) = sessions.iter().find(|s| aumid(s) == sel) {
            return Some(s.clone());
        }
    }
    for p in prefer {
        let p = p.to_lowercase();
        if p.is_empty() {
            continue;
        }
        if let Some(s) = sessions.iter().find(|s| aumid(s).to_lowercase().contains(&p)) {
            return Some(s.clone());
        }
    }
    if let Some(s) = sessions.iter().find(|s| is_playing(s)) {
        return Some(s.clone());
    }
    sessions.first().cloned()
}

#[cfg(target_os = "windows")]
fn is_playing(
    s: &windows::Media::Control::GlobalSystemMediaTransportControlsSession,
) -> bool {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus;
    s.GetPlaybackInfo()
        .ok()
        .and_then(|pi| pi.PlaybackStatus().ok())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false)
}

/// Красивое имя плеера по AUMID: реестр (DisplayName) -> очистка строки.
#[cfg(target_os = "windows")]
pub fn friendly_name(aumid: &str) -> String {
    use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};

    let key = aumid.split('!').next().unwrap_or(aumid).trim();
    if key.is_empty() {
        return "Медиа".into();
    }
    if let Some(n) = registry_display_name(HKEY_CURRENT_USER, key) {
        return n;
    }
    if let Some(n) = registry_display_name(HKEY_CLASSES_ROOT, key) {
        return n;
    }
    // Аварийный путь: убрать .exe, точку и добавить пробелы в CamelCase.
    let mut s = key.to_string();
    if s.to_lowercase().ends_with(".exe") {
        s.truncate(s.len() - 4);
    }
    if let Some(pos) = s.rfind('.') {
        if s[..pos].chars().all(|c| c.is_ascii_alphanumeric()) || !s.contains(' ') {
            s = s[pos + 1..].to_string();
        }
    }
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && c.is_uppercase() && out.chars().last().map_or(false, |p| p.is_lowercase()) {
            out.push(' ');
        }
        out.push(c);
    }
    if out.is_empty() {
        "Медиа".into()
    } else {
        out
    }
}

/// DisplayName из реестра: <root>\AppUserModelId\<aumid>.
#[cfg(target_os = "windows")]
fn registry_display_name(
    root: windows::Win32::System::Registry::HKEY,
    aumid: &str,
) -> Option<String> {
    use windows::core::{PCWSTR, HSTRING};
    use windows::Win32::Foundation::WIN32_ERROR;
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};

    let sub = HSTRING::from(format!("AppUserModelId\\{aumid}"));
    let val = HSTRING::from("DisplayName");
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    let err: WIN32_ERROR = unsafe {
        RegGetValueW(
            root,
            PCWSTR::from_raw(sub.as_ptr()),
            PCWSTR::from_raw(val.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if err.is_ok() {
        let len = (size as usize / 2).min(512);
        let text = String::from_utf16_lossy(&buf[..len]);
        let text = text.trim_end_matches('\0').trim().to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

#[cfg(target_os = "windows")]
async fn np_windows(
    prefer: &[String],
    want_cover: bool,
    selected: Option<&str>,
) -> Option<NowPlaying> {
    use windows::core::Interface;
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    use windows::Media::MediaPlaybackAutoRepeatMode;

    // IAsyncOperation в windows 0.58 не реализует Future — ждём блокирующе через .get().
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    let sessions = smtc_sessions(&manager);
    if sessions.is_empty() {
        return None;
    }
    let session = pick_session(&sessions, selected, prefer)?;

    let source = session
        .SourceAppUserModelId()
        .map(|v| v.to_string_lossy().to_string())
        .unwrap_or_default();
    let app = if source.is_empty() {
        "Медиа".to_string()
    } else {
        friendly_name(&source)
    };

    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props
        .Title()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
    let album = props
        .AlbumTitle()
        .map(|s| s.to_string())
        .unwrap_or_default();

    // GetTimelineProperties — синхронный снимок в windows-rs 0.58.
    let (mut position, mut duration) = (0.0, 0.0);
    let mut last_updated = empty_np_now();
    if let Ok(tl) = session.GetTimelineProperties() {
        if let Ok(p) = tl.Position() {
            position = p.Duration as f64 / 1e7;
        }
        if let Ok(e) = tl.EndTime() {
            duration = e.Duration as f64 / 1e7;
        }
        if let Ok(t) = tl.LastUpdatedTime() {
            // FILETIME (100 нс с 1601 г.) -> unix-секунды.
            last_updated = (t.UniversalTime as f64 / 1e7) - 11_644_473_600.0;
        }
    }

    let playing = is_playing(&session);

    // IsShuffleActive/AutoRepeatMode возвращают IReference<T> — извлекаем через .Value().
    let (shuffle, repeat) = match session.GetPlaybackInfo() {
        Ok(pi) => (
            pi.IsShuffleActive()
                .ok()
                .and_then(|v| v.Value().ok())
                .unwrap_or(false),
            pi.AutoRepeatMode()
                .ok()
                .and_then(|v| v.Value().ok())
                .map(|m| {
                    if m == MediaPlaybackAutoRepeatMode::Track {
                        "track".to_string()
                    } else if m == MediaPlaybackAutoRepeatMode::List {
                        "all".to_string()
                    } else {
                        "off".to_string()
                    }
                })
                .unwrap_or_else(|| "off".to_string()),
        ),
        Err(_) => (false, "off".to_string()),
    };

    let mut cover = None;
    if want_cover {
        // Thumbnail() возвращает Result<IRandomAccessStreamReference> (не Option).
        if let Ok(art) = props.Thumbnail() {
            // OpenReadAsync() -> Result<IAsyncOperation<...>>: сначала снимаем внешний
            // Result, затем блокирующе ждём операцию через .get().
            let opened = art.OpenReadAsync().ok().and_then(|op| op.get().ok());
            if let Some(stream) = opened {
                // Size() в windows-rs 0.58 — Result<u64>.
                let size = stream.Size().unwrap_or(0);
                if size > 0 && size < 20_000_000 {
                    // CreateDataReader принимает IInputStream; получаем его через
                    // QueryInterface (неявного приведения иерархий интерфейсов нет).
                    if let Ok(input) = stream.cast::<windows::Storage::Streams::IInputStream>() {
                        if let Ok(reader) =
                            windows::Storage::Streams::DataReader::CreateDataReader(&input)
                        {
                            // LoadAsync() -> Result<DataReaderLoadOperation>; .get() ждёт загрузки.
                            let loaded = reader
                                .LoadAsync(size as u32)
                                .ok()
                                .and_then(|op| op.get().ok());
                            if loaded.is_some() {
                                // ReadBytes принимает срез &mut [u8] нужной длины.
                                let mut bytes = vec![0u8; size as usize];
                                if reader.ReadBytes(&mut bytes).is_ok() {
                                    let mime = stream
                                        .ContentType()
                                        .map(|c| c.to_string())
                                        .unwrap_or_else(|_| "image/jpeg".into());
                                    cover = Some(format!(
                                        "data:{mime};base64,{}",
                                        base64::engine::general_purpose::STANDARD.encode(bytes)
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Some(NowPlaying {
        title,
        artist,
        album,
        playing,
        position,
        duration,
        // id клонируем ДО перемещения source в поле структуры.
        id: source.clone(),
        source,
        app,
        shuffle,
        repeat,
        last_updated,
        cover,
    })
}

#[cfg(target_os = "windows")]
async fn sessions_windows() -> Vec<MediaSessionInfo> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    let Some(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok() else {
        return Vec::new();
    };
    let Ok(manager) = op.get() else {
        return Vec::new();
    };
    smtc_sessions(&manager)
        .iter()
        .map(|s| {
            let aumid = s
                .SourceAppUserModelId()
                .map(|v| v.to_string_lossy().to_string())
                .unwrap_or_default();
            MediaSessionInfo {
                app: if aumid.is_empty() {
                    "Медиа".into()
                } else {
                    friendly_name(&aumid)
                },
                id: aumid.clone(),
                playing: is_playing(s),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Управление медиа
// ---------------------------------------------------------------------------

pub async fn media_action(action: &str, selected: Option<String>) {
    if action.starts_with("seek:") {
        let secs: f64 = action
            .trim_start_matches("seek:")
            .parse()
            .unwrap_or(-1.0);
        if secs >= 0.0 {
            let _ = do_seek(secs, selected).await;
        }
        return;
    }
    let _ = do_media_action(action, selected).await;
}

/// Выбор сессии на Windows с учётом пользовательского выбора.
#[cfg(target_os = "windows")]
async fn target_session(
    selected: Option<&str>,
) -> Result<
    windows::Media::Control::GlobalSystemMediaTransportControlsSession,
    String,
> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let sessions = smtc_sessions(&manager);
    if sessions.is_empty() {
        return Err("нет активных медиа-сессий".into());
    }
    if let Some(sel) = selected {
        let aumid = |s: &windows::Media::Control::GlobalSystemMediaTransportControlsSession| {
            s.SourceAppUserModelId()
                .map(|v| v.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        if let Some(s) = sessions.iter().find(|s| aumid(s) == sel) {
            return Ok(s.clone());
        }
    }
    if let Ok(cur) = manager.GetCurrentSession() {
        return Ok(cur);
    }
    sessions
        .first()
        .cloned()
        .ok_or_else(|| "нет активных медиа-сессий".into())
}

#[cfg(target_os = "windows")]
async fn do_media_action(action: &str, selected: Option<String>) -> Result<(), String> {
    use windows::Media::MediaPlaybackAutoRepeatMode;
    let session = target_session(selected.as_deref()).await?;
    let op = match action {
        "play_pause" => session.TryTogglePlayPauseAsync(),
        "next" => session.TrySkipNextAsync(),
        "prev" => session.TrySkipPreviousAsync(),
        "shuffle" => {
            let cur = session
                .GetPlaybackInfo()
                .ok()
                .and_then(|pi| pi.IsShuffleActive().ok())
                .and_then(|v| v.Value().ok())
                .unwrap_or(false);
            session.TryChangeShuffleActiveAsync(!cur)
        }
        "repeat" => {
            let cur = session
                .GetPlaybackInfo()
                .ok()
                .and_then(|pi| pi.AutoRepeatMode().ok())
                .and_then(|v| v.Value().ok())
                .unwrap_or(MediaPlaybackAutoRepeatMode::None);
            let next = if cur == MediaPlaybackAutoRepeatMode::None {
                MediaPlaybackAutoRepeatMode::Track
            } else if cur == MediaPlaybackAutoRepeatMode::Track {
                MediaPlaybackAutoRepeatMode::List
            } else {
                MediaPlaybackAutoRepeatMode::None
            };
            session.TryChangeAutoRepeatModeAsync(next)
        }
        _ => return Ok(()),
    };
    match op {
        Ok(o) => {
            let _ = o.get();
            Ok(())
        }
        Err(_) => win_media_keys(action),
    }
}

#[cfg(target_os = "windows")]
async fn do_seek(secs: f64, selected: Option<String>) -> Result<(), String> {
    let session = target_session(selected.as_deref()).await?;
    let ticks = (secs * 1e7) as i64;
    let op = session
        .TryChangePlaybackPositionAsync(ticks)
        .map_err(|_| "перемотка недоступна для этого плеера".to_string())?;
    let _ = op.get();
    Ok(())
}

#[cfg(target_os = "windows")]
fn win_media_keys(action: &str) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_MEDIA_NEXT_TRACK,
        VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    };
    let tap = |vk: VIRTUAL_KEY| {
        unsafe {
            // keybd_event в windows 0.58 принимает bvk: u8, а не VIRTUAL_KEY.
            keybd_event(vk.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(vk.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
    };
    match action {
        "play_pause" => tap(VK_MEDIA_PLAY_PAUSE),
        "next" => tap(VK_MEDIA_NEXT_TRACK),
        "prev" => tap(VK_MEDIA_PREV_TRACK),
        _ => {}
    }
    Ok(())
}

#[cfg(target_os = "linux")]
async fn do_media_action(action: &str, _selected: Option<String>) -> Result<(), String> {
    let conn = zbus::Connection::session().await.map_err(|e| e.to_string())?;
    let dbus = zbus::fdo::DBusProxy::new(&conn).await.map_err(|e| e.to_string())?;
    let names = dbus.list_names().await.map_err(|e| e.to_string())?;
    let dest = names
        .iter()
        .find(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .ok_or("нет активного медиа-плеера (MPRIS)")?;
    let proxy = zbus::Proxy::new(
        &conn,
        dest.as_str(),
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )
    .await
    .map_err(|e| e.to_string())?;
    match action {
        "play_pause" => proxy.call("PlayPause", &()).await,
        "next" => proxy.call("Next", &()).await,
        "prev" => proxy.call("Previous", &()).await,
        _ => Ok(()),
    }
    .map_err(|e| e.to_string())
}

#[cfg(target_os = "linux")]
async fn do_seek(_secs: f64, _selected: Option<String>) -> Result<(), String> {
    Err("перемотка недоступна на этой платформе для выбранного плеера".into())
}

#[cfg(target_os = "macos")]
async fn do_media_action(action: &str, _selected: Option<String>) -> Result<(), String> {
    let cmd = match action {
        "play_pause" => "playpause",
        "next" => "next track",
        "prev" => "previous track",
        _ => return Ok(()),
    };
    let app = if osascript("tell application \"System Events\" to (name of processes) contains \"Spotify\"")
        .map(|s| s.trim() == "true")
        .unwrap_or(false)
    {
        "Spotify"
    } else {
        "Music"
    };
    osascript(&format!("tell application \"{app}\" to {cmd}")).map(|_| ())
}

#[cfg(target_os = "macos")]
async fn do_seek(secs: f64, _selected: Option<String>) -> Result<(), String> {
    let app = if osascript("tell application \"System Events\" to (name of processes) contains \"Spotify\"")
        .map(|s| s.trim() == "true")
        .unwrap_or(false)
    {
        "Spotify"
    } else {
        "Music"
    };
    osascript(&format!(
        "tell application \"{app}\" to set player position to {secs:.1}"
    ))
    .map(|_| ())
}

// ---------------------------------------------------------------------------
// Громкость
// ---------------------------------------------------------------------------

pub fn volume_get() -> Result<VolumeState, String> {
    #[cfg(target_os = "windows")]
    {
        // eRender/eConsole в 0.58 — константы уровня модуля (не ассоциированные).
        use windows::Win32::Media::Audio::{eConsole, eRender, MMDeviceEnumerator};
        // IAudioEndpointVolume в 0.58 находится в модуле Endpoints.
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: windows::Win32::Media::Audio::IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            // Activate в 0.58: (CLSCTX, Option<*const PROPVARIANT>).
            let vol: IAudioEndpointVolume = device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let level = vol.GetMasterVolumeLevelScalar().map_err(|e| e.to_string())?;
            let muted = vol
                .GetMute()
                .map(|m| m.as_bool())
                .unwrap_or(false);
            Ok(VolumeState {
                volume: level as f64,
                muted,
            })
        }
    }
    #[cfg(target_os = "macos")]
    {
        let v = osascript("output volume of (get volume settings)")?
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0);
        let muted = osascript("output muted of (get volume settings)")?
            .trim()
            == "true";
        Ok(VolumeState {
            volume: v / 100.0,
            muted,
        })
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let out = run_out("pactl", &["get-sink-volume", "@DEFAULT_SINK@"])?;
        let volume = out
            .split('%')
            .next()
            .and_then(|part| {
                part.split_whitespace()
                    .last()
                    .and_then(|n| n.trim().parse::<f64>().ok())
            })
            .unwrap_or(0.0)
            / 100.0;
        let muted = run_out("pactl", &["get-sink-mute", "@DEFAULT_SINK@"])?
            .to_lowercase()
            .contains("yes");
        Ok(VolumeState { volume, muted })
    }
}

pub fn volume_set(v: f64) -> Result<(), String> {
    let v = v.clamp(0.0, 1.0);
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Media::Audio::{eConsole, eRender, MMDeviceEnumerator};
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: windows::Win32::Media::Audio::IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let vol: IAudioEndpointVolume = device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            // pguideventcontext: *const GUID (не Option) — передаём null.
            vol.SetMasterVolumeLevelScalar(v as f32, std::ptr::null())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        osascript(&format!(
            "set volume output volume {}",
            (v * 100.0).round() as i64
        ))
        .map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        run_out(
            "pactl",
            &[
                "set-sink-volume",
                "@DEFAULT_SINK@",
                &format!("{}%", (v * 100.0).round() as i64),
            ],
        )
        .map(|_| ())
    }
}

pub fn volume_toggle_mute() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Media::Audio::{eConsole, eRender, MMDeviceEnumerator};
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: windows::Win32::Media::Audio::IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let vol: IAudioEndpointVolume = device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let muted = vol.GetMute().map(|m| m.as_bool()).unwrap_or(false);
            // bmute: bool напрямую реализует Param<BOOL>, pguideventcontext: *const GUID.
            vol.SetMute(!muted, std::ptr::null())
                .map_err(|e| e.to_string())?;
            Ok(!muted)
        }
    }
    #[cfg(target_os = "macos")]
    {
        let muted = osascript("output muted of (get volume settings)")?.trim() == "true";
        osascript(&format!("set volume output muted {}", !muted)).map(|_| !muted)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        run_out("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"])?;
        let muted = run_out("pactl", &["get-sink-mute", "@DEFAULT_SINK@"])?
            .to_lowercase()
            .contains("yes");
        Ok(muted)
    }
}

// ---------------------------------------------------------------------------
// Яркость: DDC/CI (внешние мониторы) + WMI (встроенные дисплеи ноутбуков)
// ---------------------------------------------------------------------------

/// Сбор HMONITOR в потоковое хранилище для EnumDisplayMonitors.
#[cfg(target_os = "windows")]
mod monitor_enum {
    use std::cell::RefCell;
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{HDC, HMONITOR};

    thread_local! {
        pub static MONS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    }

    pub unsafe extern "system" fn mon_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        _lp: LPARAM,
    ) -> BOOL {
        MONS.with(|m| m.borrow_mut().push(hmon.0 as isize));
        BOOL(1)
    }
}

/// Физические мониторы с поддержкой DDC/CI.
#[cfg(target_os = "windows")]
fn ddc_monitors() -> Vec<windows::Win32::Devices::Display::PHYSICAL_MONITOR> {
    use windows::Win32::Devices::Display::{
        GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
        PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

    use monitor_enum::{mon_cb, MONS};

    MONS.with(|m| m.borrow_mut().clear());
    unsafe {
        // lpfnenum: MONITORENUMPROC = Option<fn> — передаём Some(mon_cb) без каста.
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(mon_cb), LPARAM(0));
    }
    let mut raw: Vec<isize> = Vec::new();
    MONS.with(|m| raw = m.borrow().clone());

    let mut out = Vec::new();
    for hm in raw {
        let hmon = HMONITOR(hm as *mut std::ffi::c_void);
        let mut count: u32 = 0;
        unsafe {
            // В 0.58 GetNumberOfPhysicalMonitorsFromHMONITOR возвращает Result<()>.
            if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_ok() && count > 0 {
                let mut arr: Vec<PHYSICAL_MONITOR> = (0..count)
                    .map(|_| PHYSICAL_MONITOR {
                        hPhysicalMonitor: windows::Win32::Foundation::HANDLE::default(),
                        szPhysicalMonitorDescription: [0; 128],
                    })
                    .collect();
                // GetPhysicalMonitorsFromHMONITOR принимает срез &mut [PHYSICAL_MONITOR].
                if GetPhysicalMonitorsFromHMONITOR(hmon, &mut arr).is_ok() {
                    out.extend(arr);
                }
            }
        }
    }
    out
}

/// Уровни яркости (0..1) по DDC/CI. None — DDC недоступен.
#[cfg(target_os = "windows")]
fn ddc_brightness_get() -> Option<f64> {
    use windows::Win32::Devices::Display::{DestroyPhysicalMonitor, GetMonitorBrightness};
    let monitors = ddc_monitors();
    let mut sum = 0.0f64;
    let mut n = 0u32;
    for m in monitors {
        unsafe {
            let (mut mn, mut cur, mut mx): (u32, u32, u32) = (0, 0, 0);
            // GetMonitorBrightness в 0.58 возвращает i32.
            if GetMonitorBrightness(m.hPhysicalMonitor, &mut mn, &mut cur, &mut mx) != 0
                && mx > mn
            {
                sum += (cur - mn) as f64 / (mx - mn) as f64;
                n += 1;
            }
            let _ = DestroyPhysicalMonitor(m.hPhysicalMonitor);
        }
    }
    if n > 0 {
        Some((sum / n as f64).clamp(0.0, 1.0))
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn ddc_brightness_set(v: f64) -> bool {
    use windows::Win32::Devices::Display::{DestroyPhysicalMonitor, GetMonitorBrightness, SetMonitorBrightness};
    let monitors = ddc_monitors();
    let mut applied = false;
    for m in monitors {
        unsafe {
            let (mut mn, mut cur, mut mx): (u32, u32, u32) = (0, 0, 0);
            if GetMonitorBrightness(m.hPhysicalMonitor, &mut mn, &mut cur, &mut mx) != 0
                && mx > mn
            {
                let target = mn + ((v * (mx - mn) as f64).round() as u32).clamp(0, mx - mn);
                // SetMonitorBrightness в 0.58 возвращает i32.
                if SetMonitorBrightness(m.hPhysicalMonitor, target) != 0 {
                    applied = true;
                }
            }
            let _ = DestroyPhysicalMonitor(m.hPhysicalMonitor);
        }
    }
    applied
}

pub fn brightness_get() -> Result<f64, String> {
    #[cfg(target_os = "windows")]
    {
        if let Some(v) = ddc_brightness_get() {
            return Ok(v);
        }
        let out = run_out(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness).CurrentBrightness",
            ],
        )?;
        out.trim()
            .parse::<f64>()
            .map(|v| v / 100.0)
            .map_err(|e| format!("яркость: {e}"))
    }
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGMainDisplayID() -> u32;
        }
        #[link(name = "CoreDisplay", kind = "framework")]
        extern "C" {
            fn CoreDisplay_Display_GetUserBrightness(display: u32) -> f64;
        }
        unsafe { Ok(CoreDisplay_Display_GetUserBrightness(CGMainDisplayID())) }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let entries = std::fs::read_dir("/sys/class/backlight")
            .map_err(|_| "нет подсветки /sys/class/backlight".to_string())?;
        for e in entries.flatten() {
            let p = e.path();
            let max = std::fs::read_to_string(p.join("max_brightness"))
                .ok()
                .and_then(|s| s.trim().parse::<f64>().ok())
                .unwrap_or(0.0);
            let cur = std::fs::read_to_string(p.join("brightness"))
                .ok()
                .and_then(|s| s.trim().parse::<f64>().ok())
                .unwrap_or(0.0);
            if max > 0.0 {
                return Ok((cur / max).clamp(0.0, 1.0));
            }
        }
        Err("устройства подсветки не найдены".into())
    }
}

pub fn brightness_set(v: f64) -> Result<(), String> {
    let v = v.clamp(0.0, 1.0);
    #[cfg(target_os = "windows")]
    {
        if ddc_brightness_set(v) {
            return Ok(());
        }
        let pct = (v * 100.0).round() as i64;
        run_out(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                &format!(
                    "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods).WmiSetBrightness(1,{pct})"
                ),
            ],
        )
        .map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGMainDisplayID() -> u32;
        }
        #[link(name = "CoreDisplay", kind = "framework")]
        extern "C" {
            fn CoreDisplay_Display_SetUserBrightness(display: u32, b: f64);
        }
        unsafe {
            CoreDisplay_Display_SetUserBrightness(CGMainDisplayID(), v);
        }
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let entries = std::fs::read_dir("/sys/class/backlight")
            .map_err(|_| "нет подсветки /sys/class/backlight".to_string())?;
        for e in entries.flatten() {
            let p = e.path();
            let max = std::fs::read_to_string(p.join("max_brightness"))
                .ok()
                .and_then(|s| s.trim().parse::<i64>().ok())
                .unwrap_or(0);
            if max > 0 {
                std::fs::write(p.join("brightness"), format!("{}", (v * max as f64).round() as i64))
                    .map_err(|e| format!("нет прав на запись яркости (нужны права/udev): {e}"))?;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Ночной свет: гамма-кривые на все дисплеи (SetDeviceGammaRamp).
// Честная альтернатива приватному API «Ночного света» Windows.
// ---------------------------------------------------------------------------

/// Тёплая гамма-кривая: подавление синего канала, лёгкое — зелёного.
#[cfg(target_os = "windows")]
fn warm_ramp(strength: f64) -> [u16; 768] {
    let s = strength.clamp(0.0, 1.0);
    let green = 1.0 - 0.22 * s;
    let blue = 1.0 - 0.45 * s;
    let mut ramp = [0u16; 768];
    for i in 0..256usize {
        let base = (i * 257) as f64;
        ramp[i] = base.min(65_535.0) as u16; // red
        ramp[i + 256] = (base * green).min(65_535.0) as u16;
        ramp[i + 512] = (base * blue).min(65_535.0) as u16;
    }
    ramp
}

/// Список активных дисплеев по именам устройств ("\\\\.\\DISPLAY1"...).
#[cfg(target_os = "windows")]
fn display_devices() -> Vec<String> {
    use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
    let mut out = Vec::new();
    let mut num = 0u32;
    loop {
        let mut dd = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            DeviceName: [0; 32],
            DeviceString: [0; 128],
            StateFlags: 0,
            DeviceID: [0; 128],
            DeviceKey: [0; 128],
        };
        let ok = unsafe {
            EnumDisplayDevicesW(
                windows::core::PCWSTR::null(),
                num,
                &mut dd,
                0,
            )
        };
        if ok.as_bool() {
            const ATTACHED: u32 = 1; // DISPLAY_DEVICE_ATTACHED_TO_DESKTOP
            if dd.StateFlags & ATTACHED != 0 {
                let name = String::from_utf16_lossy(&dd.DeviceName);
                let name = name.trim_end_matches('\0').to_string();
                if !name.is_empty() {
                    out.push(name);
                }
            }
            num += 1;
        } else {
            break;
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn apply_gamma(device: &str, ramp: &[u16; 768]) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::BOOL;
    // В windows 0.58 SetDeviceGammaRamp/GetDeviceGammaRamp живут в UI::ColorSystem.
    use windows::Win32::UI::ColorSystem::SetDeviceGammaRamp;
    use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC, DEVMODEW};
    let dev = HSTRING::from(device);
    unsafe {
        // CreateDCW возвращает HDC напрямую (не Result), 4-й аргумент — Option<*const DEVMODEW>.
        let hdc = CreateDCW(
            PCWSTR::null(),
            PCWSTR::from_raw(dev.as_ptr()),
            PCWSTR::null(),
            Some(std::ptr::null::<DEVMODEW>()),
        );
        if hdc.is_invalid() {
            return Err(format!("CreateDC({device}) не создан"));
        }
        // lpramp: *const c_void.
        let ok: BOOL = SetDeviceGammaRamp(hdc, ramp.as_ptr().cast::<std::ffi::c_void>());
        let res = if ok.as_bool() {
            Ok(())
        } else {
            Err(format!("SetDeviceGammaRamp({device}) отклонён драйвером"))
        };
        let _ = DeleteDC(hdc);
        res
    }
}

#[cfg(target_os = "windows")]
fn save_gamma(device: &str) -> Option<[u16; 768]> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::ColorSystem::GetDeviceGammaRamp;
    use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC, DEVMODEW};
    let dev = HSTRING::from(device);
    unsafe {
        let hdc = CreateDCW(
            PCWSTR::null(),
            PCWSTR::from_raw(dev.as_ptr()),
            PCWSTR::null(),
            Some(std::ptr::null::<DEVMODEW>()),
        );
        if hdc.is_invalid() {
            return None;
        }
        let mut ramp = [0u16; 768];
        // lpramp: *mut c_void.
        let ok = GetDeviceGammaRamp(hdc, ramp.as_mut_ptr().cast::<std::ffi::c_void>());
        let _ = DeleteDC(hdc);
        if ok.as_bool() {
            Some(ramp)
        } else {
            None
        }
    }
}

/// Включение/выключение ночного света с сохранением исходных гамм.
pub fn night_set_state(state: &mut std::sync::MutexGuard<'_, NightState>, on: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        let devices = display_devices();
        if devices.is_empty() {
            return Err("дисплеи не найдены".into());
        }
        if on {
            if state.on {
                return Ok(true);
            }
            let mut ramps = Vec::new();
            let warm = warm_ramp(0.8);
            for d in &devices {
                if let Some(orig) = save_gamma(d) {
                    ramps.push((d.clone(), orig));
                }
                apply_gamma(d, &warm)?;
            }
            state.ramps = ramps;
            state.on = true;
            Ok(true)
        } else {
            if !state.on {
                return Ok(false);
            }
            let ramps = std::mem::take(&mut state.ramps);
            let mut last_err = None;
            for (d, orig) in ramps {
                if let Err(e) = apply_gamma(&d, &orig) {
                    last_err = Some(e);
                }
            }
            state.on = false;
            match last_err {
                Some(e) => Err(e),
                None => Ok(false),
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (state, on);
        Err("ночной свет поддерживается только на Windows".into())
    }
}

// ---------------------------------------------------------------------------
// Батарея
// ---------------------------------------------------------------------------

fn battery() -> (Option<f64>, bool) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut st = SYSTEM_POWER_STATUS::default();
        unsafe {
            // GetSystemPowerStatus в 0.58 возвращает Result<()>.
            if GetSystemPowerStatus(&mut st).is_ok() {
                let level = if st.BatteryLifePercent <= 100 {
                    Some(st.BatteryLifePercent as f64 / 100.0)
                } else {
                    None
                };
                return (level, st.ACLineStatus == 1);
            }
        }
        (None, false)
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = run_out("pmset", &["-g", "batt"]) {
            let mut charging = false;
            if out.contains("AC Power") {
                charging = true;
            }
            for part in out.split_whitespace() {
                if part.ends_with('%') {
                    let num: String = part.chars().filter(|c| c.is_ascii_digit()).collect();
                    if let Ok(v) = num.parse::<f64>() {
                        return (Some(v / 100.0), charging);
                    }
                }
            }
        }
        (None, false)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(dir) = std::fs::read_dir("/sys/class/power_supply") {
            for e in dir.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("BAT") {
                    let cap = std::fs::read_to_string(e.path().join("capacity"))
                        .ok()
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .map(|v| v / 100.0);
                    let status = std::fs::read_to_string(e.path().join("status"))
                        .unwrap_or_default();
                    return (cap, status.trim() == "Charging");
                }
            }
        }
        (None, false)
    }
}

/// CPU/RAM + батарея; обновляет кэш и возвращает снимок.
pub fn update_stats(state: &SystemState) -> Stats {
    let mut s = state.sys.lock().unwrap();
    s.refresh_cpu_usage();
    s.refresh_memory();
    let (battery, charging) = battery();
    let st = Stats {
        cpu: s.global_cpu_usage() as f64,
        ram_used: s.used_memory(),
        ram_total: s.total_memory(),
        battery,
        charging,
    };
    drop(s);
    *state.stats.lock().unwrap() = st.clone();
    st
}

// ---------------------------------------------------------------------------
// Радио: Wi-Fi / Bluetooth / хот-спот / авиарежим
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
async fn radio_set(kind: &str, on: bool) -> Result<bool, String> {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    let wanted = match kind {
        "wifi" => RadioKind::WiFi,
        "bluetooth" => RadioKind::Bluetooth,
        _ => return Err("неизвестное радио".into()),
    };
    let radios = Radio::GetRadiosAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let count = radios.Size().map_err(|e| e.to_string())?;
    for i in 0..count {
        let r = radios.GetAt(i).map_err(|e| e.to_string())?;
        if r.Kind().map_err(|e| e.to_string())? == wanted {
            let target = if on { RadioState::On } else { RadioState::Off };
            r.SetStateAsync(target)
                .map_err(|e| e.to_string())?
                .get()
                .map_err(|e| e.to_string())?;
            let state = r.State().map_err(|e| e.to_string())?;
            return Ok(state == RadioState::On);
        }
    }
    Err("радио не найдено на этом устройстве".into())
}

#[cfg(target_os = "windows")]
async fn radio_state(kind: &str) -> Result<bool, String> {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    let wanted = match kind {
        "wifi" => RadioKind::WiFi,
        "bluetooth" => RadioKind::Bluetooth,
        _ => return Err("неизвестное радио".into()),
    };
    let radios = Radio::GetRadiosAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let count = radios.Size().map_err(|e| e.to_string())?;
    for i in 0..count {
        let r = radios.GetAt(i).map_err(|e| e.to_string())?;
        if r.Kind().map_err(|e| e.to_string())? == wanted {
            return Ok(r.State().map_err(|e| e.to_string())? == RadioState::On);
        }
    }
    Err("радио не найдено на этом устройстве".into())
}

/// Имя сети (SSID) активного подключения, "" если нет.
#[cfg(target_os = "windows")]
async fn wifi_network_name() -> String {
    use windows::Networking::Connectivity::NetworkInformation;
    NetworkInformation::GetInternetConnectionProfile()
        .ok()
        .and_then(|p| p.ProfileName().ok().map(|s| s.to_string()))
        .unwrap_or_default()
}

/// Количество подключённых Bluetooth-устройств (AQS-запрос к DeviceInformation).
#[cfg(target_os = "windows")]
async fn bt_connected_count() -> Option<u32> {
    use windows::Devices::Enumeration::DeviceInformation;
    use windows::core::HSTRING;
    const BT_CONNECTED_AQS: &str = concat!(
        "System.Devices.Aep.ProtocolId:\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\"",
        " AND System.Devices.Aep.IsConnected:=System.StructuredQueryType.Boolean#True"
    );
    let sel = HSTRING::from(BT_CONNECTED_AQS);
    let coll = DeviceInformation::FindAllAsyncAqsFilter(&sel)
        .ok()?
        .get()
        .ok()?;
    coll.Size().ok()
}

/// Менеджер модемного хот-спота Windows (NetworkOperatorTetheringManager).
#[cfg(target_os = "windows")]
async fn tethering_manager()
-> Result<windows::Networking::NetworkOperators::NetworkOperatorTetheringManager, String> {
    use windows::Networking::Connectivity::NetworkInformation;
    use windows::Networking::NetworkOperators::NetworkOperatorTetheringManager;
    let profile = NetworkInformation::GetInternetConnectionProfile()
        .map_err(|_| "нет активного подключения".to_string())?;
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&profile)
        .map_err(|e| {
            let msg = e.to_string();
            if msg.to_lowercase().contains("denied") || msg.to_lowercase().contains("доступ") {
                "хот-спот недоступен (нет прав или Wi-Fi выключен)".to_string()
            } else {
                format!("хот-спот: {msg}")
            }
        })
}

#[cfg(target_os = "windows")]
async fn hotspot_state() -> Result<(bool, u32), String> {
    use windows::Networking::NetworkOperators::TetheringOperationalState;
    let m = tethering_manager().await?;
    let st = m
        .TetheringOperationalState()
        .map_err(|e| e.to_string())?;
    let clients = m.ClientCount().unwrap_or(0);
    Ok((st == TetheringOperationalState::On, clients))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn nmcli_state(kind: &str) -> Result<bool, String> {
    let out = run_out("nmcli", &["radio", kind])?;
    Ok(out.trim() == "enabled")
}

pub async fn conn_status() -> Result<std::collections::HashMap<String, String>, String> {
    let mut map = std::collections::HashMap::new();
    #[cfg(target_os = "windows")]
    {
        map.insert(
            "wifi".into(),
            radio_state("wifi").await.map(|v| v.to_string()).unwrap_or_else(|e| format!("err:{e}")),
        );
        map.insert(
            "bluetooth".into(),
            radio_state("bluetooth").await.map(|v| v.to_string()).unwrap_or_else(|e| format!("err:{e}")),
        );
        match hotspot_state().await {
            Ok((on, clients)) => {
                map.insert("hotspot".into(), on.to_string());
                map.insert("hotspot_clients".into(), clients.to_string());
            }
            Err(e) => {
                map.insert("hotspot".into(), format!("err:{e}"));
            }
        }
        let wifi_on = radio_state("wifi").await.unwrap_or(false);
        let bt_on = radio_state("bluetooth").await.unwrap_or(false);
        map.insert("airplane".into(), (!wifi_on && !bt_on).to_string());
        if wifi_on {
            let name = wifi_network_name().await;
            if !name.is_empty() {
                map.insert("wifi_name".into(), name);
            }
        }
        if let Some(n) = bt_connected_count().await {
            map.insert("bt_count".into(), n.to_string());
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        map.insert(
            "wifi".into(),
            nmcli_state("wifi").map(|v| v.to_string()).unwrap_or_else(|e| format!("err:{e}")),
        );
        map.insert(
            "bluetooth".into(),
            nmcli_state("bluetooth").map(|v| v.to_string()).unwrap_or_else(|e| format!("err:{e}")),
        );
        map.insert("hotspot".into(), "err:недоступно на Linux".into());
        map.insert("airplane".into(), "err:недоступно на Linux".into());
    }
    #[cfg(target_os = "macos")]
    {
        let wifi = run_out("networksetup", &["-getairportpower", "en0"])
            .map(|s| s.to_lowercase().contains(": on"))
            .unwrap_or(false);
        map.insert("wifi".into(), wifi.to_string());
        let bt = match run_out("blueutil", &["-p"]) {
            Ok(v) => v.trim() == "1",
            Err(_) => {
                map.insert("bluetooth_hint".into(), "blueutil не установлен".into());
                false
            }
        };
        map.insert("bluetooth".into(), bt.to_string());
        map.insert("hotspot".into(), "err:используйте настройки macOS".into());
        map.insert("airplane".into(), "err:недоступно на macOS".into());
    }
    Ok(map)
}

/// Переключение радио: wifi / bluetooth / hotspot / airplane.
/// Возвращает итоговое состояние ("включено").
pub async fn conn_toggle(kind: &str) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        match kind {
            "wifi" | "bluetooth" => {
                let cur = radio_state(kind).await?;
                radio_set(kind, !cur).await
            }
            "hotspot" => {
                use windows::Networking::NetworkOperators::TetheringOperationalState;
                let m = tethering_manager().await?;
                let st = m.TetheringOperationalState().map_err(|e| e.to_string())?;
                if st == TetheringOperationalState::On {
                    m.StopTetheringAsync().map_err(|e| e.to_string())?.get().map_err(|e| e.to_string())?;
                } else {
                    m.StartTetheringAsync().map_err(|e| e.to_string())?.get().map_err(|e| e.to_string())?;
                }
                let st = m.TetheringOperationalState().map_err(|e| e.to_string())?;
                Ok(st == TetheringOperationalState::On)
            }
            "airplane" => {
                let wifi_on = radio_state("wifi").await.unwrap_or(false);
                let bt_on = radio_state("bluetooth").await.unwrap_or(false);
                if wifi_on || bt_on {
                    // включаем авиарежим: запоминаем и выключаем всё
                    *state_airplane_prev() = Some((wifi_on, bt_on));
                    if wifi_on {
                        let _ = radio_set("wifi", false).await;
                    }
                    if bt_on {
                        let _ = radio_set("bluetooth", false).await;
                    }
                    Ok(true)
                } else {
                    // выключаем: восстанавливаем сохранённое состояние
                    let prev = state_airplane_prev().take().unwrap_or((true, true));
                    if prev.0 {
                        let _ = radio_set("wifi", true).await;
                    }
                    if prev.1 {
                        let _ = radio_set("bluetooth", true).await;
                    }
                    let wifi_on = radio_state("wifi").await.unwrap_or(false);
                    let bt_on = radio_state("bluetooth").await.unwrap_or(false);
                    Ok(!wifi_on && !bt_on)
                }
            }
            _ => Err("неизвестный переключатель".into()),
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        match kind {
            "wifi" | "bluetooth" => {
                let cur = nmcli_state(kind)?;
                let target = if cur { "off" } else { "on" };
                run_out("nmcli", &["radio", kind, target])?;
                nmcli_state(kind)
            }
            _ => Err("неизвестный переключатель".into()),
        }
    }
    #[cfg(target_os = "macos")]
    {
        if kind == "wifi" {
            let cur = run_out("networksetup", &["-getairportpower", "en0"])
                .map(|s| s.to_lowercase().contains(": on"))
                .unwrap_or(false);
            let target = if cur { "off" } else { "on" };
            run_out("networksetup", &["-setairportpower", "en0", target])?;
            Ok(!cur)
        } else {
            Err("на macOS Bluetooth переключается утилитой blueutil (brew install blueutil)".into())
        }
    }
}

// ---------------------------------------------------------------------------
// Действия плиток: скриншот, сон, проецирование, рабочий стол, блокировка,
// калькулятор
// ---------------------------------------------------------------------------

pub fn tile_action(name: &str) -> Result<String, String> {
    match name {
        "shot" => {
            #[cfg(target_os = "windows")]
            {
                Command::new("cmd")
                    .args(["/C", "start", "", "ms-screenclip:"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
                Ok("Область скриншота открыта".into())
            }
            #[cfg(target_os = "macos")]
            {
                run_out("screencapture", &["-i", "-c"])?;
                Ok("Скриншот области скопирован".into())
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                if Command::new("gnome-screenshot").arg("-a").spawn().is_ok() {
                    Ok("Область скриншота открыта".into())
                } else if Command::new("scrot").arg("-s").spawn().is_ok() {
                    Ok("Скриншот области сделан".into())
                } else {
                    Err("Установите gnome-screenshot или scrot".into())
                }
            }
        }
        "sleep" => {
            #[cfg(target_os = "windows")]
            {
                // SetSuspendState в 0.58 принимает BOOLEAN (windows::Win32::Foundation),
                // а не BOOL. BOOLEAN(0) == false.
                use windows::Win32::Foundation::BOOLEAN;
                use windows::Win32::System::Power::SetSuspendState;
                let ok = unsafe {
                    SetSuspendState(BOOLEAN(0), BOOLEAN(0), BOOLEAN(0)) // hibernate=false -> сон
                };
                if ok.as_bool() {
                    Ok("Сон включён".into())
                } else {
                    Err("Не удалось усыпить компьютер".into())
                }
            }
            #[cfg(target_os = "macos")]
            {
                run_out("pmset", &["sleepnow"])?;
                Ok("Сон включён".into())
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                run_out("systemctl", &["suspend"])?;
                Ok("Сон включён".into())
            }
        }
        "project" => {
            #[cfg(target_os = "windows")]
            {
                Command::new("DisplaySwitch.exe")
                    .spawn()
                    .map_err(|e| e.to_string())?;
                Ok("Меню проецирования открыто".into())
            }
            #[cfg(target_os = "macos")]
            {
                Err("на macOS используйте AirPlay в пункте управления".into())
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                Err("на Linux используйте настройки дисплея DE".into())
            }
        }
        "calc" => {
            #[cfg(target_os = "windows")]
            {
                Command::new("calc").spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "macos")]
            {
                run_out("open", &["-a", "Calculator"])?;
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                let launched = Command::new("gnome-calculator").spawn().is_ok()
                    || Command::new("kcalc").spawn().is_ok();
                if !launched {
                    return Err("Калькулятор не найден".into());
                }
            }
            Ok("Калькулятор открыт".into())
        }
        "desk" => {
            #[cfg(target_os = "windows")]
            {
                use windows::Win32::UI::Input::KeyboardAndMouse::{
                    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_D, VK_LWIN,
                };
                unsafe {
                    // keybd_event в 0.58 принимает bvk: u8.
                    keybd_event(VK_LWIN.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
                    keybd_event(VK_D.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
                    keybd_event(VK_D.0 as u8, 0, KEYEVENTF_KEYUP, 0);
                    keybd_event(VK_LWIN.0 as u8, 0, KEYEVENTF_KEYUP, 0);
                }
                Ok("Рабочий стол показан".into())
            }
            #[cfg(target_os = "macos")]
            {
                osascript("tell application \"System Events\" to key code 103")?;
                Ok("Рабочий стол показан".into())
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                if run_out("wmctrl", &["-k", "on"]).is_ok() {
                    Ok("Рабочий стол показан".into())
                } else if Command::new("xdotool").args(["key", "super+d"]).spawn().is_ok() {
                    Ok("Рабочий стол показан".into())
                } else {
                    Err("Установите wmctrl или xdotool".into())
                }
            }
        }
        "lock" => {
            #[cfg(target_os = "windows")]
            {
                Command::new("rundll32")
                    .args(["user32.dll,LockWorkStation"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "macos")]
            {
                if Command::new("/System/Library/CoreServices/Menu Extras/User.menu/Contents/Resources/CGSession")
                    .arg("-suspend")
                    .spawn()
                    .is_err()
                {
                    run_out("pmset", &["displaysleepnow"])?;
                }
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                run_out("loginctl", &["lock-session"])?;
            }
            Ok("Экран заблокирован".into())
        }
        _ => Err(format!("неизвестное действие: {name}")),
    }
}

// Глобальный доступ к состоянию авиарежима (заполнен в commands.rs через State).
#[cfg(target_os = "windows")]
static AIRPLANE_PREV: std::sync::Mutex<Option<(bool, bool)>> = std::sync::Mutex::new(None);

#[cfg(target_os = "windows")]
fn state_airplane_prev() -> std::sync::MutexGuard<'static, Option<(bool, bool)>> {
    AIRPLANE_PREV.lock().unwrap_or_else(|p| p.into_inner())
}
