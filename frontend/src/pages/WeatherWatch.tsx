import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Cloud, CloudRain, Flag, Ship } from "lucide-react";
import { useAgentRunStream } from "../api/agent";
import { parseBmkgQuake } from "../api/bmkg";
import { postJson } from "../api/client";
import { useBmkgQuake, useShipmentDetail } from "../api/queries";
import type { ApprovalOutcome, RescueOption } from "../api/w3";
import AgentTracePanel from "../components/dashboard/AgentTracePanel";
import { COPY, type LangCode } from "../components/dashboard/dashboardData";
import LintasSelect from "../components/dashboard/LintasSelect";
import LintasTopNav from "../components/dashboard/LintasTopNav";
import InvoicePanel from "../components/dashboard/InvoicePanel";
import RouteWeatherMap from "../components/dashboard/RouteWeatherMap";
import { useActiveCorridor } from "../components/dashboard/useActiveCorridor";
import { useRoutePlanStore } from "../stores/useRoutePlanStore";

function fmtRp(val: string | number): string {
  return `Rp ${Math.round(Number(val) || 0).toLocaleString("id-ID")}`;
}

function statusPill(status: string | undefined, isEn: boolean) {
  switch (status) {
    case "DIVERTED":
      return {
        label: isEn ? "DIVERTED" : "DIALIHKAN",
        dot: "bg-[var(--accent)]",
      };
    case "AT_RISK":
      return {
        label: isEn ? "AT RISK" : "RISIKO TERDETEKSI",
        dot: "bg-amber-400",
      };
    case "SALVAGED":
      return {
        label: isEn ? "SALVAGED" : "TERSALVAGE",
        dot: "bg-emerald-400",
      };
    case "DELIVERED":
      return {
        label: isEn ? "DELIVERED" : "SUDAH SAMPAI",
        dot: "bg-emerald-400",
      };
    case "PLANNED":
      return {
        label: isEn ? "PLANNED" : "TERJADWAL",
        dot: "bg-white/50",
      };
    case undefined:
    case "":
      return {
        label: isEn ? "ROUTE PREVIEW" : "PRATINJAU RUTE",
        dot: "bg-white/45",
      };
    default:
      return {
        label: isEn ? "IN TRANSIT" : "DALAM PERJALANAN",
        dot: "bg-emerald-400",
      };
  }
}

function optionTitle(opt: RescueOption, destCity: string, isEn: boolean): string {
  const target = opt.dest_city || destCity;
  switch (opt.kind) {
    case "REROUTE_PORT":
      return isEn ? `Divert vessel to ${target}` : `Alihkan kapal ke ${target}`;
    case "REROAD_LAND":
      return isEn ? `Divert via land to ${target}` : `Alihkan jalur darat ke ${target}`;
    case "SPOT_SALE":
      return isEn
        ? `Spot sale: ${opt.buyer_name ?? target}`
        : `Jual cepat: ${opt.buyer_name ?? target}`;
    default:
      return isEn ? `Keep course to ${target}` : `Tetap lanjut ke ${target}`;
  }
}

export default function WeatherWatch() {
  const queryClient = useQueryClient();
  const [lang, setLang] = useState<LangCode>("ID");
  const [weatherActive, setWeatherActive] = useState(true);
  const [selectedWaypointId, setSelectedWaypointId] = useState("corridor-2");
  const [previewOptionId, setPreviewOptionId] = useState<string | null>(null);
  const [scanRunId, setScanRunId] = useState<string | null>(null);
  const [scanning, setScanning] = useState(false);
  const [arriving, setArriving] = useState(false);
  const [issuingInvoice, setIssuingInvoice] = useState(false);
  const [approvingId, setApprovingId] = useState<string | null>(null);
  const [actionMsg, setActionMsg] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const { setActiveShipmentId } = useRoutePlanStore();

  const {
    liveShipments,
    activeLiveShipment,
    originHub,
    destHub,
    vehicle,
    transportPlan,
    routeGeoCoords,
    refCode,
    snapshot,
    weatherModel,
    timingSummary,
  } = useActiveCorridor({ preferLiveShipment: true });

  const detailQuery = useShipmentDetail(activeLiveShipment?.id ?? null);
  const quakeQuery = useBmkgQuake();
  const scanStream = useAgentRunStream(scanRunId);

  const detail = detailQuery.data ?? null;
  const liveWeather = detail?.weather ?? activeLiveShipment?.weather ?? null;
  const quakeAlert = useMemo(() => parseBmkgQuake(quakeQuery.data?.gempa), [quakeQuery.data]);

  useEffect(() => {
    if (!scanRunId) return;
    if (
      scanStream.state === "AWAITING_HUMAN_APPROVAL" ||
      scanStream.state === "SETTLED" ||
      scanStream.state === "FAILED"
    ) {
      queryClient.invalidateQueries({ queryKey: ["shipments"] });
      if (activeLiveShipment?.id) {
        queryClient.invalidateQueries({ queryKey: ["shipment", activeLiveShipment.id] });
      }
      setScanning(false);
    }
  }, [scanRunId, scanStream.state, activeLiveShipment?.id, queryClient]);

  useEffect(() => {
    setPreviewOptionId(null);
    setScanRunId(null);
  }, [activeLiveShipment?.id]);

  const previewOption = useMemo(
    () => detail?.options?.find((o) => o.id === previewOptionId) ?? null,
    [detail?.options, previewOptionId]
  );

  const selectedWaypoint = useMemo(() => {
    return (
      weatherModel.waypoints.find((w) => w.id === selectedWaypointId) ??
      weatherModel.waypoints[2] ??
      weatherModel.waypoints[0]
    );
  }, [weatherModel.waypoints, selectedWaypointId]);

  const labels = COPY[lang];
  const isEn = lang === "EN";
  const codeOnly = refCode.replace(/^ID\s+/i, "");
  const badge = statusPill(detail?.status ?? activeLiveShipment?.status, isEn);

  const timelineSteps = useMemo(() => {
    const progress = timingSummary.progressPct;
    return weatherModel.waypoints.map((wp, idx) => {
      const threshold = idx === 0 ? 0 : idx === 1 ? 35 : idx === 2 ? 70 : 100;
      const passed = progress > threshold || idx === 0;
      const isNext = idx === 2 || (!passed && idx === 1);

      let kind: "check" | "rain" | "flag" = "flag";
      let statusLabel = isEn ? "Est. arrival" : "Estimasi tiba";
      let statusColor = "text-[var(--text-secondary)]";

      if (idx === 0) {
        kind = "check";
        statusLabel = isEn ? "Departed" : "Berangkat";
        statusColor = "text-emerald-400";
      } else if (idx === 1 && passed) {
        kind = "check";
        statusLabel = isEn ? "Passed" : "Terlewati";
        statusColor = "text-emerald-400";
      } else if (idx < weatherModel.waypoints.length - 1) {
        kind = "rain";
        statusLabel = isEn ? "Next waypoint" : "Titik berikutnya";
        statusColor = "text-[var(--accent)]";
      }

      if (isNext && idx === 1 && !passed) {
        kind = "rain";
        statusLabel = isEn ? "En route" : "Dalam lintasan";
        statusColor = "text-[var(--accent)]";
      }

      return {
        id: wp.id,
        name: wp.name,
        time: `${wp.dayLabel} · ${wp.timeText}`,
        statusLabel,
        statusColor,
        kind,
      };
    });
  }, [weatherModel.waypoints, timingSummary.progressPct, isEn]);

  const upcomingWaypoints = weatherModel.waypoints.slice(-2);
  const highestRiskWp = useMemo(
    () =>
      [...weatherModel.waypoints].sort(
        (a, b) => (b.rainPct ?? -1) - (a.rainPct ?? -1)
      )[0],
    [weatherModel.waypoints]
  );
  const hasLiveShipment = Boolean(activeLiveShipment);
  const progressDisplay = hasLiveShipment
    ? Math.max(0, Math.min(100, Math.round(timingSummary.progressPct)))
    : 0;

  const triggerScan = async () => {
    if (!activeLiveShipment?.id) return;
    setScanning(true);
    setActionError(null);
    setActionMsg(null);
    try {
      const res = await postJson<{ shipment_id: string; run_id: string | null; queued: boolean }>(
        `/api/shipments/${activeLiveShipment.id}/scan`
      );
      if (res.run_id) {
        setScanRunId(res.run_id);
        setActionMsg(
          isEn
            ? "Scanning route hazards, BMKG warnings, and diversion ports…"
            : "Memindai risiko laut, peringatan BMKG, dan pelabuhan pengalihan…"
        );
        window.setTimeout(() => {
          detailQuery.refetch();
          queryClient.invalidateQueries({ queryKey: ["shipments"] });
        }, 1800);
      } else {
        setScanning(false);
        setActionMsg(
          isEn
            ? "Shipment is already settled or terminal."
            : "Pengiriman sudah selesai dan tidak memerlukan pemindaian ulang."
        );
      }
    } catch (err) {
      setScanning(false);
      setActionError(err instanceof Error ? err.message : "Gagal memindai risiko pengiriman.");
    }
  };

  const applyDiversionOption = async (opt: RescueOption) => {
    if (!opt.approval_id) return;
    setApprovingId(opt.id);
    setActionError(null);
    setActionMsg(null);
    try {
      const endpoint = opt.recommended
        ? `/api/approvals/${opt.approval_id}/approve`
        : `/api/approvals/${opt.approval_id}/adjust`;
      const outcome = await postJson<ApprovalOutcome>(endpoint, {
        option_id: opt.id,
        decided_by: "operator",
      });
      setPreviewOptionId(null);
      setActionMsg(
        isEn
          ? `Decision saved (${outcome.status}). Route, contract & invoice${outcome.order_id ? ` (${outcome.order_id})` : ""} updated.`
          : `Keputusan diterapkan (${outcome.status}). Rute, kontrak & invoice${outcome.order_id ? ` (${outcome.order_id})` : ""} diperbarui.`
      );
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["shipments"] }),
        queryClient.invalidateQueries({ queryKey: ["shipment", activeLiveShipment?.id] }),
        queryClient.invalidateQueries({ queryKey: ["payments"] }),
      ]);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : "Gagal menerapkan pengalihan.");
    } finally {
      setApprovingId(null);
    }
  };

  const markArrived = async () => {
    if (!activeLiveShipment?.id) return;
    setArriving(true);
    setActionError(null);
    setActionMsg(null);
    try {
      const res = await postJson<{
        shipment_id: string;
        status: string;
        invoice?: { order_id?: string; amount_idr?: string };
      }>(`/api/shipments/${activeLiveShipment.id}/arrive`);
      setActionMsg(
        isEn
          ? `Shipment marked DELIVERED. Final settlement invoice ${res.invoice?.order_id ?? ""} issued.`
          : `Muatan ditandai sudah sampai. Invoice pelunasan ${res.invoice?.order_id ?? ""} diterbitkan.`
      );
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["shipments"] }),
        queryClient.invalidateQueries({ queryKey: ["shipment", activeLiveShipment.id] }),
        queryClient.invalidateQueries({ queryKey: ["payments"] }),
      ]);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : "Gagal menandai pengiriman tiba.");
    } finally {
      setArriving(false);
    }
  };

  const issueShipmentInvoice = async () => {
    if (!activeLiveShipment?.id) return;
    setIssuingInvoice(true);
    setActionError(null);
    try {
      await postJson(`/api/shipments/${activeLiveShipment.id}/invoice`);
      await queryClient.invalidateQueries({ queryKey: ["shipment", activeLiveShipment.id] });
    } catch (err) {
      setActionError(err instanceof Error ? err.message : "Gagal menerbitkan invoice.");
    } finally {
      setIssuingInvoice(false);
    }
  };

  const pendingApproval = detail?.options?.some((o) => o.approval_status === "PENDING") ?? false;

  return (
    <div className="min-h-screen w-full text-[#f5f5f7]">
      <LintasTopNav activeTab="cuaca" lang={lang} onChangeLang={setLang} />

      <main className="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 pb-10 pt-24 md:px-8">
        <section className="flex flex-col justify-between gap-4 lg:flex-row lg:items-end">
          <div className="flex flex-col items-start gap-2">
            <span className="inline-flex items-center gap-2 rounded-full bg-white/[0.08] px-3 py-1 text-xs text-white/85">
              <span className={`h-1.5 w-1.5 rounded-full ${badge.dot}`} />
              <span className="font-mono-num">{`${badge.label} · ${codeOnly}`}</span>
            </span>
            <h1 className="text-3xl font-semibold leading-[1.08] tracking-[-0.03em] text-[#f5f5f7] sm:text-4xl lg:text-5xl">
              {isEn ? "Monitor route weather." : "Pantau cuaca rute."}
            </h1>
            <p className="max-w-2xl text-base leading-relaxed text-[var(--text-secondary)]">
              {isEn
                ? "Track sea hazards, BMKG earthquake/weather warnings, and port diversion options."
                : "Pantau cuaca, potensi bencana laut BMKG, dan opsi pemindahan tujuan pengiriman."}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2.5 self-start lg:self-auto">
            {liveShipments.length > 0 && (
              <LintasSelect
                compact
                align="right"
                ariaLabel={isEn ? "Select active shipment" : "Pilih pengiriman aktif"}
                value={activeLiveShipment?.id ?? liveShipments[0].id}
                onChange={(id) => setActiveShipmentId(id)}
                options={liveShipments.map((s) => ({
                  value: s.id,
                  label: `${s.origin_city} → ${s.dest_city}`,
                  badge: s.ref_code,
                  sublabel: `${Math.round(Number(s.qty_kg) || 0).toLocaleString("id-ID")} kg · ${s.status}`,
                }))}
                searchPlaceholder={isEn ? "Search shipment…" : "Cari kiriman…"}
                className="min-w-[240px]"
                menuClassName="w-[310px]"
              />
            )}

            <div className="inline-flex items-center gap-2 rounded-full bg-white/[0.08] px-3.5 py-2 text-xs text-white/85">
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  weatherModel.hasBmkgLive ? "bg-emerald-400" : "bg-[var(--accent)]"
                }`}
              />
              <span className="font-mono-num">
                {weatherModel.hasBmkgLive
                  ? `BMKG LIVE · ${timingSummary.dateRangeLabel.toUpperCase()}`
                  : timingSummary.dateRangeLabel.toUpperCase()}
              </span>
            </div>
          </div>
        </section>

        <div className="flex w-full flex-col items-start gap-5 lg:flex-row">
          <div className="flex min-w-0 flex-1 flex-col gap-5">
            <RouteWeatherMap
              variant={hasLiveShipment ? "ship-tracking" : "dashboard"}
              origin={originHub}
              dest={destHub}
              vehicle={vehicle}
              legs={transportPlan.legs}
              routeGeoCoords={routeGeoCoords}
              divertPreviewCoords={previewOption?.route_geojson?.coordinates ?? null}
              quakeAlert={quakeAlert}
              routeSubtitle={`${originHub.city} → ${destHub.city} · ${isEn ? transportPlan.summaryEn : transportPlan.summaryId}${hasLiveShipment ? ` (${codeOnly})` : ""}`}
              waypoints={weatherModel.waypoints}
              selectedWaypoint={selectedWaypoint}
              onSelectWaypoint={setSelectedWaypointId}
              weatherActive={weatherActive}
              onToggleWeather={() => setWeatherActive((v) => !v)}
              shipProgress={hasLiveShipment ? progressDisplay / 100 : undefined}
              labels={{
                mapTitle: hasLiveShipment
                  ? isEn
                    ? "Vessel position & weather"
                    : "Posisi kapal dan cuaca"
                  : isEn
                    ? "Corridor weather preview"
                    : "Pratinjau cuaca koridor",
                weatherActive: isEn ? "WEATHER LAYER ACTIVE" : "LAPISAN CUACA AKTIF",
                weatherInactive: isEn ? "WEATHER LAYER HIDDEN" : "LAPISAN CUACA NONAKTIF",
                nationalMap: labels.nationalMap,
                legendRoute: hasLiveShipment
                  ? isEn
                    ? "Vessel position"
                    : "Posisi kapal"
                  : isEn
                    ? "Planned route"
                    : "Jalur rencana",
                legendRainPotential: labels.legendRainPotential,
                legendModerateRain: labels.legendModerateRain,
                baseMapCredit: labels.baseMapCredit,
                shipPositionLabel: transportPlan.isLandOnly
                  ? isEn
                    ? "TRUCK POSITION"
                    : "POSISI TRUK"
                  : transportPlan.isMultimodal
                    ? isEn
                      ? "MULTIMODAL FLEET"
                      : "POSISI ARMADA"
                    : isEn
                      ? "VESSEL POSITION"
                      : "POSISI KAPAL",
              }}
            />

            <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
              <div className="flex w-full items-center justify-between gap-2">
                <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                  {isEn ? "Voyage timeline" : "Linimasa pelayaran"}
                </h2>
                <span className="font-mono-num text-[11px] tracking-[0.08em] text-[var(--text-muted)]">
                  {labels.localTimeHeader}
                </span>
              </div>

              <div className="grid w-full grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-4">
                {timelineSteps.map((step) => {
                  const isSelected = selectedWaypoint.id === step.id;
                  return (
                    <button
                      key={step.id}
                      type="button"
                      onClick={() => setSelectedWaypointId(step.id)}
                      className={`glass-inset flex flex-col items-start gap-1.5 p-3 text-left transition-colors ${
                        isSelected
                          ? "border-[var(--accent)]/50 bg-white/[0.08]"
                          : "hover:bg-white/[0.04]"
                      }`}
                    >
                      <div className="flex items-center gap-2">
                        {step.kind === "check" ? (
                          <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" aria-hidden="true" />
                        ) : step.kind === "rain" ? (
                          <CloudRain className="h-4 w-4 shrink-0 text-[var(--accent)]" aria-hidden="true" />
                        ) : (
                          <Flag className="h-4 w-4 shrink-0 text-white/60" aria-hidden="true" />
                        )}
                        <span className="truncate text-xs font-semibold text-[#f5f5f7]">
                          {step.name}
                        </span>
                      </div>
                      <span className="font-mono-num text-[11px] text-[var(--text-secondary)]">
                        {step.time}
                      </span>
                      <span className={`text-[11px] font-medium ${step.statusColor}`}>
                        {step.statusLabel}
                      </span>
                    </button>
                  );
                })}
              </div>
            </section>

            {/* Rescue / Destination Diversion Panel */}
            <section className="glass glass-spec flex w-full flex-col gap-3.5 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                    {isEn ? "Hazard scan & destination diversion" : "Deteksi bencana & opsi pindah tujuan"}
                  </h2>
                  <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    {activeLiveShipment
                      ? isEn
                        ? `Connected to ${activeLiveShipment.ref_code} (Watchdog + BMKG + Open-Meteo).`
                        : `Terhubung langsung ke ${activeLiveShipment.ref_code} (Watchdog + BMKG + Open-Meteo).`
                      : isEn
                        ? "Record a departure first to activate automated hazard scans & port diversion."
                        : "Catat atau setujui pengiriman terlebih dahulu untuk mengaktifkan pemindaian risiko & pindah tujuan."}
                  </p>
                </div>

                {activeLiveShipment && (
                  <div className="flex flex-wrap items-center gap-2">
                    {!["DELIVERED", "SALVAGED", "LOST"].includes(
                      detail?.status ?? activeLiveShipment.status
                    ) && (
                      <button
                        type="button"
                        disabled={arriving}
                        onClick={markArrived}
                        className="glass-pill glass-interactive border-emerald-400/40 px-4 py-2 text-xs font-semibold text-emerald-300 disabled:opacity-50"
                      >
                        {arriving
                          ? isEn
                            ? "Settling…"
                            : "Memproses…"
                          : isEn
                            ? "Mark arrived & issue invoice"
                            : "Tandai sampai & buat invoice"}
                      </button>
                    )}
                    <button
                      type="button"
                      disabled={scanning}
                      onClick={triggerScan}
                      className="rounded-full bg-white px-4 py-2 text-xs font-semibold text-black transition-colors hover:bg-white/90 disabled:opacity-50"
                    >
                      {scanning
                        ? isEn
                          ? "Scanning…"
                          : "Memindai risiko…"
                        : isEn
                          ? "Scan hazards & alternatives"
                          : "Pindai risiko & opsi pindah tujuan"}
                    </button>
                  </div>
                )}
              </div>

              {actionMsg && (
                <div className="glass-inset flex flex-wrap items-center justify-between gap-2 border-emerald-400/35 px-3.5 py-2.5 text-xs font-medium text-emerald-300">
                  <span>{actionMsg}</span>
                  <Link to="/invoice" className="shrink-0 font-semibold underline">
                    {isEn ? "Open Invoices →" : "Buka Invoice →"}
                  </Link>
                </div>
              )}
              {actionError && (
                <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2.5 text-xs font-medium text-[var(--status-error)]">
                  {actionError}
                </p>
              )}

              {scanRunId && (
                <AgentTracePanel
                  title={isEn ? "Rescue Agent Trace (Mode 2)" : "Jejak Agen Penyelamatan (Mode 2)"}
                  state={scanStream.state ?? "STARTING"}
                  connected={scanStream.connected}
                  events={scanStream.events}
                  modeLabel="IN_TRANSIT_RESCUE"
                />
              )}

              {detail?.options && detail.options.length > 0 && (
                <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                  {detail.options.map((opt) => {
                    const isPreview = previewOptionId === opt.id;
                    const isDecided = opt.approval_status && opt.approval_status !== "PENDING";
                    const canApprove = Boolean(opt.approval_id) && !isDecided;
                    return (
                      <div
                        key={opt.id}
                        className={`glass-inset flex flex-col justify-between gap-3 p-4 ${
                          opt.recommended ? "border-[var(--accent)]/45 bg-white/[0.06]" : ""
                        }`}
                      >
                        <div className="flex flex-col gap-1.5">
                          <div className="flex items-start justify-between gap-2">
                            <div>
                              <span className="font-mono-num text-[10px] font-bold uppercase tracking-[0.06em] text-[var(--accent)]">
                                {opt.kind}
                                {opt.recommended ? " · REKOMENDASI" : ""}
                              </span>
                              <h3 className="mt-0.5 text-sm font-semibold text-[#f5f5f7]">
                                {optionTitle(opt, destHub.city, isEn)}
                              </h3>
                            </div>
                            <span className="font-mono-num shrink-0 rounded-full bg-white/[0.08] px-2.5 py-0.5 text-[11px] font-semibold text-emerald-300">
                              {fmtRp(opt.salvage_value_idr)}
                            </span>
                          </div>

                          <div className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-[var(--text-secondary)]">
                            <span>
                              {isEn ? "Salvage gain:" : "Selisih hasil:"}{" "}
                              <strong className="font-mono-num text-[#f5f5f7]">
                                {fmtRp(opt.salvage_gain_idr)}
                              </strong>
                            </span>
                            <span>
                              {isEn ? "Shelf left:" : "Sisa simpan:"}{" "}
                              <strong className="font-mono-num text-[#f5f5f7]">
                                {Math.round(Number(opt.remaining_hours_on_arrival) || 0)} jam
                              </strong>
                            </span>
                            <span>
                              {isEn ? "Quality:" : "Kualitas:"}{" "}
                              <strong className="font-mono-num text-[#f5f5f7]">
                                {Math.round((Number(opt.quality_factor) || 0) * 100)}%
                              </strong>
                            </span>
                          </div>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                          {opt.route_geojson?.coordinates && (
                            <button
                              type="button"
                              onClick={() => setPreviewOptionId(isPreview ? null : opt.id)}
                              className={`glass-pill glass-interactive px-3 py-1.5 text-xs font-medium ${
                                isPreview ? "border-amber-400/60 text-amber-300" : "text-white"
                              }`}
                            >
                              {isPreview
                                ? isEn
                                  ? "Hide preview"
                                  : "Tutup pratinjau"
                                : isEn
                                  ? "Preview on map"
                                  : "Pratinjau rute"}
                            </button>
                          )}

                          {canApprove && (
                            <button
                              type="button"
                              disabled={approvingId !== null}
                              onClick={() => applyDiversionOption(opt)}
                              className="rounded-full bg-white px-3.5 py-1.5 text-xs font-semibold text-black transition-colors hover:bg-white/90 disabled:opacity-50"
                            >
                              {approvingId === opt.id
                                ? isEn
                                  ? "Applying…"
                                  : "Menerapkan…"
                                : opt.kind === "KEEP_COURSE"
                                  ? isEn
                                    ? "Confirm keep course"
                                    : "Konfirmasi lanjut"
                                  : isEn
                                    ? "Approve diversion"
                                    : "Setujui pindah tujuan"}
                            </button>
                          )}

                          {!pendingApproval && opt.approval_status && (
                            <span className="font-mono-num text-xs font-semibold text-emerald-400">
                              Status: {opt.approval_status}
                            </span>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}

              {detail?.contracts && detail.contracts.length > 0 && (
                <div className="glass-inset flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5 text-xs text-[var(--text-secondary)]">
                  <span>
                    Kontrak aktif:{" "}
                    <strong className="font-mono-num text-[#f5f5f7]">
                      v{detail.contracts[0].version}
                    </strong>
                  </span>
                  <span>
                    Tujuan aktif saat ini:{" "}
                    <strong className="text-[#f5f5f7]">
                      {detail.dest_city} ({detail.dest_code})
                    </strong>
                  </span>
                </div>
              )}
            </section>

            {activeLiveShipment && (
              <InvoicePanel
                payments={detail?.payments ?? []}
                isEn={isEn}
                routeLabel={`${originHub.city} → ${destHub.city}`}
                shipmentId={activeLiveShipment.id}
                creatingInvoice={issuingInvoice}
                onCreateInvoice={issueShipmentInvoice}
                onChanged={async () => {
                  await Promise.all([
                    queryClient.invalidateQueries({ queryKey: ["shipments"] }),
                    queryClient.invalidateQueries({ queryKey: ["payments"] }),
                    queryClient.invalidateQueries({
                      queryKey: ["shipment", activeLiveShipment.id],
                    }),
                  ]);
                }}
              />
            )}
          </div>

          <aside className="flex w-full shrink-0 flex-col gap-5 lg:w-[376px]">
            <section className="glass glass-spec flex w-full flex-col gap-3.5 p-5">
              <div className="flex w-full items-center justify-between">
                <Ship className="h-5 w-5 text-[var(--accent)]" aria-hidden="true" />
                <span className="inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 py-1 text-[11px] text-white/85">
                  <span className={`h-1.5 w-1.5 rounded-full ${badge.dot}`} />
                  <span className="font-mono-num">{badge.label}</span>
                </span>
              </div>

              <h2 className="text-xl font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                {originHub.city} → {destHub.city}
              </h2>

              {hasLiveShipment ? (
                <>
                  <div className="flex w-full items-center justify-between">
                    <span className="text-xs text-[var(--text-secondary)]">
                      {isEn ? "Voyage time progress" : "Progres waktu perjalanan"}
                    </span>
                    <span className="font-mono-num text-sm font-bold text-[var(--accent)]">
                      {progressDisplay}%
                    </span>
                  </div>

                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                    <div
                      className="h-full rounded-full bg-white transition-all duration-300"
                      style={{ width: `${progressDisplay}%` }}
                    />
                  </div>

                  <p className="font-mono-num text-xs text-[var(--text-secondary)]">
                    {isEn
                      ? `${timingSummary.elapsedH} of ${timingSummary.totalH} hours`
                      : `${timingSummary.elapsedH} dari ${timingSummary.totalH} jam perjalanan`}
                  </p>

                  <div className="glass-inset flex w-full items-center justify-between px-3.5 py-2.5 text-xs">
                    <span className="text-[var(--text-secondary)]">
                      {isEn ? "Est. arrival" : "Estimasi tiba"}
                    </span>
                    <span className="font-mono-num font-bold text-[#f5f5f7]">
                      {timingSummary.etaShort}
                    </span>
                  </div>
                </>
              ) : (
                <>
                  <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                    {isEn
                      ? "No vessel has departed yet. This map shows a weather preview before you plan and launch a shipment."
                      : "Belum ada kapal yang berangkat. Peta ini menampilkan pratinjau cuaca sebelum Anda merencanakan pengiriman."}
                  </p>
                  <div className="glass-inset flex w-full items-center justify-between px-3.5 py-2.5 text-xs">
                    <span className="text-[var(--text-secondary)]">
                      {isEn ? "Est. duration" : "Estimasi durasi"}
                    </span>
                    <span className="font-mono-num font-bold text-[#f5f5f7]">
                      ±{timingSummary.totalH} {isEn ? "hours" : "jam"}
                    </span>
                  </div>
                  <Link
                    to="/keberangkatan"
                    className="inline-flex h-9 w-full items-center justify-center rounded-lg bg-[var(--accent)] px-3 text-xs font-semibold text-[#06131c] transition-opacity hover:opacity-90"
                  >
                    {isEn ? "Plan departure" : "Rencanakan keberangkatan"}
                  </Link>
                </>
              )}

              {liveWeather && (
                <div className="glass-inset grid grid-cols-3 gap-2 p-3 text-center">
                  <div>
                    <p className="font-mono-num text-[10px] text-[var(--text-muted)]">GELOMBANG</p>
                    <p className="font-mono-num mt-0.5 text-sm font-bold text-[#f5f5f7]">
                      {liveWeather.wave_m} m
                    </p>
                  </div>
                  <div>
                    <p className="font-mono-num text-[10px] text-[var(--text-muted)]">ANGIN</p>
                    <p className="font-mono-num mt-0.5 text-sm font-bold text-[#f5f5f7]">
                      {liveWeather.wind_kmh} km/j
                    </p>
                  </div>
                  <div>
                    <p className="font-mono-num text-[10px] text-[var(--text-muted)]">SUMBER</p>
                    <p className="font-mono-num mt-0.5 text-xs font-bold text-[var(--accent)]">
                      {liveWeather.source}
                    </p>
                  </div>
                </div>
              )}
            </section>

            <section className="glass glass-spec flex w-full flex-col items-start gap-2.5 border-amber-400/25 p-5">
              <div className="flex w-full items-center gap-2">
                <AlertTriangle className="h-5 w-5 shrink-0 text-amber-400" aria-hidden="true" />
                <h2 className="text-base font-semibold text-amber-300">
                  {weatherModel.alertTitle}
                </h2>
              </div>

              <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                {weatherModel.alertDesc}
              </p>

              <span className="font-mono-num inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 py-1 text-[11px] text-amber-300">
                <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />
                <span>
                  {highestRiskWp?.rainPct !== null && highestRiskWp?.rainPct !== undefined
                    ? `${highestRiskWp.rainPct}% ${isEn ? "RAIN CHANCE" : "PELUANG HUJAN"}`
                    : "BMKG OFFLINE"}
                </span>
              </span>

              {quakeQuery.data?.gempa && (
                <div className="glass-inset mt-1 w-full p-3 text-xs">
                  <p className="font-semibold text-[#f5f5f7]">
                    Gempa Terkini BMKG · M{quakeQuery.data.gempa.magnitude} (
                    {quakeQuery.data.gempa.kedalaman})
                  </p>
                  <p className="mt-0.5 text-[var(--text-secondary)]">
                    {quakeQuery.data.gempa.wilayah} · {quakeQuery.data.gempa.tanggal}{" "}
                    {quakeQuery.data.gempa.jam}
                  </p>
                  <p className="mt-0.5 font-medium text-amber-300">
                    {quakeQuery.data.gempa.potensi}
                  </p>
                </div>
              )}
            </section>

            <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
              <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                {isEn ? "Next waypoints forecast" : "Prakiraan titik berikutnya"}
              </h2>

              {upcomingWaypoints.map((wp) => {
                const isSelected = selectedWaypoint.id === wp.id;
                return (
                  <button
                    key={wp.id}
                    type="button"
                    onClick={() => setSelectedWaypointId(wp.id)}
                    className={`glass-inset flex w-full items-center gap-3 p-3 text-left transition-colors ${
                      isSelected ? "border-[var(--accent)]/50 bg-white/[0.08]" : "hover:bg-white/[0.04]"
                    }`}
                  >
                    {wp.kind === "rain" ? (
                      <CloudRain className="h-4 w-4 shrink-0 text-[var(--accent)]" aria-hidden="true" />
                    ) : (
                      <Cloud className="h-4 w-4 shrink-0 text-white/75" aria-hidden="true" />
                    )}
                    <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <span className="truncate text-sm font-semibold text-[#f5f5f7]">
                        {wp.name}
                      </span>
                      <span className="truncate text-xs text-[var(--text-secondary)]">
                        {wp.timeText} · {wp.conditionShort}
                      </span>
                    </div>
                    <div className="font-mono-num flex shrink-0 flex-col items-end gap-0.5 font-bold">
                      <span className="text-sm text-[#f5f5f7]">
                        {wp.tempC !== null ? `${wp.tempC}°` : "—"}
                      </span>
                      <span className="text-[11px] text-[var(--accent)]">
                        {wp.rainPct !== null ? `${wp.rainPct}%` : "—"}
                      </span>
                    </div>
                  </button>
                );
              })}
            </section>
          </aside>
        </div>

        <footer className="flex flex-wrap items-center justify-between gap-2 border-t border-white/[0.08] pt-5 text-xs text-[var(--text-muted)]">
          <p className="font-medium">{labels.footerBrand}</p>
          <p>
            {snapshot
              ? `${labels.footerSource} (${snapshot.provider} ${snapshot.period_date})`
              : labels.footerSource}
          </p>
        </footer>
      </main>
    </div>
  );
}
