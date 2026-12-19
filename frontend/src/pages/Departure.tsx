import { useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  ArrowRight,
  Calendar,
  Clock,
  MapPin,
  Package,
  Plus,
  RefreshCw,
  Ship,
  X,
} from "lucide-react";
import { postJson } from "../api/client";
import { useAllCommodityPrices } from "../api/queries";
import {
  commodityCategoryLabel,
  COPY,
  type LangCode,
} from "../components/dashboard/dashboardData";
import LintasSelect from "../components/dashboard/LintasSelect";
import LintasTopNav from "../components/dashboard/LintasTopNav";
import {
  ianaForLon,
  SELECTABLE_VEHICLES,
  timezoneForLon,
  VEHICLE_META,
} from "../components/dashboard/routeEngine";
import { useActiveCorridor } from "../components/dashboard/useActiveCorridor";
import {
  generateUniqueRef,
  useRoutePlanStore,
  type VehicleKind,
} from "../stores/useRoutePlanStore";

function fmtKg(value: number): string {
  return Math.max(0, Math.round(value)).toLocaleString("id-ID");
}

function parseKgInput(raw: string): number {
  const digits = raw.replace(/\D/g, "");
  return digits ? Number(digits) : 0;
}

function fmtRp(value: number | string): string {
  return `Rp ${Math.round(Number(value) || 0).toLocaleString("id-ID")}`;
}

export default function Departure() {
  const queryClient = useQueryClient();
  const [lang, setLang] = useState<LangCode>("ID");
  const [recordState, setRecordState] = useState<"DRAF" | "TERCATAT">("DRAF");
  const [feedback, setFeedback] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [issuedOrder, setIssuedOrder] = useState<{
    order_id: string;
    amount_idr: string;
  } | null>(null);
  const [saving, setSaving] = useState(false);

  const {
    hubs,
    commodities,
    liveShipments,
    activeLiveShipment,
    originHub,
    destHub,
    vehicle,
    requestedVehicle,
    transportPlan,
    refCode,
    weatherModel,
    timingSummary,
    effectiveDepartIso,
    effectiveEtaIso,
  } = useActiveCorridor();

  const {
    shipmentRef,
    manifest,
    setOriginCode,
    setDestCode,
    setVehicle,
    setShipmentRef,
    setDepartIso,
    setActiveShipmentId,
    setManifest,
    updateManifestLine,
    addManifestLine,
    removeManifestLine,
    saveRecordedDeparture,
  } = useRoutePlanStore();

  const pricesQuery = useAllCommodityPrices(commodities);
  const pricesByCommodity = pricesQuery.data ?? {};
  const isEn = lang === "EN";
  const labels = COPY[lang];
  const codeOnly = refCode.replace(/^ID\s+/i, "");

  const departDateObj = useMemo(() => {
    const d = new Date(effectiveDepartIso);
    return Number.isNaN(d.getTime()) ? new Date() : d;
  }, [effectiveDepartIso]);

  const dateInputVal = useMemo(() => {
    const y = departDateObj.getFullYear();
    const m = String(departDateObj.getMonth() + 1).padStart(2, "0");
    const d = String(departDateObj.getDate()).padStart(2, "0");
    return `${y}-${m}-${d}`;
  }, [departDateObj]);

  const timeInputVal = useMemo(() => {
    const h = String(departDateObj.getHours()).padStart(2, "0");
    const min = String(departDateObj.getMinutes()).padStart(2, "0");
    return `${h}:${min}`;
  }, [departDateObj]);

  const updateScheduleDate = (yyyyMmDd: string) => {
    if (!yyyyMmDd) return;
    const [y, m, d] = yyyyMmDd.split("-").map(Number);
    const next = new Date(departDateObj);
    next.setFullYear(y, m - 1, d);
    setDepartIso(next.toISOString());
  };

  const updateScheduleTime = (hhMm: string) => {
    if (!hhMm) return;
    const [h, min] = hhMm.split(":").map(Number);
    const next = new Date(departDateObj);
    next.setHours(h || 0, min || 0, 0, 0);
    setDepartIso(next.toISOString());
  };

  const totalKg = useMemo(
    () => manifest.reduce((sum, item) => sum + (item.weightKg || 0), 0),
    [manifest]
  );

  const marketHubs = useMemo(() => hubs.filter((h) => h.is_market), [hubs]);

  const loadAllCommodities = () => {
    const byId = new Map(manifest.map((m) => [m.commodityId, m]));
    setManifest(
      commodities.map((c) => {
        const existing = byId.get(c.id);
        return existing ?? { id: `m-${c.id}-${Date.now()}`, commodityId: c.id, weightKg: 2000 };
      })
    );
  };

  const handleAddRow = () => {
    const used = new Set(manifest.map((m) => m.commodityId));
    const nextCommodity = commodities.find((c) => !used.has(c.id)) ?? commodities[0];
    if (nextCommodity) addManifestLine(nextCommodity.id, 1000);
  };

  const saveDeparture = async (mode: "TERCATAT" | "DRAF") => {
    setSaveError(null);
    setFeedback(null);
    setIssuedOrder(null);

    const validManifest = manifest
      .filter((m) => m.weightKg > 0)
      .map((m) => ({ commodity_id: m.commodityId, qty_kg: String(m.weightKg) }));

    if (validManifest.length === 0) {
      setSaveError(
        isEn ? "Add at least one commodity > 0 kg." : "Isi minimal satu komoditas > 0 kg."
      );
      return;
    }

    setSaving(true);
    const cleanId = shipmentRef.trim() || generateUniqueRef();

    try {
      const res = await postJson<{
        id: string;
        ref_code: string;
        contract_id?: string | null;
        invoice?: { order_id: string; amount_idr: string } | null;
      }>("/api/shipments", {
        ref_code: cleanId,
        origin_code: originHub.code,
        dest_code: destHub.code,
        vehicle,
        departed_at: effectiveDepartIso,
        status: mode === "TERCATAT" ? "IN_TRANSIT" : "PLANNED",
        manifest: validManifest,
      });

      setRecordState(mode);
      setActiveShipmentId(res.id);
      setShipmentRef(generateUniqueRef());
      saveRecordedDeparture({
        id: res.id,
        refCode: res.ref_code,
        originCode: originHub.code,
        destCode: destHub.code,
        vehicle,
        departIso: effectiveDepartIso,
        etaIso: effectiveEtaIso,
        manifest,
        status: mode,
        createdAt: new Date().toISOString(),
      });

      if (res.invoice) {
        setIssuedOrder(res.invoice);
      }

      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["shipments"] }),
        queryClient.invalidateQueries({ queryKey: ["payments"] }),
      ]);

      setFeedback(
        mode === "TERCATAT"
          ? isEn
            ? `Departure ${res.ref_code} recorded (${fmtKg(totalKg)} kg) with Contract v1.`
            : `Keberangkatan ${res.ref_code} tercatat (${fmtKg(totalKg)} kg) beserta Kontrak v1.`
          : isEn
            ? `Draft ${res.ref_code} saved to database.`
            : `Draf ${res.ref_code} tersimpan di database.`
      );
    } catch (err) {
      setSaveError(
        err instanceof Error
          ? err.message
          : isEn
            ? "Failed to save departure to backend database."
            : "Gagal menyimpan keberangkatan ke database backend."
      );
    } finally {
      setSaving(false);
    }
  };

  const originTz = timezoneForLon(originHub.lon);
  const departDisplay = `${new Date(effectiveDepartIso).toLocaleDateString("id-ID", {
    day: "numeric",
    month: "short",
    timeZone: ianaForLon(originHub.lon),
  })} · ${new Date(effectiveDepartIso).toLocaleTimeString("id-ID", {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
    timeZone: ianaForLon(originHub.lon),
  })} ${originTz}`;

  return (
    <div className="min-h-screen w-full text-[#f5f5f7]">
      <LintasTopNav activeTab="keberangkatan" lang={lang} onChangeLang={setLang} />

      <main className="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 pb-10 pt-24 md:px-8">
        <section className="flex flex-col justify-between gap-4 lg:flex-row lg:items-end">
          <div className="flex flex-col items-start gap-2">
            <div className="flex items-center gap-2 text-xs">
              <span className="font-mono-num text-white/45">04</span>
              <span className="text-white/30">·</span>
              <span className="font-mono-num font-medium tracking-[0.08em] text-[var(--accent)]">
                {isEn ? `NEW SHIPMENT / ${codeOnly}` : `PENGIRIMAN BARU / ${codeOnly}`}
              </span>
            </div>
            <h1 className="text-3xl font-semibold leading-[1.08] tracking-[-0.03em] text-[#f5f5f7] sm:text-4xl lg:text-5xl">
              {isEn ? "Departure entry." : "Input keberangkatan."}
            </h1>
            <p className="max-w-2xl text-base leading-relaxed text-[var(--text-secondary)]">
              {isEn
                ? "Complete route, schedule, and commodity manifest from backend & crawled price catalog."
                : "Lengkapi rute, jadwal, dan manifest komoditas sebelum mencatat keberangkatan."}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 self-start lg:self-auto">
            {liveShipments.length > 0 && (
              <LintasSelect
                compact
                align="right"
                ariaLabel={isEn ? "Active tenant shipments" : "Kiriman aktif ruang kerja"}
                value={activeLiveShipment?.id ?? liveShipments[0].id}
                onChange={(id) => setActiveShipmentId(id)}
                options={liveShipments.map((s) => ({
                  value: s.id,
                  label: `${s.origin_city} → ${s.dest_city}`,
                  badge: s.ref_code,
                  sublabel: `${Math.round(Number(s.qty_kg) || 0).toLocaleString("id-ID")} kg · ${s.status}`,
                }))}
                className="min-w-[230px]"
                menuClassName="w-[300px]"
              />
            )}

            <div className="inline-flex shrink-0 items-center gap-2 rounded-full bg-white/[0.08] px-3.5 py-2 text-xs text-white/85">
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  recordState === "TERCATAT" ? "bg-emerald-400" : "bg-[var(--accent)]"
                }`}
              />
              <span className="font-mono-num">{`${recordState} · ${codeOnly}`}</span>
            </div>
          </div>
        </section>

        <div className="flex w-full flex-col items-start gap-5 lg:flex-row">
          <div className="flex min-w-0 flex-1 flex-col gap-5">
            {/* 01. Rute dan armada */}
            <section className="glass glass-spec flex w-full flex-col gap-4 p-5">
              <div className="flex items-center gap-3">
                <MapPin className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
                <div>
                  <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                    {isEn ? "01. Route and fleet" : "01. Rute dan armada"}
                  </h2>
                  <p className="text-xs text-[var(--text-secondary)]">
                    {isEn
                      ? `Select from ${hubs.length} backend hubs and transport modes.`
                      : `Pilih dari ${hubs.length} hub pelabuhan & pasar induk serta moda pengiriman.`}
                  </p>
                </div>
              </div>

              <div className="grid w-full grid-cols-1 gap-3.5 sm:grid-cols-2">
                <div className="flex flex-col gap-1.5">
                  <span className="text-xs font-medium text-white/80">
                    {isEn ? "Origin hub / port" : "Pelabuhan / hub asal"}
                  </span>
                  <LintasSelect
                    ariaLabel={isEn ? "Origin hub / port" : "Pelabuhan / hub asal"}
                    value={originHub.code}
                    onChange={(code) => {
                      if (activeLiveShipment) {
                        setDestCode(destHub.code);
                      }
                      setActiveShipmentId(null);
                      setOriginCode(code);
                    }}
                    options={hubs.map((hub) => ({
                      value: hub.code,
                      label: hub.city,
                      badge: hub.code,
                      sublabel: hub.name,
                    }))}
                    searchPlaceholder={isEn ? "Search port or hub…" : "Cari pelabuhan / hub…"}
                  />
                </div>

                <div className="flex flex-col gap-1.5">
                  <span className="text-xs font-medium text-white/80">
                    {isEn ? "Destination market" : "Pasar / pelabuhan tujuan"}
                  </span>
                  <LintasSelect
                    ariaLabel={isEn ? "Destination market" : "Pasar / pelabuhan tujuan"}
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
                      .map((hub) => ({
                        value: hub.code,
                        label: hub.city,
                        badge: hub.code,
                        sublabel: hub.name,
                      }))}
                    searchPlaceholder={isEn ? "Search destination…" : "Cari pasar tujuan…"}
                  />
                </div>
              </div>

              <div className="grid w-full grid-cols-1 gap-3.5 sm:grid-cols-2">
                <div className="flex flex-col gap-1.5">
                  <span className="text-xs font-medium text-white/80">
                    {isEn ? "Transport mode" : "Moda pengiriman"}
                  </span>
                  <LintasSelect
                    ariaLabel={isEn ? "Transport mode" : "Moda pengiriman"}
                    searchable={false}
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
                  />
                </div>

                <div className="flex flex-col gap-1.5">
                  <span className="text-xs font-medium text-white/80">
                    {isEn ? "Shipment ID" : "ID pengiriman"}
                  </span>
                  <div className="flex w-full items-center gap-2 rounded-full border border-white/10 bg-white/5 px-4 py-2 focus-within:border-white/40">
                    <input
                      type="text"
                      aria-label={isEn ? "Shipment ID" : "ID pengiriman"}
                      value={shipmentRef}
                      onChange={(e) => setShipmentRef(e.target.value)}
                      className="font-mono-num min-w-0 flex-1 bg-transparent text-sm font-medium text-white outline-none"
                    />
                    <button
                      type="button"
                      onClick={() => setShipmentRef(generateUniqueRef())}
                      title="Buat kode unik baru"
                      aria-label="Buat kode unik baru"
                      className="text-white/55 hover:text-[var(--accent)]"
                    >
                      <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                  </div>
                </div>
              </div>

              <div className="glass-inset flex flex-col gap-2 p-3.5 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="font-medium text-[#f5f5f7]">
                    {isEn ? transportPlan.reasonEn : transportPlan.reasonId}
                  </span>
                  <span className="font-mono-num rounded-full bg-white/[0.08] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--accent)]">
                    {transportPlan.distanceKm.toLocaleString("id-ID")} km · ±
                    {transportPlan.durationH} jam
                  </span>
                </div>
                <div className="flex flex-wrap items-center gap-2 text-[11px]">
                  {transportPlan.legs.map((leg, idx) => (
                    <span
                      key={`${leg.kind}-${idx}`}
                      className="inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 py-1 text-white/80"
                    >
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${
                          leg.kind === "road" ? "bg-emerald-400" : "bg-[var(--accent)]"
                        }`}
                      />
                      <span className="font-mono-num font-semibold">Leg {idx + 1}:</span>
                      <span>
                        {isEn ? leg.modeLabelEn : leg.modeLabelId} ({leg.fromLabel} →{" "}
                        {leg.toLabel} · {leg.distanceKm} km · ±{leg.durationH}j)
                      </span>
                    </span>
                  ))}
                </div>
              </div>
            </section>

            {/* 02. Jadwal keberangkatan */}
            <section className="glass glass-spec flex w-full flex-col gap-4 p-5">
              <div className="flex items-center gap-3">
                <Calendar className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
                <div>
                  <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                    {isEn ? "02. Departure schedule" : "02. Jadwal keberangkatan"}
                  </h2>
                  <p className="text-xs text-[var(--text-secondary)]">
                    {isEn
                      ? "Departure time follows the origin hub time zone."
                      : "Waktu keberangkatan mengikuti zona waktu pelabuhan asal."}
                  </p>
                </div>
              </div>

              <div className="grid w-full grid-cols-1 gap-3 sm:grid-cols-3">
                <label className="flex flex-col gap-1.5">
                  <span className="text-xs font-medium text-white/80">
                    {isEn ? "Departure date" : "Tanggal berangkat"}
                  </span>
                  <div className="flex w-full items-center gap-2 rounded-full border border-white/10 bg-white/5 px-4 py-2 focus-within:border-white/40">
                    <Calendar className="h-4 w-4 shrink-0 text-white/50" aria-hidden="true" />
                    <input
                      type="date"
                      value={dateInputVal}
                      onChange={(e) => updateScheduleDate(e.target.value)}
                      className="font-mono-num min-w-0 flex-1 bg-transparent text-xs font-medium text-white outline-none"
                    />
                  </div>
                </label>

                <label className="flex flex-col gap-1.5">
                  <span className="text-xs font-medium text-white/80">
                    {isEn ? "Departure time" : "Jam berangkat"}
                  </span>
                  <div className="flex w-full items-center gap-2 rounded-full border border-white/10 bg-white/5 px-4 py-2 focus-within:border-white/40">
                    <Clock className="h-4 w-4 shrink-0 text-white/50" aria-hidden="true" />
                    <input
                      type="time"
                      value={timeInputVal}
                      onChange={(e) => updateScheduleTime(e.target.value)}
                      className="font-mono-num min-w-0 flex-1 bg-transparent text-xs font-medium text-white outline-none"
                    />
                  </div>
                </label>

                <div className="flex flex-col gap-1.5">
                  <span className="text-xs font-medium text-white/80">
                    {isEn ? "Origin time zone" : "Zona waktu asal"}
                  </span>
                  <div className="glass-inset flex w-full items-center rounded-full px-4 py-2">
                    <span className="font-mono-num text-xs font-medium text-[#f5f5f7]">
                      {originTz === "WIB"
                        ? "WIB (UTC+7)"
                        : originTz === "WITA"
                          ? "WITA (UTC+8)"
                          : "WIT (UTC+9)"}
                    </span>
                  </div>
                </div>
              </div>
            </section>

            {/* 03. Manifest muatan */}
            <section className="glass glass-spec flex w-full flex-col gap-4 p-5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-3">
                  <Package className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
                  <div>
                    <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                      {isEn ? "03. Cargo manifest" : "03. Manifest muatan"}
                    </h2>
                    <p className="text-xs text-[var(--text-secondary)]">
                      {isEn
                        ? `${commodities.length} commodities available from backend & Bapanas/PIHPS.`
                        : `${commodities.length} komoditas tersedia dari backend & crawl Bapanas/PIHPS.`}
                    </p>
                  </div>
                </div>

                <button
                  type="button"
                  onClick={loadAllCommodities}
                  className="glass-pill glass-interactive px-3.5 py-1.5 text-xs font-medium text-[var(--accent)]"
                >
                  {isEn ? `Load all ${commodities.length}` : `Muat semua (${commodities.length})`}
                </button>
              </div>

              <div className="flex w-full flex-col gap-2">
                <div className="font-mono-num flex w-full items-center gap-2.5 text-[10px] tracking-[0.08em] text-[var(--text-muted)]">
                  <span className="min-w-0 flex-1">{isEn ? "COMMODITY" : "KOMODITAS"}</span>
                  <div className="w-[150px] shrink-0 sm:w-[192px]">
                    <span>{isEn ? "WEIGHT (KG)" : "BERAT (KG)"}</span>
                  </div>
                </div>

                {manifest.map((row) => {
                  const selectedCom =
                    commodities.find((c) => c.id === row.commodityId) ?? commodities[0];
                  const destQuote = pricesByCommodity[row.commodityId]?.prices?.find(
                    (p) => p.hub_code === destHub.code
                  );
                  const priceNum = Number(
                    destQuote?.price_per_kg ?? selectedCom?.reference_price_per_kg ?? 0
                  );
                  return (
                    <div key={row.id} className="flex w-full items-center gap-2.5">
                      <div className="min-w-0 flex-1">
                        <LintasSelect
                          ariaLabel="Pilih komoditas"
                          value={String(row.commodityId)}
                          onChange={(val) =>
                            updateManifestLine(row.id, { commodityId: Number(val) })
                          }
                          trailingText={`${fmtRp(priceNum)}/kg`}
                          options={commodities.map((c) => ({
                            value: String(c.id),
                            label: c.name,
                            group: commodityCategoryLabel(c.class, isEn),
                          }))}
                          searchPlaceholder={isEn ? "Search commodity…" : "Cari komoditas…"}
                        />
                      </div>

                      <div className="flex w-[150px] shrink-0 items-center gap-2 rounded-full border border-white/10 bg-white/5 px-3.5 py-2 focus-within:border-white/40 sm:w-[192px]">
                        <input
                          type="text"
                          inputMode="numeric"
                          aria-label="Berat komoditas dalam kg"
                          value={fmtKg(row.weightKg)}
                          onChange={(e) =>
                            updateManifestLine(row.id, { weightKg: parseKgInput(e.target.value) })
                          }
                          className="font-mono-num min-w-0 flex-1 bg-transparent text-xs font-semibold text-white outline-none"
                        />
                        <span className="shrink-0 text-xs text-white/50">kg</span>
                        {manifest.length > 1 && (
                          <button
                            type="button"
                            onClick={() => removeManifestLine(row.id)}
                            aria-label="Hapus komoditas"
                            className="text-white/45 hover:text-[var(--status-error)]"
                          >
                            <X className="h-3.5 w-3.5" aria-hidden="true" />
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>

              <div className="flex w-full flex-wrap items-center justify-between gap-3 pt-1">
                <button
                  type="button"
                  onClick={handleAddRow}
                  className="glass-pill glass-interactive inline-flex items-center gap-2 px-4 py-2 text-xs font-medium text-white"
                >
                  <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>{isEn ? "Add commodity" : "Tambah komoditas"}</span>
                </button>

                <p className="font-mono-num text-xs font-bold text-[var(--accent)]">
                  {isEn
                    ? `Total cargo: ${fmtKg(totalKg)} kg`
                    : `Total muatan: ${fmtKg(totalKg)} kg`}
                </p>
              </div>
            </section>
          </div>

          <aside className="flex w-full shrink-0 flex-col gap-5 lg:w-[376px]">
            {/* Ringkasan draf */}
            <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
              <div className="flex w-full items-center justify-between">
                <Ship className="h-5 w-5 text-[var(--accent)]" aria-hidden="true" />
                <span className="inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 py-1 text-[11px] text-white/85">
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      recordState === "TERCATAT" ? "bg-emerald-400" : "bg-[var(--accent)]"
                    }`}
                  />
                  <span className="font-mono-num">{recordState}</span>
                </span>
              </div>

              <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                {isEn ? "Departure summary" : "Ringkasan draf"}
              </h2>

              <div className="glass-inset flex flex-col divide-y divide-white/[0.06] px-3.5 py-1 text-xs">
                <div className="flex items-center justify-between gap-3 py-2.5">
                  <span className="text-[var(--text-secondary)]">{isEn ? "Origin" : "Asal"}</span>
                  <span className="truncate font-semibold text-[#f5f5f7]">
                    {originHub.city} · {originHub.name}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-3 py-2.5">
                  <span className="text-[var(--text-secondary)]">
                    {isEn ? "Destination" : "Tujuan"}
                  </span>
                  <span className="truncate font-semibold text-[#f5f5f7]">
                    {destHub.city} · {destHub.name}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-3 py-2.5">
                  <span className="text-[var(--text-secondary)]">
                    {isEn ? "Effective mode" : "Moda efektif"}
                  </span>
                  <span className="truncate font-semibold text-[#f5f5f7]">
                    {isEn ? transportPlan.summaryEn : transportPlan.summaryId}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-3 py-2.5">
                  <span className="text-[var(--text-secondary)]">
                    {isEn ? "Departure" : "Berangkat"}
                  </span>
                  <span className="font-mono-num font-semibold text-[#f5f5f7]">
                    {departDisplay}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-3 py-2.5">
                  <span className="text-[var(--text-secondary)]">
                    {isEn ? "Est. arrival" : "Estimasi tiba"}
                  </span>
                  <span className="font-mono-num font-semibold text-[#f5f5f7]">
                    {timingSummary.etaShort}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-3 py-2.5">
                  <span className="text-[var(--text-secondary)]">
                    {isEn ? "Total cargo" : "Total muatan"}
                  </span>
                  <span className="font-mono-num font-semibold text-[#f5f5f7]">
                    {isEn
                      ? `${fmtKg(totalKg)} kg · ${manifest.length} items`
                      : `${fmtKg(totalKg)} kg · ${manifest.length} komoditas`}
                  </span>
                </div>
              </div>
            </section>

            <section className="glass glass-spec flex w-full flex-col gap-2 border-amber-400/25 p-5">
              <div className="flex w-full items-center gap-2">
                <AlertTriangle className="h-4 w-4 shrink-0 text-amber-400" aria-hidden="true" />
                <h2 className="text-sm font-semibold text-amber-300">{weatherModel.alertTitle}</h2>
              </div>
              <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                {weatherModel.alertDesc}
              </p>
            </section>

            <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
              <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                {isEn ? "Save departure" : "Simpan keberangkatan"}
              </h2>
              <p className="text-xs text-[var(--text-secondary)]">
                {isEn
                  ? "Recording departure automatically generates Contract v1 and a DP invoice."
                  : "Mencatat keberangkatan otomatis menerbitkan Kontrak v1 dan tagihan DP."}
              </p>

              <button
                type="button"
                disabled={saving}
                onClick={() => saveDeparture("TERCATAT")}
                className="flex w-full items-center justify-center gap-2 rounded-full bg-white px-5 py-2.5 text-sm font-semibold text-black transition-colors hover:bg-white/90 disabled:opacity-60"
              >
                <span>
                  {saving
                    ? isEn
                      ? "Saving…"
                      : "Menyimpan…"
                    : isEn
                      ? "Record departure"
                      : "Catat keberangkatan"}
                </span>
                <ArrowRight className="h-4 w-4" aria-hidden="true" />
              </button>

              <button
                type="button"
                disabled={saving}
                onClick={() => saveDeparture("DRAF")}
                className="glass-pill glass-interactive flex w-full items-center justify-center px-5 py-2.5 text-sm font-medium text-white disabled:opacity-60"
              >
                <span>{isEn ? "Save as draft" : "Simpan sebagai draf"}</span>
              </button>

              {saveError && (
                <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2.5 text-xs font-medium text-[var(--status-error)]">
                  {saveError}
                </p>
              )}

              {feedback && (
                <div className="glass-inset flex flex-col gap-2 border-emerald-400/35 px-3.5 py-3 text-xs font-medium text-emerald-300">
                  <span>{feedback}</span>
                  {issuedOrder && (
                    <span className="font-mono-num text-[11px] text-[#f5f5f7]">
                      Invoice DP: {issuedOrder.order_id} · {fmtRp(issuedOrder.amount_idr)}
                    </span>
                  )}
                  <div className="flex flex-wrap items-center gap-3 pt-0.5">
                    <Link to="/cuaca" className="font-semibold text-[var(--accent)] underline">
                      {isEn ? "Track route →" : "Pantau rute →"}
                    </Link>
                    <Link to="/invoice" className="font-semibold text-white underline">
                      {isEn ? "Pay invoice →" : "Bayar invoice →"}
                    </Link>
                  </div>
                </div>
              )}
            </section>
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
