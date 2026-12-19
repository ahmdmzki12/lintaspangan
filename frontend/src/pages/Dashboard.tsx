import { useEffect, useMemo, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { Calendar, ChevronDown, Plus, RefreshCw, Search, TrendingUp, X } from "lucide-react";
import { parseBmkgQuake } from "../api/bmkg";
import {
  refreshMarketPrices,
  useAllCommodityPrices,
  useBmkgQuake,
} from "../api/queries";
import {
  commodityCategoryLabel,
  COPY,
  type LangCode,
} from "../components/dashboard/dashboardData";
import ForecastPanel from "../components/dashboard/ForecastPanel";
import LintasSelect from "../components/dashboard/LintasSelect";
import LintasTopNav from "../components/dashboard/LintasTopNav";
import RouteWeatherMap from "../components/dashboard/RouteWeatherMap";
import ShipmentSummary from "../components/dashboard/ShipmentSummary";
import { useActiveCorridor } from "../components/dashboard/useActiveCorridor";
import {
  SELECTABLE_VEHICLES,
  VEHICLE_META,
} from "../components/dashboard/routeEngine";
import { priceSourceLabel } from "../lib/format";
import { useRoutePlanStore, type VehicleKind } from "../stores/useRoutePlanStore";

export default function Dashboard() {
  const queryClient = useQueryClient();
  const [lang, setLang] = useState<LangCode>("ID");
  const [routeMenuOpen, setRouteMenuOpen] = useState(false);
  const [activeDay, setActiveDay] = useState("all");
  const [weatherActive, setWeatherActive] = useState(true);
  const [selectedWaypointId, setSelectedWaypointId] = useState<string>("corridor-2");
  const [selectedPriceCommodityId, setSelectedPriceCommodityId] = useState<number>(1);
  const [priceSearch, setPriceSearch] = useState("");
  const [priceSort, setPriceSort] = useState<"high" | "low" | "az">("high");
  const [showAllPrices, setShowAllPrices] = useState(false);
  const [refreshingPrices, setRefreshingPrices] = useState(false);

  const routeMenuRef = useRef<HTMLDivElement>(null);

  const {
    hubs,
    commodities,
    liveShipments,
    activeLiveShipment,
    snapshot,
    originHub,
    destHub,
    vehicle,
    requestedVehicle,
    transportPlan,
    routeGeoCoords,
    refCode,
    stats,
    weatherModel,
    cargoSummary,
    timingSummary,
  } = useActiveCorridor();

  const { setOriginCode, setDestCode, setVehicle, setActiveShipmentId } = useRoutePlanStore();
  const quakeQuery = useBmkgQuake();
  const allPricesQuery = useAllCommodityPrices(commodities);
  const quakeAlert = useMemo(() => parseBmkgQuake(quakeQuery.data?.gempa), [quakeQuery.data]);

  const activePriceBoard = allPricesQuery.data?.[selectedPriceCommodityId];

  const handleRefreshPrices = async () => {
    setRefreshingPrices(true);
    try {
      await refreshMarketPrices();
      await queryClient.invalidateQueries({ queryKey: ["all-commodity-prices"] });
    } catch {
      /* backend offline */
    } finally {
      setRefreshingPrices(false);
    }
  };

  const selectedWaypoint = useMemo(() => {
    return (
      weatherModel.waypoints.find((w) => w.id === selectedWaypointId) ??
      weatherModel.waypoints[2] ??
      weatherModel.waypoints[0]
    );
  }, [weatherModel.waypoints, selectedWaypointId]);

  useEffect(() => {
    const handleOutside = (event: MouseEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("[data-lintas-select-portal]")) return;
      if (routeMenuRef.current && !routeMenuRef.current.contains(event.target as Node)) {
        setRouteMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handleOutside);
    return () => document.removeEventListener("mousedown", handleOutside);
  }, []);

  const labels = COPY[lang];
  const isEn = lang === "EN";

  const marketHubs = useMemo(() => hubs.filter((h) => h.is_market), [hubs]);

  return (
    <div className="min-h-screen w-full text-[#f5f5f7]">
      <LintasTopNav activeTab="dasbor" lang={lang} onChangeLang={setLang} />

      <main className="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 pb-10 pt-24 md:px-8">
        <section className="flex flex-col justify-between gap-5 lg:flex-row lg:items-end">
          <div className="flex flex-col items-start gap-2">
            <div className="flex items-center gap-2 text-xs">
              <span className="font-mono-num text-white/45">01</span>
              <span className="text-white/30">·</span>
              <span className="font-medium tracking-[0.08em] text-[var(--accent)]">
                {labels.eyebrow}
              </span>
            </div>
            <h1 className="text-3xl font-semibold leading-[1.08] tracking-[-0.03em] text-[#f5f5f7] sm:text-4xl lg:text-5xl">
              {labels.heroTitle}
            </h1>
            <p className="max-w-2xl text-base leading-relaxed text-[var(--text-secondary)]">
              {isEn
                ? `Monitoring ${commodities.length} food commodities across ${hubs.length} ports and wholesale markets.`
                : `Pantau ${commodities.length} komoditas pangan di ${hubs.length} pelabuhan & pasar induk serta cuaca rute.`}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <div ref={routeMenuRef} className="relative">
              <button
                type="button"
                onClick={() => setRouteMenuOpen((v) => !v)}
                className="glass-pill glass-interactive flex items-center gap-2.5 px-4 py-2.5 text-xs font-medium text-[#f5f5f7] md:text-sm"
              >
                <Calendar className="h-4 w-4 text-[var(--accent)]" aria-hidden="true" />
                <span className="whitespace-nowrap">
                  {originHub.city} → {destHub.city} · {timingSummary.dateRangeLabel}
                </span>
                <ChevronDown className="h-3.5 w-3.5 text-white/60" aria-hidden="true" />
              </button>

              {routeMenuOpen && (
                <div className="glass-strong absolute right-0 top-full z-50 mt-2 w-[360px] overflow-visible rounded-[22px] p-3">
                  {liveShipments.length > 0 && (
                    <div className="mb-2 border-b border-white/[0.08] pb-2">
                      <p className="font-mono-num px-2 py-1 text-[10px] font-bold tracking-[0.08em] text-[var(--accent)]">
                        {isEn ? "ACTIVE BACKEND SHIPMENTS" : "KIRIMAN AKTIF BACKEND"}
                      </p>
                      {liveShipments.map((sh) => (
                        <button
                          key={sh.id}
                          type="button"
                          onClick={() => {
                            setActiveShipmentId(sh.id);
                            setRouteMenuOpen(false);
                          }}
                          className={
                            activeLiveShipment?.id === sh.id
                              ? "flex w-full items-center justify-between rounded-xl bg-white/15 px-3 py-2 text-left text-xs font-semibold text-white"
                              : "flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-xs font-medium text-white/80 hover:bg-white/10"
                          }
                        >
                          <span>
                            {sh.origin_city} → {sh.dest_city}
                          </span>
                          <span className="font-mono-num text-[10px] text-white/55">
                            {sh.ref_code}
                          </span>
                        </button>
                      ))}
                    </div>
                  )}

                  <div className="grid grid-cols-2 gap-2 px-0.5 py-1">
                    <div className="flex flex-col gap-1">
                      <span className="font-mono-num text-[10px] text-[var(--text-muted)]">
                        {isEn ? "ORIGIN HUB" : "HUB ASAL"}
                      </span>
                      <LintasSelect
                        compact
                        ariaLabel={isEn ? "Origin hub" : "Hub asal"}
                        value={originHub.code}
                        onChange={(code) => {
                          if (activeLiveShipment) {
                            setDestCode(destHub.code);
                          }
                          setActiveShipmentId(null);
                          setOriginCode(code);
                          setSelectedWaypointId("corridor-2");
                        }}
                        options={hubs.map((h) => ({
                          value: h.code,
                          label: h.city,
                          badge: h.code,
                          sublabel: h.name,
                        }))}
                        searchPlaceholder={isEn ? "Search city…" : "Cari kota…"}
                        menuClassName="w-[280px]"
                      />
                    </div>
                    <div className="flex flex-col gap-1">
                      <span className="font-mono-num text-[10px] text-[var(--text-muted)]">
                        {isEn ? "DEST HUB" : "HUB TUJUAN"}
                      </span>
                      <LintasSelect
                        compact
                        align="right"
                        ariaLabel={isEn ? "Destination hub" : "Hub tujuan"}
                        value={destHub.code}
                        onChange={(code) => {
                          if (activeLiveShipment) {
                            setOriginCode(originHub.code);
                          }
                          setActiveShipmentId(null);
                          setDestCode(code);
                          setSelectedWaypointId("corridor-2");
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
                        menuClassName="w-[280px]"
                      />
                    </div>
                  </div>

                  <div className="mt-1.5 flex flex-col gap-1 px-0.5 pb-1">
                    <span className="font-mono-num text-[10px] text-[var(--text-muted)]">
                      {isEn ? "TRANSPORT MODE" : "MODA TRANSPORTASI"}
                    </span>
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
                        setSelectedWaypointId("corridor-2");
                      }}
                      options={SELECTABLE_VEHICLES.map((key) => ({
                        value: key,
                        label: isEn ? VEHICLE_META[key].labelEn : VEHICLE_META[key].labelId,
                        sublabel: isEn ? VEHICLE_META[key].hintEn : VEHICLE_META[key].hintId,
                      }))}
                      menuClassName="w-[320px]"
                    />
                    <p className="px-1 pt-0.5 text-[11px] text-[var(--accent)]">
                      {isEn ? transportPlan.reasonEn : transportPlan.reasonId}
                    </p>
                  </div>
                </div>
              )}
            </div>

            <Link
              to="/alokasi"
              className="flex items-center gap-2 rounded-full bg-white px-5 py-2.5 text-xs font-semibold text-black transition-colors hover:bg-white/90 md:text-sm"
            >
              <Plus className="h-4 w-4" aria-hidden="true" />
              <span className="whitespace-nowrap">{labels.planRoute}</span>
            </Link>
          </div>
        </section>

        <div className="flex flex-col items-start gap-5 lg:flex-row">
          <RouteWeatherMap
            origin={originHub}
            dest={destHub}
            vehicle={vehicle}
            legs={transportPlan.legs}
            routeGeoCoords={routeGeoCoords}
            routeSubtitle={`${originHub.city} → ${destHub.city} · ${isEn ? transportPlan.summaryEn : transportPlan.summaryId}`}
            waypoints={weatherModel.waypoints}
            selectedWaypoint={selectedWaypoint}
            onSelectWaypoint={(id) => {
              setSelectedWaypointId(id);
              setActiveDay("all");
            }}
            weatherActive={weatherActive}
            onToggleWeather={() => setWeatherActive((v) => !v)}
            quakeAlert={quakeAlert}
            labels={labels}
          />

          <ForecastPanel
            waypoints={weatherModel.waypoints}
            dayTabs={weatherModel.dayTabs}
            activeDay={activeDay}
            onChangeDay={setActiveDay}
            selectedWaypointId={selectedWaypoint.id}
            onSelectWaypoint={setSelectedWaypointId}
            alertTitle={weatherModel.alertTitle}
            alertDesc={weatherModel.alertDesc}
            hasBmkgLive={weatherModel.hasBmkgLive}
            labels={labels}
          />
        </div>

        <ShipmentSummary
          refCode={refCode}
          routeTitle={`${originHub.city} → ${destHub.city}`}
          portDetail={`${originHub.name} → ${destHub.name}`}
          cargoHeadline={cargoSummary.headline}
          cargoDetail={cargoSummary.detail}
          transportMode={isEn ? transportPlan.summaryEn : transportPlan.summaryId}
          modeKind={
            transportPlan.isLandOnly
              ? "road"
              : transportPlan.isMultimodal
                ? "multimodal"
                : "sea"
          }
          distanceDetail={
            transportPlan.isLandOnly
              ? isEn
                ? `Est. ${stats.distanceKm.toLocaleString("id-ID")} km · Overland (no sea crossing)`
                : `Estimasi darat ${stats.distanceKm.toLocaleString("id-ID")} km · Tanpa penyeberangan`
              : transportPlan.isMultimodal
                ? isEn
                  ? `${stats.distanceKm.toLocaleString("id-ID")} km (${transportPlan.roadKm} km road + ${transportPlan.seaKm} km sea)`
                  : `${stats.distanceKm.toLocaleString("id-ID")} km (Darat ${transportPlan.roadKm} km + Laut ${transportPlan.seaKm} km)`
                : isEn
                  ? `Est. ${stats.distanceKm.toLocaleString("id-ID")} km (${stats.nauticalMiles} nm)`
                  : `Estimasi jarak ${stats.distanceKm.toLocaleString("id-ID")} km (${stats.nauticalMiles} mil laut)`
          }
          etaHeadline={timingSummary.etaHeadline}
          etaDetail={timingSummary.etaDetail}
          labels={labels}
        />

        {/* Regional Market Prices synced to Backend DB & Bapanas */}
        <section className="glass glass-spec flex w-full flex-col gap-4 p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <TrendingUp className="h-5 w-5 text-[var(--accent)]" aria-hidden="true" />
              <div>
                <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                  {isEn ? "Regional market prices" : "Harga pasar regional"}
                </h2>
                <p className="text-xs text-[var(--text-secondary)]">
                  {isEn
                    ? "Verified regional quotes from backend PostgreSQL & Bapanas/PIHPS snapshots."
                    : "Kutipan harga pasar per kota dari database backend & snapshot Bapanas/PIHPS."}
                </p>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <LintasSelect
                compact
                ariaLabel={isEn ? "Select commodity" : "Pilih komoditas"}
                value={String(selectedPriceCommodityId)}
                onChange={(v) => setSelectedPriceCommodityId(Number(v))}
                options={commodities.map((c) => ({
                  value: String(c.id),
                  label: c.name,
                  group: commodityCategoryLabel(c.class, isEn),
                }))}
                className="min-w-[210px]"
                menuClassName="w-[290px]"
              />
              <button
                type="button"
                disabled={refreshingPrices}
                onClick={handleRefreshPrices}
                className="glass-pill glass-interactive inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-medium text-white disabled:opacity-50"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${refreshingPrices ? "animate-spin" : ""}`}
                  aria-hidden="true"
                />
                <span>
                  {refreshingPrices
                    ? isEn
                      ? "Refreshing…"
                      : "Menarik data…"
                    : isEn
                      ? "Refresh prices"
                      : "Tarik ulang"}
                </span>
              </button>
            </div>
          </div>

          {/* Price Board Stats, Search, Sort & Cards */}
          {(() => {
            const allRows = activePriceBoard?.prices ?? [];
            const numPrices = allRows
              .map((r) => ({ row: r, price: Math.round(Number(r.price_per_kg) || 0) }))
              .filter((x) => x.price > 0);
            const sortedAsc = [...numPrices].sort((a, b) => a.price - b.price);
            const minItem = sortedAsc[0];
            const maxItem = sortedAsc[sortedAsc.length - 1];
            const avgPrice =
              numPrices.length > 0
                ? Math.round(numPrices.reduce((s, x) => s + x.price, 0) / numPrices.length)
                : 0;
            const spread = minItem && maxItem ? maxItem.price - minItem.price : 0;

            const q = priceSearch.trim().toLowerCase();
            const filtered = allRows.filter(
              (r) =>
                !q ||
                r.hub_city.toLowerCase().includes(q) ||
                r.hub_code.toLowerCase().includes(q)
            );
            const sorted = [...filtered].sort((a, b) => {
              const pa = Number(a.price_per_kg) || 0;
              const pb = Number(b.price_per_kg) || 0;
              if (priceSort === "high") return pb - pa;
              if (priceSort === "low") return pa - pb;
              return a.hub_city.localeCompare(b.hub_city, "id");
            });
            const visible = q || showAllPrices ? sorted : sorted.slice(0, 8);
            const hiddenCount = Math.max(0, sorted.length - visible.length);

            return (
              <>
                {/* Arbitrage summary micro-strip */}
                {minItem && maxItem && (
                  <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                    <div className="glass-inset px-3.5 py-2">
                      <span className="font-mono-num block text-[10px] text-[var(--text-muted)]">
                        {isEn ? "LOWEST" : "TERMURAH"}
                      </span>
                      <p className="font-mono-num mt-0.5 text-xs font-bold text-emerald-400">
                        Rp {minItem.price.toLocaleString("id-ID")}
                        <span className="ml-1.5 font-sans text-[10px] font-normal text-white/60">
                          {minItem.row.hub_city}
                        </span>
                      </p>
                    </div>
                    <div className="glass-inset px-3.5 py-2">
                      <span className="font-mono-num block text-[10px] text-[var(--text-muted)]">
                        {isEn ? "AVERAGE" : "RATA-RATA"}
                      </span>
                      <p className="font-mono-num mt-0.5 text-xs font-bold text-white">
                        Rp {avgPrice.toLocaleString("id-ID")}
                      </p>
                    </div>
                    <div className="glass-inset px-3.5 py-2">
                      <span className="font-mono-num block text-[10px] text-[var(--text-muted)]">
                        {isEn ? "HIGHEST" : "TERMAHAL"}
                      </span>
                      <p className="font-mono-num mt-0.5 text-xs font-bold text-[var(--accent)]">
                        Rp {maxItem.price.toLocaleString("id-ID")}
                        <span className="ml-1.5 font-sans text-[10px] font-normal text-white/60">
                          {maxItem.row.hub_city}
                        </span>
                      </p>
                    </div>
                    <div className="glass-inset px-3.5 py-2">
                      <span className="font-mono-num block text-[10px] text-[var(--text-muted)]">
                        {isEn ? "SPREAD" : "SELISIH (PELUANG)"}
                      </span>
                      <p className="font-mono-num mt-0.5 text-xs font-bold text-amber-300">
                        +Rp {spread.toLocaleString("id-ID")}/kg
                      </p>
                    </div>
                  </div>
                )}

                {/* Search + Sort Controls */}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="relative w-full max-w-[260px]">
                    <Search
                      className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-white/40"
                      aria-hidden="true"
                    />
                    <input
                      type="text"
                      value={priceSearch}
                      onChange={(e) => setPriceSearch(e.target.value)}
                      placeholder={isEn ? "Search city or code…" : "Cari kota atau kode…"}
                      className="w-full rounded-full border border-white/10 bg-white/[0.04] py-1.5 pl-8 pr-7 text-xs text-white outline-none placeholder:text-white/40 focus:border-white/30"
                    />
                    {priceSearch && (
                      <button
                        type="button"
                        aria-label="Hapus pencarian kota"
                        onClick={() => setPriceSearch("")}
                        className="absolute right-2.5 top-1/2 -translate-y-1/2 text-white/45 hover:text-white"
                      >
                        <X className="h-3 w-3" />
                      </button>
                    )}
                  </div>

                  <div className="inline-flex rounded-full border border-white/10 bg-white/[0.03] p-0.5">
                    {(
                      [
                        { id: "high", label: isEn ? "Highest" : "Termahal" },
                        { id: "low", label: isEn ? "Lowest" : "Termurah" },
                        { id: "az", label: "A–Z" },
                      ] as const
                    ).map((opt) => (
                      <button
                        key={opt.id}
                        type="button"
                        onClick={() => setPriceSort(opt.id)}
                        className={`rounded-full px-3 py-1 text-[11px] font-medium transition-colors ${
                          priceSort === opt.id
                            ? "bg-[var(--accent)] text-[#06131c]"
                            : "text-white/70 hover:text-white"
                        }`}
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>

                {/* Cards Grid */}
                {visible.length === 0 ? (
                  <p className="glass-inset py-6 text-center text-xs text-[var(--text-muted)]">
                    {isEn ? "No matching cities found." : "Tidak ada kota yang cocok."}
                  </p>
                ) : (
                  <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
                    {visible.map((row) => {
                      const isOrigin = row.hub_code === originHub.code;
                      const isDest = row.hub_code === destHub.code;
                      return (
                        <div
                          key={row.hub_code}
                          className={`glass-inset flex items-center justify-between gap-2 px-3.5 py-2.5 ${
                            isOrigin || isDest ? "border-[var(--accent)]/40 bg-[var(--accent)]/[0.06]" : ""
                          }`}
                        >
                          <div className="min-w-0">
                            <p className="flex items-center gap-1.5 truncate text-xs font-semibold text-[#f5f5f7]">
                              <span className="truncate">{row.hub_city}</span>
                              <span className="font-mono-num shrink-0 text-[10px] text-[var(--text-muted)]">
                                {row.hub_code}
                              </span>
                              {(isOrigin || isDest) && (
                                <span className="font-mono-num shrink-0 rounded bg-[var(--accent)]/20 px-1 py-0.5 text-[9px] font-bold text-[var(--accent)]">
                                  {isOrigin ? "ASAL" : "TUJUAN"}
                                </span>
                              )}
                            </p>
                            <p className="font-mono-num text-[10px] text-[var(--text-secondary)]">
                              {priceSourceLabel(row.source, row.provider, isEn)} · {row.price_date}
                            </p>
                          </div>
                          <span className="font-mono-num shrink-0 text-xs font-bold text-[var(--accent)]">
                            Rp {Math.round(Number(row.price_per_kg) || 0).toLocaleString("id-ID")}
                          </span>
                        </div>
                      );
                    })}
                  </div>
                )}

                {!q && sorted.length > 8 && (
                  <div className="flex justify-center pt-1">
                    <button
                      type="button"
                      onClick={() => setShowAllPrices((v) => !v)}
                      className="rounded-full border border-white/12 bg-white/[0.04] px-4 py-1.5 text-xs font-medium text-white/85 transition-colors hover:border-white/25 hover:bg-white/[0.08]"
                    >
                      {showAllPrices
                        ? isEn
                          ? "Show compact (8)"
                          : "Tampilkan ringkas (8 kota)"
                        : isEn
                          ? `Show all (${sorted.length} cities)`
                          : `Tampilkan semua (${hiddenCount} kota lainnya)`}
                    </button>
                  </div>
                )}
              </>
            );
          })()}
        </section>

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
