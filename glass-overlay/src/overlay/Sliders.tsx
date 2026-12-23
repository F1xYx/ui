import { useRef } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { api } from "../lib/api";
import { useSettings } from "../store/settings";
import { useUI } from "../store/ui";

function HSlider({
  value,
  onChange,
  onCommit,
  supported,
  title,
  icon,
  label,
  onIconClick,
}: {
  value: number;
  onChange: (v: number) => void;
  onCommit: (v: number) => void;
  supported: boolean;
  title: string;
  icon: JSX.Element;
  label?: string;
  onIconClick?: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const timer = useRef<number | null>(null);

  const setFromEvent = (e: PointerEvent | ReactPointerEvent) => {
    const el = ref.current;
    if (!el || !supported) return;
    const rect = el.getBoundingClientRect();
    const v = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    onChange(v);
    if (timer.current) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => onCommit(v), 160);
  };

  const onPointerDown = (e: ReactPointerEvent) => {
    if (!supported) return;
    setFromEvent(e);
    const move = (ev: PointerEvent) => setFromEvent(ev);
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div className={`hs ${supported ? "" : "off"}`} title={supported ? title : `${title} — недоступно`}>
      <button
        className={`hs-icon ${onIconClick ? "clickable" : ""}`}
        onClick={onIconClick}
        aria-label={title}
        tabIndex={onIconClick ? 0 : -1}
        style={onIconClick ? undefined : { cursor: "default" }}
      >
        {icon}
      </button>
      <div
        ref={ref}
        className="hs-track"
        onPointerDown={onPointerDown}
        role="slider"
        aria-label={title}
        aria-valuenow={Math.round(value * 100)}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <div className="hs-fill" style={{ width: `${value * 100}%` }} />
        <div className="hs-dot" style={{ left: `${value * 100}%` }} />
      </div>
      {label && <span className="hs-val">{label}</span>}
    </div>
  );
}

export default function Sliders({ className }: { className?: string }) {
  const t = useSettings((s) => s.t);
  const ui = useUI();

  const volValue = ui.muted ? 0 : ui.volume;

  return (
    <div className={`sliders ${className ?? ""}`}>
      {ui.brightnessSupported && (
        <HSlider
          value={ui.brightness}
          supported
          title={t("brightness")}
          label={`${Math.round(ui.brightness * 100)}%`}
          onChange={(v) => useUI.getState().brightnessLocal(v)}
          onCommit={(v) => api.brightnessSet(v).catch(() => useUI.setState({ brightnessSupported: false }))}
          icon={
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">
              <circle cx="12" cy="12" r="4" fill="currentColor" stroke="none" />
              <path d="M12 2.8v2.4M12 18.8v2.4M2.8 12h2.4M18.8 12h2.4M5.2 5.2l1.7 1.7M17.1 17.1l1.7 1.7M18.8 5.2l-1.7 1.7M6.9 17.1l-1.7 1.7" />
            </svg>
          }
        />
      )}
      <HSlider
        value={volValue}
        supported
        title={ui.muted ? `${t("volume")} — ${t("unmuted")}` : t("volume")}
        label={`${Math.round(volValue * 100)}%`}
        onChange={(v) => {
          useUI.getState().volumeLocal(v);
          if (v > 0 && ui.muted) {
            api.volumeMute().then(() => useUI.setState({ muted: false })).catch(() => {});
          }
        }}
        onCommit={(v) => api.volumeSet(v).catch(() => {})}
        onIconClick={() =>
          api
            .volumeMute()
            .then((m) => useUI.setState({ muted: m }))
            .catch(() => {})
        }
        icon={
          ui.muted || volValue === 0 ? (
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">
              <path d="M4 9.5h4l5-4v13l-5-4H4z" fill="currentColor" stroke="none" />
              <path d="M16.5 9.5l5 5M21.5 9.5l-5 5" />
            </svg>
          ) : (
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">
              <path d="M4 9.5h4l5-4v13l-5-4H4z" fill="currentColor" stroke="none" />
              <path d="M16.5 8.8a5 5 0 0 1 0 6.4M19 6.3a8.6 8.6 0 0 1 0 11.4" />
            </svg>
          )
        }
      />
      {!ui.brightnessSupported && (
        <div className="hs-note">{t("brightnessUnavailable")}</div>
      )}
    </div>
  );
}
