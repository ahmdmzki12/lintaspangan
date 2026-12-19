import { AlertTriangle, Cloud, CloudRain, CloudSun, Sun } from "lucide-react";
import type { DynamicWaypoint, DynamicWeatherKind } from "./routeEngine";

interface Props {
  waypoints: DynamicWaypoint[];
  dayTabs: { key: string; label: string }[];
  activeDay: string;
  onChangeDay: (dayKey: string) => void;
  selectedWaypointId: string;
  onSelectWaypoint: (id: string) => void;
  alertTitle: string;
  alertDesc: string;
  hasBmkgLive: boolean;
  labels: {
    forecastTitle: string;
    forecastSubtitle: string;
    waypointsHeader: string;
    localTimeHeader: string;
    percentCaption: string;
  };
}

function WeatherGlyph({ kind }: { kind: DynamicWeatherKind }) {
  switch (kind) {
    case "sun":
      return <Sun className="h-4 w-4 text-amber-400" aria-hidden="true" />;
    case "rain":
      return <CloudRain className="h-4 w-4 text-[var(--accent)]" aria-hidden="true" />;
    case "cloud-green":
      return <CloudSun className="h-4 w-4 text-emerald-400" aria-hidden="true" />;
    default:
      return <Cloud className="h-4 w-4 text-white/75" aria-hidden="true" />;
  }
}

function rainColor(kind: DynamicWeatherKind): string {
  if (kind === "sun") return "text-amber-400";
  if (kind === "cloud-green") return "text-emerald-400";
  return "text-[var(--accent)]";
}

export default function ForecastPanel({
  waypoints,
  dayTabs,
  activeDay,
  onChangeDay,
  selectedWaypointId,
  onSelectWaypoint,
  alertTitle,
  alertDesc,
  hasBmkgLive,
  labels,
}: Props) {
  const visibleWaypoints =
    activeDay === "all" ? waypoints : waypoints.filter((w) => w.dayKey === activeDay);

  return (
    <aside
      id="prakiraan-cuaca"
      className="glass glass-spec flex w-full shrink-0 flex-col gap-4 p-5 lg:w-[376px]"
      aria-label={labels.forecastTitle}
    >
      <div className="flex w-full items-center gap-3">
        <CloudSun className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
        <div className="flex flex-col gap-0.5">
          <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
            {labels.forecastTitle}
          </h2>
          <p className="text-xs text-[var(--text-secondary)]">{labels.forecastSubtitle}</p>
        </div>
      </div>

      <div
        role="tablist"
        aria-label={labels.forecastTitle}
        className="glass-pill flex w-full items-center gap-1 p-1"
      >
        {dayTabs.map((tab) => {
          const isActive = activeDay === tab.key;
          return (
            <button
              key={tab.key}
              type="button"
              role="tab"
              aria-selected={isActive}
              onClick={() => onChangeDay(tab.key)}
              className={
                isActive
                  ? "flex min-w-px flex-1 items-center justify-center rounded-full bg-white/15 px-2 py-1.5 text-xs font-semibold text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25)] transition-colors"
                  : "flex min-w-px flex-1 items-center justify-center rounded-full px-2 py-1.5 text-xs font-medium text-white/60 transition-colors hover:bg-white/5 hover:text-white"
              }
            >
              {tab.label}
            </button>
          );
        })}
      </div>

      <div className="flex w-full items-center justify-between text-[var(--text-muted)]">
        <span className="font-mono-num text-[11px] tracking-[0.08em]">
          {labels.waypointsHeader}
        </span>
        <span className="font-mono-num text-[10px] tracking-[0.06em]">
          {labels.localTimeHeader}
        </span>
      </div>

      <div className="flex w-full flex-col gap-2">
        {visibleWaypoints.map((wp) => {
          const selected = wp.id === selectedWaypointId;
          return (
            <button
              key={wp.id}
              type="button"
              onClick={() => onSelectWaypoint(wp.id)}
              className={`glass-inset flex w-full items-center gap-3 p-3 text-left transition-colors ${
                selected ? "border-[var(--accent)]/50 bg-white/[0.08]" : "hover:bg-white/[0.04]"
              }`}
            >
              <WeatherGlyph kind={wp.kind} />
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <p className="truncate text-sm font-semibold text-[#f5f5f7]">{wp.name}</p>
                <p className="truncate text-xs text-[var(--text-secondary)]">{wp.conditionText}</p>
              </div>
              <div className="flex shrink-0 flex-col items-end gap-0.5">
                <span className="font-mono-num text-sm font-bold text-[#f5f5f7]">
                  {wp.tempC !== null ? `${wp.tempC}°` : "—"}
                </span>
                <span className={`font-mono-num text-[11px] font-semibold ${rainColor(wp.kind)}`}>
                  {wp.rainPct !== null ? `${wp.rainPct}%` : "—"}
                </span>
              </div>
            </button>
          );
        })}
      </div>

      <div className="glass-inset flex w-full items-start gap-2.5 border-amber-400/25 p-3">
        <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" aria-hidden="true" />
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <p className="text-xs font-semibold text-amber-300">{alertTitle}</p>
          <p className="text-[11px] leading-relaxed text-[var(--text-secondary)]">{alertDesc}</p>
        </div>
      </div>

      <div className="flex w-full items-center justify-between text-[11px] text-[var(--text-muted)]">
        <span>{labels.percentCaption}</span>
        <span className="font-mono-num font-semibold text-white/75">
          {hasBmkgLive ? "BMKG · LIVE" : "BMKG · OFFLINE"}
        </span>
      </div>
    </aside>
  );
}
