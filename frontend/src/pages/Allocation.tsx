import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, CloudRain, Info, Package, Target, TrendingDown } from "lucide-react";
import { useAgentRunStream } from "../api/agent";
import { getJson, postJson } from "../api/client";
import { useAllCommodityPrices } from "../api/queries";
import { candidatesFromServer, type ServerAllocation } from "../api/server";
import type { ApprovalOutcome } from "../api/w3";
import AgentTracePanel from "../components/dashboard/AgentTracePanel";
import {
  COMMODITY_CATEGORY_ORDER,
  commodityCategoryLabel,
  COPY,
  type LangCode,
} from "../components/dashboard/dashboardData";
import LintasSelect from "../components/dashboard/LintasSelect";
import LintasTopNav from "../components/dashboard/LintasTopNav";
import InvoicePanel from "../components/dashboard/InvoicePanel";
import {
  computeCommodityShrinkage,
  SELECTABLE_VEHICLES,
  VEHICLE_META,
} from "../components/dashboard/routeEngine";
import { useActiveCorridor } from "../components/dashboard/useActiveCorridor";
import { priceSourceLabel, vehicleLabel } from "../lib/format";
import { useRoutePlanStore, type VehicleKind } from "../stores/useRoutePlanStore";

function fmtKg(value: number): string {
  return Math.round(value).toLocaleString("id-ID");
}

function fmtPct(value: number): string {
  return value.toLocaleString("id-ID", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
}

function fmtRp(value: number): string {
  return `Rp ${Math.round(value).toLocaleString("id-ID")}`;
}

export default function Allocation() {
  const queryClient = useQueryClient();
  const [lang, setLang] = useState<LangCode>("ID");
  const [classFilter, setClassFilter] = useState<string>("ALL");
  const [showCatalog, setShowCatalog] = useState(false);
  const [applied, setApplied] = useState(false);
  const [applying, setApplying] = useState(false);
  const [analyzeError, setAnalyzeError] = useState<string | null>(null);
  const [approvalError, setApprovalError] = useState<string | null>(null);
  const [serverRef, setServerRef] = useState<string | null>(null);
  const [allocationId, setAllocationId] = useState<string | null>(null);
  const [runId, setRunId] = useState<string | null>(null);
  const [serverAllocation, setServerAllocation] = useState<ServerAllocation | null>(null);
  const [approvalOutcome, setApprovalOutcome] = useState<ApprovalOutcome | null>(null);
  const [approving, setApproving] = useState(false);

  const agentStream = useAgentRunStream(runId);

  const {
    hubs,
    commodities,
    activeLiveShipment,
    snapshot,
    originHub,
    destHub,
    vehicle,
    requestedVehicle,
    transportPlan,
    refCode,
    stats,
    weatherModel,
    timingSummary,
  } = useActiveCorridor();

  const {
    manifest,
    selectedSchedule,
    setOriginCode,
    setDestCode,
    setVehicle,
    setSelectedSchedule,
    setActiveShipmentId,
    updateManifestLine,
    setManifest,
  } = useRoutePlanStore();

  const pricesQuery = useAllCommodityPrices(commodities);
  const pricesByCommodity = pricesQuery.data ?? {};
  const isEn = lang === "EN";
  const labels = COPY[lang];
  const codeOnly = refCode.replace(/^ID\s+/i, "");

  const scheduleFactor = selectedSchedule === "shift6h" ? 0.85 : 1;

  const commodityRows = useMemo(() => {
    const manifestQtyByCommodity = new Map<number, { lineId: string; weightKg: number }>();
    for (const item of manifest) {
      const existing = manifestQtyByCommodity.get(item.commodityId);
      if (existing) {
        existing.weightKg += item.weightKg;
      } else {
        manifestQtyByCommodity.set(item.commodityId, { lineId: item.id, weightKg: item.weightKg });
      }
    }

    return commodities.map((c) => {
      const entry = manifestQtyByCommodity.get(c.id);
      const departKg = entry?.weightKg ?? 0;
      const { shrinkPct, shrinkKg, arrivalKg } = computeCommodityShrinkage(
        c,
        departKg,
        stats.durationH,
        scheduleFactor
      );

      const priceResp = pricesByCommodity[c.id];
      const destQuote = priceResp?.prices?.find((p) => p.hub_code === destHub.code);
      const destPrice = Number(destQuote?.price_per_kg ?? c.reference_price_per_kg) || 0;
      const sourceTag = priceSourceLabel(
        destQuote?.source ?? "SYNTHETIC_REF",
        destQuote?.provider,
        isEn
      );

      return {
        commodity: c,
        lineId: entry?.lineId ?? null,
        departKg,
        shrinkPct,
        shrinkKg,
        arrivalKg,
        destPrice,
        sourceTag,
        proxyName: destQuote?.proxy ? destQuote.provider_commodity : undefined,
      };
    });
  }, [commodities, manifest, stats.durationH, scheduleFactor, pricesByCommodity, destHub.code]);

  const activeRows = useMemo(
    () => commodityRows.filter((r) => r.departKg > 0),
    [commodityRows]
  );

  const totals = useMemo(() => {
    const depart = commodityRows.reduce((s, r) => s + r.departKg, 0);
    const shrink = commodityRows.reduce((s, r) => s + r.shrinkKg, 0);
    const arrival = Math.max(0, depart - shrink);
    const pct = depart > 0 ? (shrink / depart) * 100 : 0;
    const estValueIdr = commodityRows.reduce((s, r) => s + r.arrivalKg * r.destPrice, 0);
    return { depart, shrink, arrival, pct, estValueIdr };
  }, [commodityRows]);

  const topReserveSummary = useMemo(() => {
    return [...activeRows]
      .sort((a, b) => b.shrinkKg - a.shrinkKg)
      .slice(0, 3)
      .map((r) => `${r.commodity.name} ${fmtKg(r.shrinkKg)} kg`)
      .join(" · ");
  }, [activeRows]);

  const highestRiskWp = useMemo(
    () =>
      [...weatherModel.waypoints].sort(
        (a, b) => (b.rainPct ?? -1) - (a.rainPct ?? -1)
      )[0],
    [weatherModel.waypoints]
  );

  useEffect(() => {
    if (!allocationId) return;
    let active = true;
    const poll = () => {
      getJson<ServerAllocation>(`/api/allocations/${allocationId}`)
        .then((res) => {
          if (active) setServerAllocation(res);
        })
        .catch(() => undefined);
    };
    poll();
    if (
      agentStream.state &&
      ["AWAITING_HUMAN_APPROVAL", "SETTLED", "FAILED"].includes(agentStream.state)
    ) {
      return;
    }
    const timer = window.setInterval(poll, 1600);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [allocationId, agentStream.state]);

  const serverCandidates = useMemo(
    () => (serverAllocation ? candidatesFromServer(serverAllocation) : []),
    [serverAllocation]
  );

  const approveCandidate = async (candidateId?: string, hubCode?: string) => {
    if (!serverAllocation?.approval_id) return;
    setApproving(true);
    setApprovalError(null);
    try {
      const outcome = await postJson<ApprovalOutcome>(
        `/api/approvals/${serverAllocation.approval_id}/${candidateId ? "adjust" : "approve"}`,
        candidateId ? { candidate_id: candidateId } : {}
      );
      setApprovalOutcome(outcome);
      if (outcome.shipment_id) {
        setActiveShipmentId(outcome.shipment_id);
      }
      const chosenHub = hubCode ?? serverCandidates[0]?.hub_code;
      if (chosenHub) {
        setDestCode(chosenHub);
      }
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["shipments"] }),
        queryClient.invalidateQueries({ queryKey: ["allocations"] }),
        queryClient.invalidateQueries({ queryKey: ["payments"] }),
      ]);
    } catch (err) {
      setApprovalError(
        err instanceof Error
          ? err.message
          : isEn
            ? "Failed to approve allocation."
            : "Gagal menyetujui alokasi."
      );
    } finally {
      setApproving(false);
    }
  };

  const handleWeightChange = (commodityId: number, lineId: string | null, raw: string) => {
    const digits = raw.replace(/\D/g, "");
    const nextKg = digits ? Number(digits) : 0;
    setApplied(false);
    if (lineId) {
      updateManifestLine(lineId, { weightKg: nextKg });
    } else {
      setManifest([
        ...manifest,
        { id: `m-${commodityId}-${Date.now()}`, commodityId, weightKg: nextKg },
      ]);
    }
  };

  const applyAllocation = async () => {
    setAnalyzeError(null);
    setApprovalError(null);
    const lead = [...activeRows].sort((a, b) => b.departKg - a.departKg)[0];
    if (!lead) {
      setAnalyzeError(
        isEn ? "Enter at least 1 kg of cargo first." : "Masukkan minimal 1 kg muatan komoditas."
      );
      return;
    }

    setApplying(true);
    setApprovalOutcome(null);
    setServerAllocation(null);
    try {
      const res = await postJson<{
        allocation_id: string;
        run_id: string;
        ref_code: string;
      }>("/api/allocations/analyze", {
        commodity_id: lead.commodity.id,
        qty_kg: String(lead.departKg),
        cost_per_kg: String(Math.round(Number(lead.commodity.reference_price_per_kg) * 0.72)),
        origin_hub_code: originHub.code,
        vehicle,
        manifest: activeRows.map((r) => ({
          commodity_id: r.commodity.id,
          qty_kg: String(r.departKg),
        })),
      });
      setServerRef(res.ref_code);
      setAllocationId(res.allocation_id);
      setRunId(res.run_id);
      setApplied(true);
    } catch (err) {
      setServerRef(null);
      setAllocationId(null);
      setRunId(null);
      setApplied(false);
      setAnalyzeError(
        err instanceof Error
          ? err.message
          : isEn
            ? "Unable to reach backend allocation analyzer."
            : "Gagal menjalankan analisis alokasi di backend."
      );
    } finally {
      setApplying(false);
    }
  };

  const marketHubs = useMemo(() => hubs.filter((h) => h.is_market), [hubs]);

  return (
    <div className="min-h-screen w-full text-[#f5f5f7]">
      <LintasTopNav activeTab="alokasi" lang={lang} onChangeLang={setLang} />

      <main className="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 pb-10 pt-24 md:px-8">
        <section className="flex flex-col justify-between gap-4 lg:flex-row lg:items-end">
          <div className="flex flex-col items-start gap-2">
            <div className="flex items-center gap-2 text-xs">
              <span className="font-mono-num text-white/45">03</span>
              <span className="text-white/30">·</span>
              <span className="font-mono-num font-medium tracking-[0.08em] text-[var(--accent)]">
                {isEn ? `PLANNING / ${codeOnly}` : `PERENCANAAN / ${codeOnly}`}
              </span>
            </div>
            <h1 className="text-3xl font-semibold leading-[1.08] tracking-[-0.03em] text-[#f5f5f7] sm:text-4xl lg:text-5xl">
              {isEn ? "Cargo allocation." : "Alokasi kiriman."}
            </h1>
            <p className="max-w-2xl text-base leading-relaxed text-[var(--text-secondary)]">
              {isEn
                ? `Balancing ${commodities.length} backend & crawled commodities, shrinkage rates, and route weather.`
                : `Seimbangkan ${commodities.length} komoditas backend & data crawl, estimasi susut, dan risiko cuaca.`}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 self-start lg:self-auto">
            <LintasSelect
              compact
              searchable={false}
              ariaLabel={isEn ? "Transport mode" : "Moda transportasi"}
              value={requestedVehicle}
              onChange={(val) => {
                if (activeLiveShipment) {
                  setOriginCode(originHub.code);
                  setDestCode(destHub.code);
                }
                setActiveShipmentId(null);
                setVehicle(val as VehicleKind);
              }}
              options={SELECTABLE_VEHICLES.map((key) => ({
                value: key,
                label: isEn ? VEHICLE_META[key].labelEn : VEHICLE_META[key].labelId,
                sublabel: isEn ? VEHICLE_META[key].hintEn : VEHICLE_META[key].hintId,
              }))}
              className="min-w-[185px]"
              menuClassName="w-[290px]"
            />
            <LintasSelect
              compact
              ariaLabel="Hub asal"
              value={originHub.code}
              onChange={(code) => {
                if (activeLiveShipment) {
                  setDestCode(destHub.code);
                }
                setActiveShipmentId(null);
                setOriginCode(code);
              }}
              options={hubs.map((h) => ({
                value: h.code,
                label: h.city,
                badge: h.code,
                sublabel: h.name,
              }))}
              searchPlaceholder={isEn ? "Search origin…" : "Cari hub asal…"}
              className="min-w-[160px]"
              menuClassName="w-[280px]"
            />
            <span className="text-xs font-bold text-white/45">→</span>
            <LintasSelect
              compact
              align="right"
              ariaLabel="Hub tujuan"
              value={destHub.code}
              onChange={(code) => {
                if (activeLiveShipment) {
                  setOriginCode(originHub.code);
                }
                setActiveShipmentId(null);
                setDestCode(code);
              }}
              options={marketHubs
                .filter((h) => h.code !== originHub.code)
                .map((h) => ({
                  value: h.code,
                  label: h.city,
                  badge: h.code,
                  sublabel: h.name,
                }))}
              searchPlaceholder={isEn ? "Search destination…" : "Cari tujuan…"}
              className="min-w-[170px]"
              menuClassName="w-[280px]"
            />
            <span className="font-mono-num rounded-full bg-white/[0.08] px-3.5 py-2 text-xs font-semibold text-white/85">
              {timingSummary.dateRangeLabel.toUpperCase()}
            </span>
          </div>
        </section>

        <div className="flex w-full flex-col items-start gap-5 lg:flex-row">
          <div className="flex min-w-0 flex-1 flex-col gap-5">
            {/* 3 KPI cards */}
            <div className="grid w-full grid-cols-1 gap-4 sm:grid-cols-3">
              <div className="glass glass-spec flex flex-col items-start gap-1.5 p-5">
                <div className="flex items-center gap-2 text-xs text-[var(--text-muted)]">
                  <Package className="h-4 w-4 text-[var(--accent)]" aria-hidden="true" />
                  <span className="font-mono-num tracking-[0.06em]">
                    {isEn ? "INITIAL CARGO" : "MUATAN AWAL"}
                  </span>
                </div>
                <p className="font-mono-num text-2xl font-bold text-[#f5f5f7]">
                  {fmtKg(totals.depart)} kg
                </p>
                <p className="text-xs text-[var(--text-secondary)]">
                  {isEn
                    ? `${activeRows.length} active commodities · ±${stats.durationH}h transit`
                    : `${activeRows.length} komoditas aktif · ±${stats.durationH} jam transit`}
                </p>
              </div>

              <div className="glass glass-spec flex flex-col items-start gap-1.5 p-5">
                <div className="flex items-center gap-2 text-xs text-[var(--text-muted)]">
                  <TrendingDown className="h-4 w-4 text-amber-400" aria-hidden="true" />
                  <span className="font-mono-num tracking-[0.06em]">
                    {isEn ? "EST. SHRINKAGE" : "ESTIMASI SUSUT"}
                  </span>
                </div>
                <p className="font-mono-num text-2xl font-bold text-[#f5f5f7]">
                  {fmtKg(totals.shrink)} kg
                </p>
                <p className="text-xs text-[var(--text-secondary)]">
                  {isEn
                    ? `${fmtPct(totals.pct)}% of initial cargo`
                    : `${fmtPct(totals.pct)}% dari muatan awal`}
                </p>
              </div>

              <div className="glass glass-spec flex flex-col items-start gap-1.5 p-5">
                <div className="flex items-center gap-2 text-xs text-[var(--text-muted)]">
                  <Target className="h-4 w-4 text-emerald-400" aria-hidden="true" />
                  <span className="font-mono-num tracking-[0.06em]">
                    {isEn ? "EST. ARRIVAL" : "ESTIMASI TIBA"}
                  </span>
                </div>
                <p className="font-mono-num text-2xl font-bold text-[#f5f5f7]">
                  {fmtKg(totals.arrival)} kg
                </p>
                <p className="text-xs text-[var(--text-secondary)]">
                  {isEn
                    ? `Est. value ${fmtRp(totals.estValueIdr)}`
                    : `Nilai pasar tujuan ${fmtRp(totals.estValueIdr)}`}
                </p>
              </div>
            </div>

            {/* Rincian alokasi barang */}
            <section className="glass glass-spec flex w-full flex-col gap-4 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-col gap-0.5">
                  <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                    {isEn ? "Cargo allocation breakdown" : "Rincian alokasi barang"}
                  </h2>
                  <p className="text-xs text-[var(--text-secondary)]">
                    {isEn
                      ? "All commodities from backend & crawled Bapanas/PIHPS data (editable departure kg)."
                      : "Seluruh komoditas backend & data crawl Bapanas/PIHPS (berat berangkat dapat diubah)."}
                  </p>
                </div>
                <span className="font-mono-num rounded-full bg-white/[0.08] px-3 py-1 text-[11px] font-semibold text-[var(--accent)]">
                  {originHub.city.toUpperCase()} → {destHub.city.toUpperCase()} ·{" "}
                  {isEn ? transportPlan.summaryEn.toUpperCase() : transportPlan.summaryId.toUpperCase()}
                </span>
              </div>

              <div className="glass-inset flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 text-xs">
                <span className="text-[var(--text-secondary)]">
                  {isEn ? transportPlan.reasonEn : transportPlan.reasonId}
                </span>
                <span className="font-mono-num text-[11px] font-semibold text-[var(--accent)]">
                  {transportPlan.legs
                    .map(
                      (leg) =>
                        `${leg.kind === "road" ? "Darat" : "Kapal"} (${leg.fromLabel} → ${leg.toLabel}: ${leg.distanceKm} km)`
                    )
                    .join("  →  ")}
                </span>
              </div>

              {/* Toggle Tampilkan Katalog & Filter Kategori */}
              <div className="flex flex-wrap items-center justify-between gap-2">
                {showCatalog ? (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => setClassFilter("ALL")}
                      className={`rounded-full px-3 py-1 text-xs font-medium transition-colors ${
                        classFilter === "ALL"
                          ? "bg-[var(--accent)] text-[#06131c]"
                          : "border border-white/10 bg-white/[0.04] text-white/75 hover:border-white/25 hover:text-white"
                      }`}
                    >
                      {isEn ? `All (${commodityRows.length})` : `Semua (${commodityRows.length})`}
                    </button>
                    {COMMODITY_CATEGORY_ORDER.filter((cls) =>
                      commodityRows.some((r) => r.commodity.class === cls)
                    ).map((cls) => {
                      const count = commodityRows.filter((r) => r.commodity.class === cls).length;
                      const active = classFilter === cls;
                      return (
                        <button
                          key={cls}
                          type="button"
                          onClick={() => setClassFilter(cls)}
                          className={`rounded-full px-3 py-1 text-xs font-medium transition-colors ${
                            active
                              ? "bg-[var(--accent)] text-[#06131c]"
                              : "border border-white/10 bg-white/[0.04] text-white/75 hover:border-white/25 hover:text-white"
                          }`}
                        >
                          {commodityCategoryLabel(cls, isEn)} ({count})
                        </button>
                      );
                    })}
                  </div>
                ) : (
                  <p className="text-xs text-[var(--text-muted)]">
                    {activeRows.length > 0
                      ? isEn
                        ? `Showing ${activeRows.length} allocated commodities.`
                        : `Menampilkan ${activeRows.length} komoditas yang dialokasikan.`
                      : isEn
                        ? "No commodities allocated yet."
                        : "Belum ada komoditas yang dialokasikan."}
                  </p>
                )}

                <button
                  type="button"
                  onClick={() => setShowCatalog((v) => !v)}
                  className="shrink-0 rounded-full border border-white/12 bg-white/[0.04] px-3 py-1 text-xs font-medium text-white/85 transition-colors hover:border-white/25 hover:bg-white/[0.08]"
                >
                  {showCatalog
                    ? isEn
                      ? "Show active only"
                      : "Hanya muatan aktif"
                    : isEn
                      ? `Browse catalog (${commodityRows.length})`
                      : `Pilih dari katalog (${commodityRows.length})`}
                </button>
              </div>

              {!showCatalog && activeRows.length === 0 ? (
                <div className="glass-inset flex flex-col items-center justify-center gap-3 px-6 py-10 text-center">
                  <Package className="h-6 w-6 text-[var(--accent)]/80" aria-hidden="true" />
                  <div>
                    <p className="text-sm font-semibold text-white">
                      {isEn ? "Allocation list is empty" : "Daftar alokasi masih kosong"}
                    </p>
                    <p className="mt-1 max-w-md text-xs text-[var(--text-secondary)]">
                      {isEn
                        ? "Pick commodities from the catalog or plan a departure to calculate shrinkage and net margin."
                        : "Pilih komoditas dari katalog atau rencanakan keberangkatan untuk mulai menghitung susut dan margin bersih."}
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center justify-center gap-2">
                    <button
                      type="button"
                      onClick={() => setShowCatalog(true)}
                      className="rounded-lg bg-[var(--accent)] px-3.5 py-2 text-xs font-semibold text-[#06131c] transition-opacity hover:opacity-90"
                    >
                      {isEn ? "Pick from catalog" : "Pilih dari katalog"}
                    </button>
                    <Link
                      to="/keberangkatan"
                      className="rounded-lg border border-white/12 px-3.5 py-2 text-xs font-medium text-white/90 transition-colors hover:border-white/25 hover:bg-white/[0.05]"
                    >
                      {isEn ? "Plan departure" : "Rencanakan keberangkatan"}
                    </Link>
                  </div>
                </div>
              ) : (
              <div className="glass-inset w-full overflow-x-auto">
                <table className="w-full min-w-[680px] border-collapse">
                  <thead>
                    <tr className="font-mono-num border-b border-white/[0.08] text-[10px] font-semibold tracking-[0.06em] text-[var(--text-muted)]">
                      <th className="px-3.5 py-3 text-left">
                        {isEn ? "COMMODITY" : "KOMODITAS"}
                      </th>
                      <th className="w-[122px] px-3.5 py-3 text-right">
                        {isEn ? "DEST PRICE" : `HARGA ${destHub.code}`}
                      </th>
                      <th className="w-[130px] px-3.5 py-3 text-right">
                        {isEn ? "DEPARTURE" : "BERANGKAT"}
                      </th>
                      <th className="w-[96px] px-3.5 py-3 text-right">
                        {isEn ? "SHRINK (%)" : "SUSUT (%)"}
                      </th>
                      <th className="w-[100px] px-3.5 py-3 text-right">
                        {isEn ? "SHRINK (KG)" : "SUSUT (KG)"}
                      </th>
                      <th className="w-[120px] px-3.5 py-3 text-right">
                        {isEn ? "EST. ARRIVAL" : "ESTIMASI TIBA"}
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-white/[0.06] text-xs">
                    {(showCatalog
                      ? commodityRows.filter(
                          (row) => classFilter === "ALL" || row.commodity.class === classFilter
                        )
                      : activeRows
                    ).map((row) => (
                      <tr key={row.commodity.id} className="hover:bg-white/[0.03]">
                        <td className="px-3.5 py-3">
                          <p className="font-semibold text-[#f5f5f7]">{row.commodity.name}</p>
                          <p className="font-mono-num text-[10px] text-[var(--text-muted)]">
                            {commodityCategoryLabel(row.commodity.class, isEn)} · {row.sourceTag}
                            {row.proxyName ? ` (${row.proxyName})` : ""}
                          </p>
                        </td>
                        <td className="font-mono-num px-3.5 py-3 text-right text-[#f5f5f7]">
                          {fmtRp(row.destPrice)}/kg
                        </td>
                        <td className="px-3.5 py-3 text-right">
                          <div className="inline-flex w-[112px] items-center justify-end gap-1 rounded-full border border-white/10 bg-white/5 px-3 py-1 focus-within:border-white/40">
                            <input
                              type="text"
                              inputMode="numeric"
                              aria-label={`Berat ${row.commodity.name} dalam kg`}
                              value={fmtKg(row.departKg)}
                              onChange={(e) =>
                                handleWeightChange(row.commodity.id, row.lineId, e.target.value)
                              }
                              className="font-mono-num w-full bg-transparent text-right text-xs font-semibold text-white outline-none"
                            />
                            <span className="text-[11px] text-white/50">kg</span>
                          </div>
                        </td>
                        <td className="font-mono-num px-3.5 py-3 text-right font-medium text-amber-400">
                          {fmtPct(row.shrinkPct)}%
                        </td>
                        <td className="font-mono-num px-3.5 py-3 text-right text-[#f5f5f7]">
                          {fmtKg(row.shrinkKg)} kg
                        </td>
                        <td className="font-mono-num px-3.5 py-3 text-right font-semibold text-[#f5f5f7]">
                          {fmtKg(row.arrivalKg)} kg
                        </td>
                      </tr>
                    ))}
                  </tbody>
                  <tfoot>
                    <tr className="font-mono-num border-t border-white/[0.1] bg-white/[0.04] text-xs font-bold text-[var(--accent)]">
                      <td className="px-3.5 py-3 text-left">
                        Total ({activeRows.length} komoditas)
                      </td>
                      <td className="px-3.5 py-3 text-right text-[11px]">
                        {fmtRp(totals.estValueIdr)}
                      </td>
                      <td className="px-3.5 py-3 text-right">{fmtKg(totals.depart)} kg</td>
                      <td className="px-3.5 py-3 text-right">{fmtPct(totals.pct)}%</td>
                      <td className="px-3.5 py-3 text-right">{fmtKg(totals.shrink)} kg</td>
                      <td className="px-3.5 py-3 text-right">{fmtKg(totals.arrival)} kg</td>
                    </tr>
                  </tfoot>
                </table>
              </div>
              )}
            </section>

            {/* Rekomendasi cadangan & Pemicu Analisis Mode 1 */}
            <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
              <div className="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                  <span className="font-mono-num text-[11px] font-semibold tracking-[0.08em] text-[var(--accent)]">
                    {isEn ? "MODE 1 · PRE-DISPATCH ARBITRAGE" : "MODE 1 · ANALISIS ALOKASI"}
                  </span>
                  <h2 className="text-xl font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                    {isEn
                      ? `Prepare ${fmtKg(totals.shrink)} kg reserve at ${destHub.city}.`
                      : `Siapkan cadangan ${fmtKg(totals.shrink)} kg di ${destHub.city}.`}
                  </h2>
                  <p className="text-xs text-[var(--text-secondary)]">
                    {topReserveSummary || (isEn ? "No cargo entered yet" : "Belum ada muatan")}
                  </p>
                </div>

                <button
                  type="button"
                  disabled={applying}
                  onClick={applyAllocation}
                  className={
                    applied
                      ? "glass-pill glass-interactive inline-flex shrink-0 items-center justify-center gap-2 border-emerald-400/50 px-5 py-2.5 text-xs font-semibold text-emerald-300"
                      : "inline-flex shrink-0 items-center justify-center gap-2 rounded-full bg-white px-5 py-2.5 text-xs font-semibold text-black transition-colors hover:bg-white/90"
                  }
                >
                  <CheckCircle2 className="h-4 w-4" aria-hidden="true" />
                  <span>
                    {applying
                      ? isEn
                        ? "Analyzing…"
                        : "Menganalisis…"
                      : applied
                        ? isEn
                          ? "Analysis sent"
                          : "Analisis dijalankan"
                        : isEn
                          ? "Analyze & allocate"
                          : "Analisis & terapkan alokasi"}
                  </span>
                </button>
              </div>

              {analyzeError && (
                <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2.5 text-xs font-medium text-[var(--status-error)]">
                  {analyzeError}
                </p>
              )}

              <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-[var(--text-secondary)]">
                <p>
                  {serverRef
                    ? `Tersimpan di backend (${serverRef}).`
                    : isEn
                      ? "Reserve covers estimated transit shrinkage based on commodity Q10 & transit time."
                      : "Cadangan menutup estimasi susut perjalanan berdasarkan parameter Q10 & durasi rute."}
                </p>
                <Link
                  to="/keberangkatan"
                  className="font-semibold text-[var(--accent)] hover:underline"
                >
                  {isEn ? "Manual departure entry →" : "Atau input keberangkatan manual →"}
                </Link>
              </div>
            </section>

            {runId && (
              <AgentTracePanel
                title={isEn ? "Agent Execution Trace (Mode 1)" : "Jejak Eksekusi Agen (Mode 1)"}
                state={agentStream.state ?? serverAllocation?.run?.state ?? "DECOMPOSING"}
                connected={agentStream.connected}
                events={agentStream.events}
                modeLabel="PRE_DISPATCH"
              />
            )}

            {serverAllocation && (
              <section className="glass glass-spec flex w-full flex-col gap-3.5 p-5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h3 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                      {isEn
                        ? `Backend agent analysis · ${serverAllocation.ref_code}`
                        : `Hasil analisis agen backend · ${serverAllocation.ref_code}`}
                    </h3>
                    <p className="text-xs text-[var(--text-secondary)]">
                      Status:{" "}
                      <span className="font-mono-num font-semibold text-[var(--accent)]">
                        {agentStream.state ?? serverAllocation.run?.state ?? serverAllocation.status}
                      </span>
                      {serverAllocation.baseline && (
                        <span>
                          {" "}
                          · Baseline {serverAllocation.baseline.city}:{" "}
                          <strong className="font-mono-num text-white/80">
                            {fmtRp(Number(serverAllocation.baseline.net_margin_idr) || 0)}
                          </strong>
                        </span>
                      )}
                    </p>
                  </div>
                  {serverAllocation.approval_id && !approvalOutcome && (
                    <button
                      type="button"
                      disabled={approving}
                      onClick={() => approveCandidate(undefined, serverCandidates[0]?.hub_code)}
                      className="rounded-full bg-white px-4 py-2 text-xs font-semibold text-black hover:bg-white/90 disabled:opacity-60"
                    >
                      {approving
                        ? "Memproses…"
                        : isEn
                          ? "Approve & lock #1"
                          : "Setujui & kunci rekomendasi #1"}
                    </button>
                  )}
                </div>

                {approvalError && (
                  <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2.5 text-xs font-medium text-[var(--status-error)]">
                    {approvalError}
                  </p>
                )}

                {serverCandidates.length > 0 && (
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                    {serverCandidates.map((cand) => (
                      <div
                        key={cand.hub_code}
                        className="glass-inset flex flex-col justify-between gap-2.5 p-3.5"
                      >
                        <div>
                          <div className="flex items-center justify-between">
                            <span className="text-sm font-semibold text-[#f5f5f7]">
                              #{cand.rank} {cand.city}
                            </span>
                            <span className="font-mono-num text-xs font-semibold text-emerald-400">
                              +{cand.margin_pct.toFixed(1)}%
                            </span>
                          </div>
                          <p className="font-mono-num mt-1 text-sm font-bold text-[var(--accent)]">
                            {fmtRp(cand.net_margin_idr)}
                          </p>
                          <p className="mt-1 text-xs text-[var(--text-secondary)]">
                            {cand.leg_kind ? `${vehicleLabel(cand.leg_kind)} · ` : ""}
                            {fmtRp(cand.price_per_kg)}/kg · {cand.distance_km.toFixed(0)} km · sisa{" "}
                            {cand.arrival_shelf_h.toFixed(0)} jam
                          </p>
                        </div>
                        {serverAllocation.approval_id && !approvalOutcome && cand.rank > 1 && (
                          <button
                            type="button"
                            disabled={approving}
                            onClick={() =>
                              approveCandidate(cand.server_candidate_id, cand.hub_code)
                            }
                            className="glass-pill glass-interactive px-3 py-1.5 text-xs font-medium text-white"
                          >
                            Pilih &amp; kunci {cand.city}
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                )}

                {approvalOutcome && (
                  <div className="flex flex-col gap-3">
                    <div className="glass-inset flex flex-wrap items-center justify-between gap-2 border-emerald-400/35 px-3.5 py-2.5 text-xs font-medium text-emerald-300">
                      <span>
                        Keputusan disetujui · Pengiriman &amp; kontrak v1 tercatat di database.
                      </span>
                      <div className="flex items-center gap-3">
                        <Link to="/cuaca" className="font-semibold underline">
                          Pantau Mode 2 →
                        </Link>
                        <Link to="/invoice" className="font-semibold underline">
                          Keranjang Invoice →
                        </Link>
                      </div>
                    </div>
                    {approvalOutcome.order_id && (
                      <InvoicePanel
                        isEn={isEn}
                        routeLabel={`${originHub.city} → ${destHub.city}`}
                        shipmentId={approvalOutcome.shipment_id ?? undefined}
                        payments={[
                          {
                            order_id: approvalOutcome.order_id,
                            kind: approvalOutcome.invoice_kind ?? "DP",
                            status: "PENDING",
                            amount_idr: approvalOutcome.dp_amount ?? "0",
                            redirect_url: approvalOutcome.redirect_url,
                            settled_at: null,
                            simulated: approvalOutcome.simulated_payment,
                          },
                        ]}
                        onChanged={() => {
                          queryClient.invalidateQueries({ queryKey: ["shipments"] });
                          queryClient.invalidateQueries({ queryKey: ["payments"] });
                        }}
                      />
                    )}
                  </div>
                )}
              </section>
            )}
          </div>

          <aside className="flex w-full shrink-0 flex-col gap-5 lg:w-[376px]">
            {/* Kendala cuaca */}
            <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
              <div className="flex w-full items-center gap-2.5">
                <CloudRain className="h-5 w-5 text-amber-400" aria-hidden="true" />
                <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                  {isEn ? "Weather constraint" : "Kendala cuaca"}
                </h2>
              </div>

              <div className="glass-inset flex w-full flex-col gap-1 border-amber-400/25 p-3.5">
                <p className="text-sm font-semibold text-amber-300">
                  {highestRiskWp?.name ?? destHub.city} ·{" "}
                  {highestRiskWp?.conditionShort ?? "Menunggu BMKG"}
                </p>
                <p className="font-mono-num text-xs text-[var(--text-secondary)]">
                  {highestRiskWp?.rainPct !== null && highestRiskWp?.rainPct !== undefined
                    ? `${highestRiskWp.rainPct}% ${isEn ? "rain chance" : "peluang hujan"} · ${highestRiskWp.timeText}`
                    : isEn
                      ? "BMKG live not connected"
                      : "BMKG live belum terhubung"}
                </p>
              </div>

              <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                {weatherModel.alertDesc}
              </p>
            </section>

            {/* Pilihan jadwal */}
            <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
              <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                {isEn ? "Schedule options" : "Pilihan jadwal"}
              </h2>
              <p className="text-xs text-[var(--text-secondary)]">
                {isEn
                  ? "Compare schedules before finalizing allocation."
                  : "Bandingkan jadwal sebelum menetapkan alokasi."}
              </p>

              {[
                {
                  id: "now" as const,
                  title: isEn ? "Depart on schedule" : "Pertahankan jadwal",
                  note: isEn
                    ? "Maintain current departure window and prepare protective covers."
                    : "Pertahankan jadwal saat ini dan siapkan pelindung muatan.",
                },
                {
                  id: "shift6h" as const,
                  title: isEn ? "Delay 6 hours" : "Geser 6 jam",
                  note: isEn
                    ? "Shift departure by +6h to reduce thermal/rain exposure during crossing."
                    : "Geser keberangkatan +6 jam untuk menurunkan eksposur hujan saat lintas.",
                },
              ].map((opt) => {
                const selected = opt.id === selectedSchedule;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => {
                      setSelectedSchedule(opt.id);
                      setApplied(false);
                    }}
                    className={`glass-inset flex w-full flex-col items-start gap-1.5 p-3.5 text-left transition-colors ${
                      selected
                        ? "border-[var(--accent)]/50 bg-white/[0.08]"
                        : "hover:bg-white/[0.04]"
                    }`}
                  >
                    <div className="flex w-full items-center justify-between gap-2">
                      <span className="text-sm font-semibold text-[#f5f5f7]">{opt.title}</span>
                      {selected && (
                        <span className="font-mono-num rounded-full bg-white/[0.12] px-2.5 py-0.5 text-[10px] font-semibold text-[var(--accent)]">
                          {isEn ? "SELECTED" : "DIPILIH"}
                        </span>
                      )}
                    </div>
                    <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                      {opt.note}
                    </p>
                  </button>
                );
              })}
            </section>

            <div className="glass-inset flex w-full items-start gap-2.5 p-3.5">
              <Info className="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent)]" aria-hidden="true" />
              <p className="min-w-0 flex-1 text-xs leading-relaxed text-[var(--text-secondary)]">
                {snapshot
                  ? `Harga pasar dari ${snapshot.provider} (${snapshot.period_date}) & parameter susut komoditas backend.`
                  : "Parameter susut dihitung dari data komoditas backend (suhu target, Q10, dan durasi rute)."}
              </p>
            </div>
          </aside>
        </div>

        <footer className="flex flex-wrap items-center justify-between gap-2 border-t border-white/[0.08] pt-5 text-xs text-[var(--text-muted)]">
          <p className="font-medium">{labels.footerBrand}</p>
          <p>{labels.footerSource}</p>
        </footer>
      </main>
    </div>
  );
}
