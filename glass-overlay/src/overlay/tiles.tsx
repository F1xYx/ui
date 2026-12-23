import { useState } from "react";
import type { CSSProperties } from "react";
import { api, parseConn } from "../lib/api";
import { useSettings } from "../store/settings";
import { useUI } from "../store/ui";
import type { StringKey } from "../lib/i18n";

/* Базовый набор иконок Windows 11 (штрих 1.7, вид 24px). */
const S = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.7,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
};

export const Icon = {
  wifi: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <path d="M2.8 8.6a14.5 14.5 0 0 1 18.4 0M5.6 12a10.4 10.4 0 0 1 12.8 0M8.5 15.4a6.2 6.2 0 0 1 7 0" />
      <circle cx="12" cy="18.7" r="1.5" fill="currentColor" stroke="none" />
    </svg>
  ),
  bluetooth: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <path d="M6.5 8l11 8-5.5 4V4l5.5 4-11 8" />
    </svg>
  ),
  airplane: (
    <svg className="ic" viewBox="0 0 24 24" fill="currentColor" stroke="none">
      <path d="M21 15.5v-1.8l-7.5-4.2V4.4A1.4 1.4 0 0 0 12.1 3a1.4 1.4 0 0 0-1.4 1.4v5.1L3.2 13.7v1.8l7.5-2.1v5l-2.3 1.4v1.4l3.7-1 3.7 1v-1.4l-2.3-1.4v-5l7.5 2.1z" />
    </svg>
  ),
  hotspot: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <rect x="7.5" y="2.8" width="9" height="18.4" rx="2.6" />
      <path d="M10.5 18.6h3" />
      <path d="M4.2 8.4a9.5 9.5 0 0 0 0 7.2M19.8 8.4a9.5 9.5 0 0 1 0 7.2" />
    </svg>
  ),
  night: (
    <svg className="ic" viewBox="0 0 24 24" fill="currentColor" stroke="none">
      <path d="M20.6 14.8A8.6 8.6 0 0 1 9.2 3.4 8.6 8.6 0 1 0 20.6 14.8z" />
    </svg>
  ),
  dnd: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <path d="M6.4 9.5a5.6 5.6 0 0 1 11.2 0c0 4.2 1.4 5.6 1.4 5.6H5s1.4-1.4 1.4-5.6" />
      <path d="M10.2 18.3a2 2 0 0 0 3.6 0" />
      <path d="M3.5 3.5l17 17" />
    </svg>
  ),
  shot: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <path d="M4 8V5.6A1.6 1.6 0 0 1 5.6 4H8M16 4h2.4A1.6 1.6 0 0 1 20 5.6V8M20 16v2.4a1.6 1.6 0 0 1-1.6 1.6H16M8 20H5.6A1.6 1.6 0 0 1 4 18.4V16" />
      <circle cx="12" cy="12" r="3.1" />
    </svg>
  ),
  sleep: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <path d="M12 3.5v6.2" />
      <path d="M6.6 6.9a8.2 8.2 0 1 0 10.8 0" />
    </svg>
  ),
  desk: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <rect x="3" y="4.5" width="18" height="12" rx="2" />
      <path d="M12 16.5v3M8.5 21.5h7" />
    </svg>
  ),
  lock: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <rect x="5.5" y="10.5" width="13" height="9.5" rx="2.6" />
      <path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5M12 14.2v2.2" />
    </svg>
  ),
  calc: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <rect x="5" y="3" width="14" height="18" rx="2.5" />
      <path d="M8.5 7.5h7M8.7 12h.01M12 12h.01M15.3 12h.01M8.7 15.5h.01M12 15.5h.01M15.3 15.5h.01" />
    </svg>
  ),
  project: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <rect x="3" y="4.5" width="14" height="10.5" rx="2" />
      <path d="M21 8.5v7a4.5 4.5 0 0 1-4.5 4.5H9" />
    </svg>
  ),
  gear: (
    <svg className="ic" viewBox="0 0 24 24" {...S}>
      <circle cx="12" cy="12" r="3" />
      <path d="M19.2 12a7.2 7.2 0 0 0-.1-1.1l2-1.5-2-3.4-2.3 1a7.4 7.4 0 0 0-1.9-1.1l-.3-2.5h-4l-.3 2.5a7.4 7.4 0 0 0-1.9 1.1l-2.3-1-2 3.4 2 1.5a7.2 7.2 0 0 0 0 2.2l-2 1.5 2 3.4 2.3-1a7.4 7.4 0 0 0 1.9 1.1l.3 2.5h4l.3-2.5a7.4 7.4 0 0 0 1.9-1.1l2.3 1 2-3.4-2-1.5c.1-.4.1-.7.1-1.1z" />
    </svg>
  ),
};

export interface QuickDef {
  key: StringKey;
  glow: string;
  icon: JSX.Element;
  isOn: (conn: ReturnType<typeof useUI.getState>["conn"], ui: { dnd: boolean; night: boolean }) => boolean;
  status: (conn: ReturnType<typeof useUI.getState>["conn"], lang: string) => string;
  toggle: () => Promise<boolean | void>;
}

/** Плитки нижнего ряда-действий (однократные команды). */
export interface ActionDef {
  key: StringKey;
  icon: JSX.Element;
}

export const QUICK_DEFS: QuickDef[] = [
  {
    key: "wifi",
    glow: "var(--wifi)",
    icon: Icon.wifi,
    isOn: (c) => c.wifi,
    status: (c, lang) => {
      if (c.errors.wifi) return lang === "en" ? "n/a" : "н/д";
      return c.wifi ? c.wifi_name || (lang === "en" ? "on" : "вкл") : lang === "en" ? "off" : "выкл";
    },
    toggle: () => api.connToggle("wifi"),
  },
  {
    key: "bluetooth",
    glow: "var(--bt)",
    icon: Icon.bluetooth,
    isOn: (c) => c.bluetooth,
    status: (c, lang) => {
      if (c.errors.bluetooth) return lang === "en" ? "n/a" : "н/д";
      if (!c.bluetooth) return lang === "en" ? "off" : "выкл";
      return c.bt_count > 0
        ? lang === "en"
          ? `${c.bt_count} dev.`
          : `${c.bt_count} устр.`
        : lang === "en"
          ? "on"
          : "вкл";
    },
    toggle: () => api.connToggle("bluetooth"),
  },
  {
    key: "airplane",
    glow: "var(--warn)",
    icon: Icon.airplane,
    isOn: (c) => c.airplane,
    status: (c, lang) =>
      c.errors.airplane
        ? lang === "en"
          ? "n/a"
          : "н/д"
        : c.airplane
          ? lang === "en"
            ? "on"
            : "вкл"
          : lang === "en"
            ? "off"
            : "выкл",
    toggle: () => api.connToggle("airplane"),
  },
  {
    key: "hotspot",
    glow: "var(--ok)",
    icon: Icon.hotspot,
    isOn: (c) => c.hotspot,
    status: (c, lang) => {
      if (c.errors.hotspot) return lang === "en" ? "n/a" : "н/д";
      if (!c.hotspot) return lang === "en" ? "off" : "выкл";
      return c.hotspot_clients > 0
        ? lang === "en"
          ? `${c.hotspot_clients} conn.`
          : `${c.hotspot_clients} подкл.`
        : lang === "en"
          ? "on"
          : "вкл";
    },
    toggle: () => api.connToggle("hotspot"),
  },
  {
    key: "night",
    glow: "var(--night)",
    icon: Icon.night,
    isOn: (_c, ui) => ui.night,
    status: (_c, lang) => (lang === "en" ? "gamma" : "гамма"),
    toggle: async () => {
      const on = !useUI.getState().night;
      try {
        await api.nightSet(on);
      } catch {
        useUI.setState({ night: false });
        throw undefined;
      }
      return on;
    },
  },
  {
    key: "dnd",
    glow: "var(--dnd)",
    icon: Icon.dnd,
    isOn: (_c, ui) => ui.dnd,
    status: (_c, lang) => (lang === "en" ? "focus" : "фокус"),
    toggle: () => api.dndToggle(),
  },
];

/** Быстрая сетка 3×2 в стиле быстрых настроек Windows 11. */
export function QuickGrid({ className }: { className?: string }) {
  const t = useSettings((s) => s.t);
  const settings = useSettings((s) => s.settings);
  const conn = useUI((s) => s.conn);
  const dnd = useUI((s) => s.dnd);
  const night = useUI((s) => s.night);
  const [busy, setBusy] = useState<string | null>(null);
  const lang = settings?.language ?? "ru";

  const act = async (key: string, def: QuickDef) => {
    setBusy(key);
    try {
      await def.toggle();
    } catch {
      /* ошибка видна в статусе после refresh */
    } finally {
      setBusy(null);
      try {
        const st = await api.connStatus();
        useUI.setState({ conn: parseConn(st) });
      } catch {
        /* бэкенд недоступен — игнорируем */
      }
    }
  };

  return (
    <div className={`qs-grid ${className ?? ""}`}>
      {QUICK_DEFS.map((def) => {
        const on = def.isOn(conn, { dnd, night });
        const errKey = def.key as string;
        const err = (conn.errors as Record<string, string>)[errKey];
        return (
          <button
            key={def.key}
            className={`qs ${on ? "on" : ""} ${busy === def.key ? "busy" : ""}`}
            style={{ "--gl": def.glow } as CSSProperties}
            onClick={() => act(def.key, def)}
            aria-pressed={on}
            title={err ? err : t(def.key)}
          >
            {def.icon}
            <span className="qs-label">{t(def.key)}</span>
            <span className="qs-status">{def.status(conn, lang)}</span>
          </button>
        );
      })}
    </div>
  );
}

/** Действия: скриншот / сон / рабочий стол / блокировка / калькулятор / проектор. */
export function ActionRow({ className }: { className?: string }) {
  const t = useSettings((s) => s.t);
  const tiles = useSettings((s) => s.settings?.tiles ?? []);
  const ACTIONS: Record<string, ActionDef> = {
    shot: { key: "shot", icon: Icon.shot },
    sleep: { key: "sleep", icon: Icon.sleep },
    desk: { key: "desk", icon: Icon.desk },
    lock: { key: "lock", icon: Icon.lock },
    calc: { key: "calc", icon: Icon.calc },
    project: { key: "project", icon: Icon.project },
  };
  return (
    <div className={`act-row ${className ?? ""}`}>
      {tiles.filter((id) => ACTIONS[id]).map((id) => (
        <button
          key={id}
          className="act"
          onClick={async () => {
            try {
              await api.tileAction(id);
            } catch (e) {
              console.error(id, e);
            }
          }}
          title={t(ACTIONS[id].key)}
          aria-label={t(ACTIONS[id].key)}
        >
          {ACTIONS[id].icon}
        </button>
      ))}
    </div>
  );
}
