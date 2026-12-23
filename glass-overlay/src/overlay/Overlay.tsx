import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { useSettings } from "../store/settings";
import { useUI } from "../store/ui";
import { api } from "../lib/api";
import { ActionRow, Icon, QuickGrid } from "./tiles";
import MusicPlayer from "./MusicPlayer";
import Sliders from "./Sliders";
import Notifications from "./Notifications";
import StatusStrip from "./StatusStrip";

const DAYS_RU = ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"];
const MONTHS_RU = [
  "января", "февраля", "марта", "апреля", "мая", "июня",
  "июля", "августа", "сентября", "октября", "ноября", "декабря",
];
const DAYS_EN = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS_EN = [
  "January", "February", "March", "April", "May", "June",
  "July", "August", "September", "October", "November", "December",
];

export default function Overlay() {
  const { settings, load, ready } = useSettings();
  const ui = useUI();
  const [revealed, setRevealed] = useState(false);
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [reduceMotion, setReduceMotion] = useState(false);
  const [now, setNow] = useState(new Date());

  // начальная загрузка + подписки
  useEffect(() => {
    load();
    useUI.getState().init();
    setRevealed(true); // окно уже показано rust-стороной, запускаем каскад
  }, [load]);

  // Esc — скрыть панель
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code === "Escape") api.overlayHide();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // часы шапки
  useEffect(() => {
    const iv = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(iv);
  }, []);

  // тема: авто по системе
  useEffect(() => {
    if (!settings) return;
    const apply = () => {
      if (settings.theme === "auto") {
        setTheme(
          window.matchMedia("(prefers-color-scheme: light)").matches
            ? "light"
            : "dark",
        );
      } else {
        setTheme(settings.theme);
      }
    };
    apply();
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [settings]);

  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    setReduceMotion(mq.matches);
    const on = () => setReduceMotion(mq.matches);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);

  // reduce transparency из ОС
  useEffect(() => {
    const apply = () => {
      document.documentElement.dataset.reduce = window.matchMedia(
        "(prefers-reduced-transparency: reduce)",
      ).matches
        ? "true"
        : "false";
    };
    apply();
    const mq = window.matchMedia("(prefers-reduced-transparency: reduce)");
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, []);

  const vars = useMemo(() => {
    if (!settings) return {};
    return {
      "--glass-blur": settings.blur > 0
        ? `blur(${settings.blur}px) saturate(190%) brightness(1.08)`
        : "none",
      "--glass-bg": `linear-gradient(135deg, rgba(255,255,255,${(0.22 * settings.transparency).toFixed(3)}), rgba(255,255,255,${(0.06 * settings.transparency).toFixed(3)}))`,
      "--radius": `${settings.radius}px`,
      "--accent": settings.accent,
      "--grain": `${settings.grain}`,
    } as CSSProperties;
  }, [settings]);

  if (!ready || !settings) return null;

  const lang = settings.language;
  const days = lang === "en" ? DAYS_EN : DAYS_RU;
  const months = lang === "en" ? MONTHS_EN : MONTHS_RU;
  const time = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
  const date = `${days[now.getDay()]}, ${now.getDate()} ${months[now.getMonth()]}`;

  const panelClass = revealed ? "panel panel-show" : "panel panel-hidden";
  const delayClass = (i: number) => `tile-delay-${Math.min(i, 6)}`;

  return (
    <div
      className={`overlay-root pos-${settings.position}`}
      data-theme={theme}
      style={vars}
    >
      <div
        className={`screen-mask ${settings.screen_mask ? "on" : ""}`}
        onClick={() => api.overlayHide()}
        aria-hidden="true"
      />
      <div
        className={reduceMotion ? "panel" : panelClass}
        role="dialog"
        aria-label="Glass Overlay"
      >
        {/* Шапка: дата/время слева, настройки справа */}
        <header className={`ov-head ${revealed ? `tile-show ${delayClass(0)}` : ""}`}>
          <div className="ov-dt">
            <span className="ov-time">{time}</span>
            <span className="ov-date">{date}</span>
          </div>
          <button
            className="ov-gear"
            onClick={() => api.openSettings()}
            title={settings.language === "en" ? "Settings" : "Настройки"}
            aria-label={settings.language === "en" ? "Settings" : "Настройки"}
          >
            {Icon.gear}
          </button>
        </header>

        <div className="ov-cols">
          {/* Левая колонка: быстрые настройки + медиа */}
          <div className="ov-left">
            <QuickGrid className={revealed ? `tile-show ${delayClass(1)}` : ""} />
            <Sliders className={revealed ? `tile-show ${delayClass(2)}` : ""} />
            <ActionRow className={revealed ? `tile-show ${delayClass(3)}` : ""} />
            <MusicPlayer className={revealed ? `tile-show ${delayClass(4)}` : ""} />
          </div>

          {/* Правая колонка: центр уведомлений + состояние системы */}
          <div className="ov-right">
            <Notifications className={revealed ? `tile-show ${delayClass(3)}` : ""} />
            <StatusStrip className={revealed ? `tile-show ${delayClass(5)}` : ""} />
          </div>
        </div>
      </div>
    </div>
  );
}
