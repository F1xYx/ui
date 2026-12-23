import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  hotkey_overlay: string;
  hotkey_play_pause: string;
  hotkey_next: string;
  hotkey_prev: string;
  hotkey_dnd: string;
  hotkey_clear: string;
  hold_mode: boolean;
  language: "ru" | "en";
  theme: "auto" | "dark" | "light";
  blur: number;
  transparency: number;
  grain: number;
  radius: number;
  accent: string;
  position: "center" | "top-right";
  screen_mask: boolean;
  autostart: boolean;
  monitor: "cursor" | "primary";
  tiles: string[];
  notifications_enabled: boolean;
  notifications_max: number;
  muted_apps: string[];
  media_prefer: string[];
  cover_art: boolean;
  city: string;
}

export interface NowPlaying {
  title: string;
  artist: string;
  album: string;
  playing: boolean;
  position: number;
  duration: number;
  source: string;
  /** Идентификатор сессии (AUMID) — для переключения плееров. */
  id: string;
  /** Человеческое имя плеера. */
  app: string;
  shuffle: boolean;
  repeat: "off" | "track" | "all";
  /** Момент последнего обновления позиции от ОС (unix, сек). */
  last_updated: number;
  cover?: string | null;
}

export interface MediaSession {
  id: string;
  app: string;
  playing: boolean;
}

export interface NotifItem {
  id: string;
  app: string;
  title: string;
  body: string;
  ts: number;
}

export interface NotifState {
  items: NotifItem[];
  dnd: boolean;
  supported: boolean;
}

export interface Stats {
  cpu: number;
  ram_used: number;
  ram_total: number;
  battery: number | null;
  charging: boolean;
}

export interface VolumeState {
  volume: number;
  muted: boolean;
}

export interface ConnState {
  wifi: boolean;
  bluetooth: boolean;
  hotspot: boolean;
  airplane: boolean;
  wifi_name: string;
  bt_count: number;
  hotspot_clients: number;
  errors: Record<string, string>;
}

export const api = {
  settingsGet: () => invoke<Settings>("settings_get"),
  settingsSet: (settings: Settings) => invoke<void>("settings_set", { settings }),
  overlayHide: () => invoke<void>("overlay_hide"),
  overlayToggle: () => invoke<void>("overlay_toggle"),
  openSettings: () => invoke<void>("open_settings"),
  mediaGet: () => invoke<NowPlaying | null>("media_get"),
  mediaAction: (action: string) => invoke<void>("media_action", { action }),
  mediaSessions: () => invoke<MediaSession[]>("media_sessions"),
  mediaSelect: (id: string) => invoke<void>("media_select", { id }),
  volumeGet: () => invoke<VolumeState>("volume_get"),
  volumeSet: (v: number) => invoke<void>("volume_set", { v }),
  volumeMute: () => invoke<boolean>("volume_mute"),
  brightnessGet: () => invoke<number>("brightness_get"),
  brightnessSet: (v: number) => invoke<void>("brightness_set", { v }),
  nightGet: () => invoke<boolean>("night_get"),
  nightSet: (on: boolean) => invoke<boolean>("night_set", { on }),
  statsGet: () => invoke<Stats>("stats_get"),
  notificationsGet: () => invoke<NotifState>("notifications_get"),
  notificationsDismiss: (id: string) => invoke<void>("notifications_dismiss", { id }),
  notificationsClear: () => invoke<void>("notifications_clear"),
  dndToggle: () => invoke<boolean>("dnd_toggle"),
  dndSet: (on: boolean) => invoke<void>("dnd_set", { on }),
  connStatus: () => invoke<Record<string, string>>("conn_status"),
  connToggle: (kind: string) => invoke<boolean>("conn_toggle", { kind }),
  tileAction: (name: string) => invoke<string>("tile_action", { name }),
  versionGet: () => invoke<string>("version_get"),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  shortcutsSuspend: (on: boolean) => invoke<void>("shortcuts_suspend", { on }),
  autostartSet: (on: boolean) => invoke<void>("autostart_set", { on }),
  settingsExport: () => invoke<string>("settings_export"),
  settingsImport: () => invoke<string>("settings_import"),
};

/** Разбор карты conn_status в удобный объект. */
export function parseConn(map: Record<string, string> | null): ConnState {
  const s = (k: string): boolean => {
    const v = map?.[k];
    return v === "true";
  };
  const errors: Record<string, string> = {};
  for (const k of ["wifi", "bluetooth", "hotspot", "airplane"]) {
    const v = map?.[k] ?? "";
    if (v.startsWith("err:")) errors[k] = v.slice(4);
  }
  return {
    wifi: s("wifi"),
    bluetooth: s("bluetooth"),
    hotspot: s("hotspot"),
    airplane: s("airplane"),
    wifi_name: map?.["wifi_name"] ?? "",
    bt_count: Number(map?.["bt_count"] ?? 0),
    hotspot_clients: Number(map?.["hotspot_clients"] ?? 0),
    errors,
  };
}

export function formatTime(sec: number): string {
  if (!isFinite(sec) || sec < 0) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

/** «2 мин», «5 ч», «только что» — для уведомлений. */
export function timeAgo(ts: number, lang: string): string {
  if (!ts) return "";
  const d = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (d < 45) return lang === "en" ? "now" : "сейчас";
  if (d < 3600) return lang === "en" ? `${Math.floor(d / 60)} min` : `${Math.floor(d / 60)} мин`;
  if (d < 86400) return lang === "en" ? `${Math.floor(d / 3600)} h` : `${Math.floor(d / 3600)} ч`;
  return lang === "en" ? `${Math.floor(d / 86400)} d` : `${Math.floor(d / 86400)} д`;
}

/** Стабильный цвет аватара приложения по его имени. */
export function appHue(name: string): number {
  let h = 0;
  for (let i = 0; i < name.length; i++) {
    h = (h * 31 + name.charCodeAt(i)) >>> 0;
  }
  return h % 360;
}

/** Градиент-заглушка обложки, стабильная для одного трека. */
export function trackGradient(seed: string): string {
  let h = 0;
  for (let i = 0; i < seed.length; i++) {
    h = (h * 31 + seed.charCodeAt(i)) >>> 0;
  }
  const a = h % 360;
  const b = (a + 80 + (h % 90)) % 360;
  return `conic-gradient(from 210deg, hsl(${a} 80% 58%), hsl(${b} 78% 52%), hsl(${a} 82% 60%))`;
}

export function fmtBytes(n: number): string {
  const gb = n / 1024 ** 3;
  return `${gb.toFixed(1)} ГБ`;
}
