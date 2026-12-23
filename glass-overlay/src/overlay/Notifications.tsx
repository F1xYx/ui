import { useRef } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { api, appHue, timeAgo, type NotifItem } from "../lib/api";
import { useSettings } from "../store/settings";
import { useUI } from "../store/ui";

export default function Notifications({ className }: { className?: string }) {
  const t = useSettings((s) => s.t);
  const settings = useSettings((s) => s.settings);
  const lang = settings?.language ?? "ru";
  const ui = useUI();
  const list = ui.notifs;

  const dismiss = (id: string) => api.notificationsDismiss(id);

  const swipe = (item: NotifItem) => {
    return {
      onPointerDown: (e: ReactPointerEvent<HTMLDivElement>) => {
        const el = e.currentTarget;
        const startX = e.clientX;
        let dx = 0;
        const move = (ev: PointerEvent) => {
          dx = ev.clientX - startX;
          if (dx < 0) el.style.transform = `translateX(${dx}px)`;
        };
        const up = () => {
          window.removeEventListener("pointermove", move);
          window.removeEventListener("pointerup", up);
          el.style.transform = "";
          if (dx < -70) {
            el.classList.add("swipe-out");
            window.setTimeout(() => dismiss(item.id), 200);
          }
        };
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
      },
    };
  };

  return (
    <div className={`notifs ${className ?? ""}`}>
      <div className="nf-head">
        <b>
          {t("notifications")}
          {list.length > 0 && <span className="nf-count">{list.length}</span>}
        </b>
        {list.length > 0 && (
          <button className="nf-clear" onClick={() => api.notificationsClear()}>
            {t("clearAll")}
          </button>
        )}
      </div>
      {!ui.notifSupported && <div className="nf-empty">{t("notifUnsupported")}</div>}
      {ui.notifSupported && list.length === 0 && (
        <div className="nf-empty">
          <svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" opacity="0.5" style={{ marginBottom: 4 }}>
            <path d="M6.4 9.5a5.6 5.6 0 0 1 11.2 0c0 4.2 1.4 5.6 1.4 5.6H5s1.4-1.4 1.4-5.6" />
            <path d="M10.2 18.3a2 2 0 0 0 3.6 0" />
          </svg>
          <span>{ui.dnd ? t("dndOnEmpty") : t("notifEmpty")}</span>
        </div>
      )}
      <div className="nf-list">
        {list.map((n) => {
          const hue = appHue(n.app || "?");
          return (
            <div key={n.id} className="nf" {...swipe(n)}>
              <div
                className="ava"
                style={{
                  background: `linear-gradient(135deg, hsl(${hue} 62% 52%), hsl(${(hue + 40) % 360} 62% 42%))`,
                }}
                aria-hidden="true"
              >
                {(n.app || "?").slice(0, 1).toUpperCase()}
              </div>
              <div className="txt">
                <div className="t1">
                  <span className="t1-title">{n.title || n.app || "—"}</span>
                  <span className="t1-time">{timeAgo(n.ts, lang)}</span>
                </div>
                {n.body && <div className="t2">{n.body}</div>}
              </div>
              <button
                className="x"
                onClick={() => dismiss(n.id)}
                title={t("clear")}
                aria-label={t("clear")}
              >
                <svg width="10" height="10" viewBox="0 0 12 12" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round">
                  <path d="M2 2l8 8M10 2l-8 8" />
                </svg>
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
