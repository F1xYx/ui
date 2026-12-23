import { useEffect, useState } from "react";
import type { DragEvent, CSSProperties, ReactNode } from "react";
import { useSettings } from "../store/settings";
import { api, type Settings } from "../lib/api";
import { translate, type StringKey } from "../lib/i18n";
import HotkeyRecorder from "./HotkeyRecorder";

type Section =
  | "general"
  | "hotkeys"
  | "appearance"
  | "tiles"
  | "notifications"
  | "media"
  | "about";

const NAV: { id: Section; key: StringKey; icon: string }[] = [
  { id: "general", key: "sGeneral", icon: "⚙" },
  { id: "hotkeys", key: "sHotkeys", icon: "⌨" },
  { id: "appearance", key: "sAppearance", icon: "◐" },
  { id: "tiles", key: "sTiles", icon: "▦" },
  { id: "notifications", key: "sNotifications", icon: "!" },
  { id: "media", key: "sMedia", icon: "♫" },
  { id: "about", key: "sAbout", icon: "i" },
];

const ACCENTS = ["#0A84FF", "#5E5CE6", "#BF5AF2", "#FF375F", "#FF9F0A", "#30D158", "#64D2FF"];

function Row({
  label,
  desc,
  children,
}: {
  label: string;
  desc?: string;
  children: ReactNode;
}) {
  return (
    <div className="set-row">
      <div>
        <div className="set-label">{label}</div>
        {desc && <div className="set-desc">{desc}</div>}
      </div>
      {children}
    </div>
  );
}

function Switch({
  on,
  onChange,
  ariaLabel,
}: {
  on: boolean;
  onChange: (v: boolean) => void;
  ariaLabel: string;
}) {
  return (
    <div
      className={`switch ${on ? "on" : ""}`}
      role="switch"
      aria-checked={on}
      aria-label={ariaLabel}
      tabIndex={0}
      onClick={() => onChange(!on)}
      onKeyDown={(e) => {
        if (e.code === "Enter" || e.code === "Space") {
          e.preventDefault();
          onChange(!on);
        }
      }}
    />
  );
}

export default function SettingsWindow() {
  const { settings, load, ready, set } = useSettings();
  const [section, setSection] = useState<Section>("general");
  const [version, setVersion] = useState("");
  const [reduceTransparency, setReduceTransparency] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [dragId, setDragId] = useState<string | null>(null);

  useEffect(() => {
    load();
    api.versionGet().then(setVersion).catch(() => setVersion("1.0.0"));
    const mq = window.matchMedia("(prefers-reduced-transparency: reduce)");
    const apply = () =>
      setReduceTransparency(
        mq.matches,
      );
    apply();
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [load]);

  useEffect(() => {
    if (!toast) return;
    const iv = window.setTimeout(() => setToast(null), 3500);
    return () => window.clearTimeout(iv);
  }, [toast]);

  if (!ready || !settings) return null;
  const s = settings;
  const t = useSettings.getState().t;

  const theme = s.theme === "auto"
    ? window.matchMedia("(prefers-color-scheme: light)").matches
      ? "light"
      : "dark"
    : s.theme;

  const vars = {
    "--glass-blur": s.blur > 0 ? `blur(${s.blur}px) saturate(190%) brightness(1.08)` : "none",
    "--radius": `${s.radius}px`,
    "--accent": s.accent,
    "--grain": `${s.grain}`,
  } as CSSProperties;

  const allCombos = () => [
    s.hotkey_overlay,
    s.hotkey_play_pause,
    s.hotkey_next,
    s.hotkey_prev,
    s.hotkey_dnd,
    s.hotkey_clear,
  ];

  const setHotkey = (field: keyof Settings, value: string) => set({ [field]: value } as Partial<Settings>);

  // Редактор плиток: drag-reorder + переключатели
  const onTileDragStart = (id: string) => setDragId(id);
  const onTileDrop = (targetId: string) => {
    if (!dragId || dragId === targetId) return;
    const list = [...s.tiles];
    const from = list.indexOf(dragId);
    const to = list.indexOf(targetId);
    if (from < 0 || to < 0) return;
    list.splice(from, 1);
    list.splice(to, 0, dragId);
    set({ tiles: list });
    setDragId(null);
  };
  const toggleTile = (id: string) => {
    const list = s.tiles.includes(id)
      ? s.tiles.filter((x) => x !== id)
      : [...s.tiles, id];
    set({ tiles: list });
  };
  const ALL_TILES: { id: string; key: StringKey }[] = [
    { id: "shot", key: "shot" },
    { id: "sleep", key: "sleep" },
    { id: "desk", key: "desk" },
    { id: "lock", key: "lock" },
    { id: "calc", key: "calc" },
    { id: "project", key: "project" },
  ];
  const orderIndex = (id: string) => s.tiles.indexOf(id);

  return (
    <div className="settings-root" data-theme={theme} style={vars} data-reduce={reduceTransparency ? "true" : "false"}>
      <aside className="settings-side">
        {NAV.map((n) => (
          <button
            key={n.id}
            className={`settings-nav ${section === n.id ? "active" : ""}`}
            onClick={() => setSection(n.id)}
          >
            <span aria-hidden="true">{n.icon}</span>
            {translate(s.language, n.key)}
          </button>
        ))}
      </aside>

      <main className="settings-body">
        {section === "general" && (
          <>
            <h1>{t("sGeneral")}</h1>
            <div className="card">
              <Row label={t("autostart")} desc={t("autostartDesc")}>
                <Switch
                  on={s.autostart}
                  onChange={(v) => api.autostartSet(v).then(() => set({ autostart: v })).catch(() => setToast(t("errorTitle")))}
                  ariaLabel={t("autostart")}
                />
              </Row>
              <Row label={t("language")}>
                <select
                  className="ctl"
                  value={s.language}
                  onChange={(e) => set({ language: e.target.value as Settings["language"] })}
                >
                  <option value="ru">Русский</option>
                  <option value="en">English</option>
                </select>
              </Row>
              <Row label={t("monitor")}>
                <select
                  className="ctl"
                  value={s.monitor}
                  onChange={(e) => set({ monitor: e.target.value as Settings["monitor"] })}
                >
                  <option value="cursor">{t("monitorCursor")}</option>
                  <option value="primary">{t("monitorPrimary")}</option>
                </select>
              </Row>
              <Row label={t("holdMode")} desc={t("holdModeDesc")}>
                <Switch on={s.hold_mode} onChange={(v) => set({ hold_mode: v })} ariaLabel={t("holdMode")} />
              </Row>
              <Row label={t("position")}>
                <select
                  className="ctl"
                  value={s.position}
                  onChange={(e) => set({ position: e.target.value as Settings["position"] })}
                >
                  <option value="center">{t("posCenter")}</option>
                  <option value="top-right">{t("posTopRight")}</option>
                </select>
              </Row>
              <Row label={t("screenMask")} desc={t("screenMaskDesc")}>
                <Switch on={s.screen_mask} onChange={(v) => set({ screen_mask: v })} ariaLabel={t("screenMask")} />
              </Row>
            </div>
          </>
        )}

        {section === "hotkeys" && (
          <>
            <h1>{t("sHotkeys")}</h1>
            <div className="card">
              <div className="set-desc" style={{ marginBottom: 12 }}>
                {t("hotkeyHint")}
              </div>
              <Row label={t("hotkeyOverlay")}>
                <HotkeyRecorder
                  label={t("hotkeyOverlay")}
                  value={s.hotkey_overlay}
                  taken={allCombos().filter((c) => c !== s.hotkey_overlay)}
                  onChange={(v) => setHotkey("hotkey_overlay", v)}
                />
              </Row>
              <Row label={t("hotkeyPlayPause")}>
                <HotkeyRecorder
                  label={t("hotkeyPlayPause")}
                  value={s.hotkey_play_pause}
                  taken={allCombos().filter((c) => c !== s.hotkey_play_pause)}
                  onChange={(v) => setHotkey("hotkey_play_pause", v)}
                />
              </Row>
              <Row label={t("hotkeyNext")}>
                <HotkeyRecorder
                  label={t("hotkeyNext")}
                  value={s.hotkey_next}
                  taken={allCombos().filter((c) => c !== s.hotkey_next)}
                  onChange={(v) => setHotkey("hotkey_next", v)}
                />
              </Row>
              <Row label={t("hotkeyPrev")}>
                <HotkeyRecorder
                  label={t("hotkeyPrev")}
                  value={s.hotkey_prev}
                  taken={allCombos().filter((c) => c !== s.hotkey_prev)}
                  onChange={(v) => setHotkey("hotkey_prev", v)}
                />
              </Row>
              <Row label={t("hotkeyDnd")}>
                <HotkeyRecorder
                  label={t("hotkeyDnd")}
                  value={s.hotkey_dnd}
                  taken={allCombos().filter((c) => c !== s.hotkey_dnd)}
                  onChange={(v) => setHotkey("hotkey_dnd", v)}
                />
              </Row>
              <Row label={t("hotkeyClear")}>
                <HotkeyRecorder
                  label={t("hotkeyClear")}
                  value={s.hotkey_clear}
                  taken={allCombos().filter((c) => c !== s.hotkey_clear)}
                  onChange={(v) => setHotkey("hotkey_clear", v)}
                />
              </Row>
              <div className="rec-ok">{t("hotkeySaved")}</div>
            </div>
          </>
        )}

        {section === "appearance" && (
          <>
            <h1>{t("sAppearance")}</h1>
            <div className="card">
              <Row label={t("theme")}>
                <select
                  className="ctl"
                  value={s.theme}
                  onChange={(e) => set({ theme: e.target.value as Settings["theme"] })}
                >
                  <option value="auto">{t("themeAuto")}</option>
                  <option value="dark">{t("themeDark")}</option>
                  <option value="light">{t("themeLight")}</option>
                </select>
              </Row>
              <Row label={`${t("blur")} — ${s.blur}px`}>
                <input
                  type="range" className="ctl" min={0} max={80} step={2}
                  value={s.blur}
                  onChange={(e) => set({ blur: Number(e.target.value) })}
                />
              </Row>
              <Row label={`${t("transparency")} — ${Math.round(s.transparency * 100)}%`}>
                <input
                  type="range" className="ctl" min={0.4} max={1} step={0.05}
                  value={s.transparency}
                  onChange={(e) => set({ transparency: Number(e.target.value) })}
                />
              </Row>
              <Row label={`${t("grain")} — ${Math.round(s.grain * 100)}%`}>
                <input
                  type="range" className="ctl" min={0} max={0.12} step={0.01}
                  value={s.grain}
                  onChange={(e) => set({ grain: Number(e.target.value) })}
                />
              </Row>
              <Row label={`${t("radius")} — ${Math.round(s.radius)}px`}>
                <input
                  type="range" className="ctl" min={8} max={36} step={1}
                  value={s.radius}
                  onChange={(e) => set({ radius: Number(e.target.value) })}
                />
              </Row>
              <Row label={t("accent")}>
                <span style={{ display: "flex", gap: 6, alignItems: "center" }}>
                  {ACCENTS.map((c) => (
                    <button
                      key={c}
                      aria-label={c}
                      onClick={() => set({ accent: c })}
                      style={{
                        width: 22, height: 22, borderRadius: 8, background: c, cursor: "pointer",
                        outline: s.accent === c ? "2px solid var(--text)" : "none",
                        outlineOffset: 2,
                      }}
                    />
                  ))}
                  <input
                    className="txt-input" style={{ width: 90 }} value={s.accent}
                    onChange={(e) => set({ accent: e.target.value })}
                    aria-label={t("accent")}
                  />
                </span>
              </Row>
              <Row label={t("reducedTransparency")}>
                <Switch
                  on={reduceTransparency}
                  onChange={() => {
                    window.alert(
                      s.language === "ru"
                        ? "Этот режим управляется системой: Настройки → Специальные возможности."
                        : "This mode is controlled by the OS: Settings → Accessibility.",
                    );
                  }}
                  ariaLabel={t("reducedTransparency")}
                />
              </Row>
            </div>
            <div className="card">
              <h2 style={{ color: "var(--text)" }}>{t("sAppearance")}</h2>
              <div className="mini-preview">
                <div className="dot on" />
                <div className="dot" />
                <div className="dot" />
                <span style={{ fontSize: 12, color: "var(--text2)" }}>Glass Overlay</span>
              </div>
            </div>
          </>
        )}

        {section === "tiles" && (
          <>
            <h1>{t("sTiles")}</h1>
            <div className="card">
              <div className="set-desc" style={{ marginBottom: 12 }}>{t("tilesDesc")}</div>
              <div className="tiles-editor">
                {ALL_TILES.slice()
                  .sort((a, b) => {
                    const ia = orderIndex(a.id);
                    const ib = orderIndex(b.id);
                    return (ia < 0 ? 999 : ia) - (ib < 0 ? 999 : ib);
                  })
                  .map((tile) => (
                    <div
                      key={tile.id}
                      className={`tile-row ${s.tiles.includes(tile.id) ? "" : "off"} ${dragId === tile.id ? "dragging" : ""}`}
                      draggable
                      onDragStart={() => onTileDragStart(tile.id)}
                      onDragOver={(e) => e.preventDefault()}
                      onDrop={() => onTileDrop(tile.id)}
                    >
                      <span className="grip" aria-hidden="true">⣿</span>
                      <span style={{ flex: 1 }}>{translate(s.language, tile.key)}</span>
                      <Switch
                        on={s.tiles.includes(tile.id)}
                        onChange={() => toggleTile(tile.id)}
                        ariaLabel={translate(s.language, tile.key)}
                      />
                    </div>
                  ))}
              </div>
            </div>
          </>
        )}

        {section === "notifications" && (
          <>
            <h1>{t("sNotifications")}</h1>
            <div className="card">
              <Row label={t("notifEnabled")} desc={t("notifEnabledDesc")}>
                <Switch
                  on={s.notifications_enabled}
                  onChange={(v) => set({ notifications_enabled: v })}
                  ariaLabel={t("notifEnabled")}
                />
              </Row>
              <Row label={t("notifMax")}>
                <input
                  className="txt-input" type="number" min={1} max={50}
                  value={s.notifications_max}
                  onChange={(e) => set({ notifications_max: Math.max(1, Math.min(50, Number(e.target.value) || 1)) })}
                  aria-label={t("notifMax")}
                />
              </Row>
              <Row label={t("notifMuted")}>
                <input
                  className="txt-input"
                  value={s.muted_apps.join(", ")}
                  onChange={(e) =>
                    set({ muted_apps: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })
                  }
                  aria-label={t("notifMuted")}
                />
              </Row>
            </div>
          </>
        )}

        {section === "media" && (
          <>
            <h1>{t("sMedia")}</h1>
            <div className="card">
              <Row label={t("mediaPrefer")} desc={t("mediaPreferDesc")}>
                <input
                  className="txt-input"
                  value={s.media_prefer.join(", ")}
                  onChange={(e) =>
                    set({ media_prefer: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })
                  }
                  aria-label={t("mediaPrefer")}
                />
              </Row>
              <Row label={t("coverArt")}>
                <Switch on={s.cover_art} onChange={(v) => set({ cover_art: v })} ariaLabel={t("coverArt")} />
              </Row>
            </div>
          </>
        )}

        {section === "about" && (
          <>
            <h1>{t("sAbout")}</h1>
            <div className="card">
              <div style={{ display: "flex", gap: 16, alignItems: "center", marginBottom: 12 }}>
                <div className="about-logo" aria-hidden="true" />
                <div>
                  <div style={{ fontSize: 17, fontWeight: 700 }}>Glass Overlay</div>
                  <div style={{ fontSize: 12, color: "var(--text2)" }}>
                    {t("version")}: {version}
                  </div>
                </div>
              </div>
              <div className="set-desc" style={{ marginBottom: 10 }}>{t("aboutDesc")}</div>
              <div className="set-desc" style={{ marginBottom: 16 }}>{t("aboutPrivacy")}</div>
              <div style={{ display: "flex", gap: 10 }}>
                <button className="btn" onClick={() => api.settingsExport().then(setToast).catch((e) => setToast(String(e)))}>
                  {t("exportSettings")}
                </button>
                <button className="btn" onClick={() => api.settingsImport().then(setToast).catch((e) => setToast(String(e)))}>
                  {t("importSettings")}
                </button>
              </div>
              <div className="set-desc" style={{ marginTop: 14 }}>{t("aboutUpdates")}</div>
            </div>
          </>
        )}
      </main>

      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
