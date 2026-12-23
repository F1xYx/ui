import { useEffect, useMemo, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { api, formatTime, trackGradient, type NowPlaying } from "../lib/api";
import { useSettings } from "../store/settings";
import { useUI } from "../store/ui";

function PlayIcon({ playing }: { playing: boolean }) {
  return playing ? (
    <svg width="20" height="20" viewBox="0 0 24 24" fill="#fff">
      <path d="M6.5 5h3.6v14H6.5zM13.9 5h3.6v14h-3.6z" />
    </svg>
  ) : (
    <svg width="20" height="20" viewBox="0 0 24 24" fill="#fff">
      <path d="M7 4.8v14.4L19.5 12z" />
    </svg>
  );
}

/** Плавная позиция трека: ОС присылает обновления раз в секунду —
 *  мы интерполируем каждую сотую секунды. */
function useSmoothPosition(np: NowPlaying | null, npAt: number): number {
  const baseRef = useRef({ pos: 0, at: 0, playing: false, dur: 0 });
  const [pos, setPos] = useState(0);
  useEffect(() => {
    baseRef.current = {
      pos: np?.position ?? 0,
      at: npAt || Date.now() / 1000,
      playing: !!np?.playing,
      dur: np?.duration ?? 0,
    };
  }, [np, npAt]);
  useEffect(() => {
    const iv = window.setInterval(() => {
      const b = baseRef.current;
      const est = b.playing ? b.pos + Math.max(0, Date.now() / 1000 - b.at) : b.pos;
      setPos(b.dur > 0 ? Math.min(est, b.dur) : est);
    }, 250);
    return () => window.clearInterval(iv);
  }, []);
  return pos;
}

export default function MusicPlayer({ className }: { className?: string }) {
  const t = useSettings((s) => s.t);
  const settings = useSettings((s) => s.settings);
  const lang = settings?.language ?? "ru";
  const np = useUI((s) => s.np);
  const npAt = useUI((s) => s.npAt);
  const sessions = useUI((s) => s.sessions);
  const dragging = useRef(false);
  const dragPosRef = useRef<number | null>(null);
  const [dragPos, setDragPos] = useState<number | null>(null);
  useEffect(() => {
    dragPosRef.current = dragPos;
  }, [dragPos]);
  const position = useSmoothPosition(np, npAt);

  const shownPos = dragPos ?? position;
  const percent = useMemo(() => {
    if (!np || np.duration <= 0) return 0;
    return Math.min(100, (shownPos / np.duration) * 100);
  }, [np, shownPos]);

  const gradient = useMemo(
    () => trackGradient(np ? `${np.title}|${np.artist}` : "empty"),
    [np],
  );

  const startSeek = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!np || np.duration <= 0) return;
    dragging.current = true;
    const el = e.currentTarget;
    const rect = el.getBoundingClientRect();
    const calc = (clientX: number) => {
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
      setDragPos(ratio * np.duration);
    };
    calc(e.clientX);
    const move = (ev: PointerEvent) => calc(ev.clientX);
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      dragging.current = false;
      if (dragPosRef.current != null) {
        api.mediaAction(`seek:${dragPosRef.current.toFixed(1)}`).catch(() => {
          /* плеер не поддерживает перемотку — молча игнорируем */
        });
        window.setTimeout(() => setDragPos(null), 700);
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const body = (np: NowPlaying | null) => {
    if (!np || (!np.title && !np.artist)) {
      return (
        <div className="mu-empty">
          <svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.4" opacity="0.6">
            <circle cx="6" cy="17" r="2.6" />
            <circle cx="17" cy="15" r="2.6" />
            <path d="M8.6 17V7l11-2v10" />
          </svg>
          <b>{t("nothingPlaying")}</b>
          <span>{t("nothingPlayingHint")}</span>
        </div>
      );
    }
    const repeatCycle: Record<string, string> = { off: "track", track: "all", all: "off" };
    return (
      <>
        <div className="mu-top">
          <div
            className="cover"
            style={
              np.cover
                ? { backgroundImage: `url("${np.cover}")`, backgroundSize: "cover" }
                : { background: gradient }
            }
            aria-hidden="true"
          />
          <div className="mu-meta">
            <div className="mu-title" title={np.title}>{np.title || "—"}</div>
            <div className="mu-artist">
              {np.artist || "—"}
              {np.album ? ` — ${np.album}` : ""}
            </div>
            {np.app && <div className="mu-src">{np.app}</div>}
          </div>
        </div>
        <div
          className="mu-prog"
          onPointerDown={startSeek}
          role="slider"
          aria-label={lang === "en" ? "Track position" : "Позиция трека"}
          aria-valuenow={Math.round(percent)}
          aria-valuemin={0}
          aria-valuemax={100}
        >
          <div className="fill" style={{ width: `${percent}%` }} />
          <div className="dot" style={{ left: `${percent}%` }} />
        </div>
        <div className="mu-times">
          <span>{formatTime(shownPos)}</span>
          <span>{formatTime(np.duration)}</span>
        </div>
        <div className="mu-ctl">
          <button
            className={`mbtn side ${np.shuffle ? "active" : ""}`}
            onClick={() => api.mediaAction("shuffle")}
            title={t("shuffle")}
            aria-label={t("shuffle")}
            aria-pressed={np.shuffle}
          >
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
              <path d="M16 3.5l4 3.5-4 3.5M16 13.5l4 3.5-4 3.5M4 7h4.5c2 0 3 1 4.2 2.6M20 7h-3M4 17h4.5c2 0 3-1 4.2-2.6M20 17h-3" />
            </svg>
          </button>
          <button
            className="mbtn side"
            onClick={() => api.mediaAction("prev")}
            title={t("hotkeyPrev")}
            aria-label={t("hotkeyPrev")}
          >
            <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
              <path d="M6 5h2.4v14H6zM20 5v14L9.5 12z" />
            </svg>
          </button>
          <button
            className="mbtn main"
            onClick={() => api.mediaAction("play_pause")}
            title={t("hotkeyPlayPause")}
            aria-label={t("hotkeyPlayPause")}
          >
            <PlayIcon playing={np.playing} />
          </button>
          <button
            className="mbtn side"
            onClick={() => api.mediaAction("next")}
            title={t("hotkeyNext")}
            aria-label={t("hotkeyNext")}
          >
            <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
              <path d="M15.6 5H18v14h-2.4zM4 5l10.5 7L4 19z" />
            </svg>
          </button>
          <button
            className={`mbtn side ${np.repeat !== "off" ? "active" : ""}`}
            onClick={() => api.mediaAction("repeat")}
            title={`${t("repeat")}${np.repeat === "track" ? " (1)" : np.repeat === "all" ? " (↻)" : ""}`}
            aria-label={t("repeat")}
          >
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
              {np.repeat === "track" ? (
                <>
                  <path d="M17 2.5l3.5 3-3.5 3" />
                  <path d="M20.5 5.5H7A4.5 4.5 0 0 0 2.5 10v1M7 21.5l-3.5-3 3.5-3" />
                  <path d="M3.5 18.5H17a4.5 4.5 0 0 0 4.5-4.5v-1" />
                </>
              ) : (
                <>
                  <path d="M17 2.5l3.5 3-3.5 3" />
                  <path d="M20.5 5.5H7A4.5 4.5 0 0 0 2.5 10v2M7 21.5l-3.5-3 3.5-3" />
                  <path d="M3.5 18.5H17a4.5 4.5 0 0 0 4.5-4.5v-2" />
                </>
              )}
            </svg>
          </button>
        </div>
        {sessions.length > 1 && (
          <div className="mu-sessions" role="listbox" aria-label={t("sessions")}>
            {sessions.map((s) => (
              <button
                key={s.id}
                className={`sess ${s.id === np.id ? "cur" : ""}`}
                onClick={() => api.mediaSelect(s.id)}
                title={s.app}
              >
                <span className={`sdot ${s.playing ? "pl" : ""}`} />
                {s.app}
              </button>
            ))}
          </div>
        )}
      </>
    );
  };

  return <div className={`music ${className ?? ""}`}>{body(np)}</div>;
}
