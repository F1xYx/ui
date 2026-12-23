import { useSettings } from "../store/settings";
import { useUI } from "../store/ui";

/** Компактная строка состояния: батарея / CPU / RAM — данные реальной системы. */
export default function StatusStrip({ className }: { className?: string }) {
  const t = useSettings((s) => s.t);
  const settings = useSettings((s) => s.settings);
  const lang = settings?.language ?? "ru";
  const stats = useUI((s) => s.stats);

  const battery = stats?.battery;
  const cpu = Math.round(stats?.cpu ?? 0);
  const gb = (n: number) =>
    lang === "en"
      ? `${Math.round(n / 1024 ** 3)} GB`
      : `${Math.round(n / 1024 ** 3)} ГБ`;

  return (
    <div className={`status ${className ?? ""}`}>
      <div className="st-chip">
        {battery != null ? (
          <>
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7">
              <rect x="2.5" y="8" width="16" height="8" rx="2.2" />
              <path d="M21 10.5v3" strokeLinecap="round" />
              <rect
                x="4.5"
                y="10"
                width={Math.max(1, 12 * Math.min(1, battery))}
                height="4"
                rx="1"
                fill="currentColor"
                stroke="none"
                opacity={stats?.charging ? 0.55 : 1}
              />
              {stats?.charging && (
                <path d="M10.6 8.4 8.6 12h2.2l-1 3 3.4-4h-2.2z" fill="currentColor" stroke="none" />
              )}
            </svg>
          </>
        ) : (
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7">
            <rect x="4" y="4" width="16" height="16" rx="3" />
            <path d="M9 13.5c.6 1 1.8 1.6 3 1.6 1.6 0 3-.9 3-2.2 0-2.8-6-1.6-6-4.4C9 6.6 10.4 5.8 12 5.8c1.2 0 2.4.6 3 1.6" strokeLinecap="round" />
          </svg>
        )}
        <span>
          {battery != null
            ? `${Math.round(battery * 100)}%${stats?.charging ? " ⚡" : ""}`
            : t("batteryPc")}
        </span>
      </div>
      <div className="st-chip">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round">
          <rect x="6" y="6" width="12" height="12" rx="2" />
          <path d="M9.5 2.8v3M14.5 2.8v3M9.5 18.2v3M14.5 18.2v3M2.8 9.5h3M2.8 14.5h3M18.2 9.5h3M18.2 14.5h3" />
        </svg>
        <span>{t("cpu")} {cpu}%</span>
      </div>
      <div className="st-chip">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round">
          <path d="M5 4.5h6v15H5zM13 4.5h6v15h-6z" />
        </svg>
        <span>
          {stats ? gb(stats.ram_used) : t("ram")}
        </span>
      </div>
    </div>
  );
}
