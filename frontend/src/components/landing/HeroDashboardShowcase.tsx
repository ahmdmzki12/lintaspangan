import { useEffect, useRef } from "react";
import maplibregl from "maplibre-gl";
import "maplibre-gl/dist/maplibre-gl.css";
import {
  AlertTriangle,
  ArrowRight,
  CloudRain,
  LayoutDashboard,
  Lock,
  Package,
  Send,
  ShieldCheck,
  TrendingUp,
} from "lucide-react";
import BrandIcon from "../BrandIcon";
import ReceiptRpIcon from "../dashboard/ReceiptRpIcon";

export type ShowcaseMode = "pre_dispatch" | "in_transit";

interface Props {
  mode: ShowcaseMode;
  onChangeMode: (mode: ShowcaseMode) => void;
}

const VECTOR_STYLE = "https://tiles.openfreemap.org/styles/liberty";

const SHOWCASE_DATA: Record<
  ShowcaseMode,
  {
    urlPath: string;
    badge: string;
    routeLabel: string;
    commodityLabel: string;
    origin: { code: string; city: string; coords: [number, number] };
    dest: { code: string; city: string; coords: [number, number] };
    routeCoords: [number, number][];
    altCoords?: [number, number][];
    altLabel?: string;
    weatherTitle: string;
    weatherDesc: string;
    weatherMeta: string;
    alertTitle: string;
    alertDesc: string;
    alertTone: "sky" | "amber";
    kpis: { label: string; value: string; hint: string; accent?: boolean }[];
    prices: { city: string; code: string; price: string; tag?: "ASAL" | "TUJUAN" | "ALIH" }[];
    spread: string;
    footer: string;
  }
> = {
  pre_dispatch: {
    urlPath: "lintaspangan.id/dashboard",
    badge: "MODE 1 · PRE-DISPATCH",
    routeLabel: "Surabaya → Makassar",
    commodityLabel: "Cabai rawit merah · 8,4 ton · Reefer 6°C",
    origin: { code: "SUB", city: "Surabaya", coords: [112.75, -7.25] },
    dest: { code: "MKS", city: "Makassar", coords: [119.43, -5.14] },
    routeCoords: [
      [112.75, -7.25],
      [114.4, -6.55],
      [116.8, -5.75],
      [119.43, -5.14],
    ],
    weatherTitle: "PERAIRAN LAUT JAWA",
    weatherDesc: "Cerah Berawan · 25%",
    weatherMeta: "14.00 WITA · 29°C · Gel. 1,1 m",
    alertTitle: "Prakiraan BMKG Aman",
    alertDesc: "Koridor Surabaya → Makassar tenang hingga 72 jam ke depan. Layak diberangkatkan.",
    alertTone: "sky",
    kpis: [
      { label: "Untung bersih", value: "+Rp 64,2 jt", hint: "+Rp 18,4 jt vs asal", accent: true },
      { label: "Susut bobot", value: "2,1%", hint: "Kurva Q10 · 6°C" },
      { label: "Umur simpan", value: "9,4 hari", hint: "Batas aman > 2 hr" },
    ],
    prices: [
      { city: "Surabaya", code: "SUB", price: "Rp 44.800", tag: "ASAL" },
      { city: "Semarang", code: "SMG", price: "Rp 46.500" },
      { city: "Balikpapan", code: "BPN", price: "Rp 51.200" },
      { city: "Makassar", code: "MKS", price: "Rp 56.000", tag: "TUJUAN" },
    ],
    spread: "+Rp 11.200/kg",
    footer: "KM Logistik Nusantara · Harga Bapanas + PIHPS BI · HITL Gate Siap",
  },
  in_transit: {
    urlPath: "lintaspangan.id/weather",
    badge: "MODE 2 · IN-TRANSIT RESCUE",
    routeLabel: "Bitung → Balikpapan",
    commodityLabel: "Ikan cakalang · 6,0 ton · Alih rute aktif",
    origin: { code: "BTG", city: "Bitung", coords: [125.18, 1.44] },
    dest: { code: "BPN", city: "Balikpapan", coords: [116.85, -1.24] },
    routeCoords: [
      [125.18, 1.44],
      [121.6, 2.05],
      [118.4, 0.25],
      [116.85, -1.24],
    ],
    altCoords: [
      [125.18, 1.44],
      [126.4, -1.1],
      [128.18, -3.69],
    ],
    altLabel: "Rute awal (Ambon)",
    weatherTitle: "SELAT MAKASSAR",
    weatherDesc: "Hujan Sedang · 70%",
    weatherMeta: "09.30 WITA · 26°C · Gel. 3,2 m",
    alertTitle: "Waspada Gelombang 3,2 m",
    alertDesc: "Alihkan muatan ke Balikpapan untuk menyelamatkan Rp 38,5 jt nilai kargo.",
    alertTone: "amber",
    kpis: [
      { label: "Nilai selamat", value: "+Rp 41,8 jt", hint: "Hemat Rp 38,5 jt", accent: true },
      { label: "Susut bobot", value: "5,6%", hint: "vs 14,8% rute awal" },
      { label: "Umur simpan", value: "5,2 hari", hint: "Masuk pasar segar" },
    ],
    prices: [
      { city: "Bitung", code: "BTG", price: "Rp 36.200", tag: "ASAL" },
      { city: "Ambon", code: "AMQ", price: "Rp 38.900" },
      { city: "Makassar", code: "MKS", price: "Rp 42.400" },
      { city: "Balikpapan", code: "BPN", price: "Rp 46.800", tag: "ALIH" },
    ],
    spread: "+Rp 10.600/kg",
    footer: "Audit HITL aktif · Revisi kontrak v2 menunggu persetujuan operator",
  },
};

const NAV_ITEMS = [
  { label: "Dasbor", Icon: LayoutDashboard, key: "dashboard" },
  { label: "Cuaca", Icon: CloudRain, key: "weather" },
  { label: "Alokasi", Icon: Package, key: "allocation" },
  { label: "Keberangkatan", Icon: Send, key: "departure" },
  { label: "Invoice", Icon: ReceiptRpIcon, key: "invoice" },
] as const;

export default function HeroDashboardShowcase({ mode, onChangeMode }: Props) {
  const data = SHOWCASE_DATA[mode];
  const mapElRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<maplibregl.Map | null>(null);
  const markersRef = useRef<maplibregl.Marker[]>([]);
  const readyRef = useRef(false);

  // Initialize non-scrolling crisp MapLibre vector showcase map once
  useEffect(() => {
    const el = mapElRef.current;
    if (!el) return;

    const map = new maplibregl.Map({
      container: el,
      style: VECTOR_STYLE,
      center: [117.0, -3.2],
      zoom: 4.5,
      interactive: false,
      attributionControl: false,
    });

    map.on("style.load", () => {
      map.addSource("hero-route", {
        type: "geojson",
        data: { type: "FeatureCollection", features: [] },
      });
      map.addSource("hero-alt", {
        type: "geojson",
        data: { type: "FeatureCollection", features: [] },
      });
      map.addLayer({
        id: "hero-alt-line",
        type: "line",
        source: "hero-alt",
        layout: { "line-cap": "round", "line-join": "round" },
        paint: {
          "line-color": "#f59e0b",
          "line-width": 2.5,
          "line-dasharray": [2.2, 2],
          "line-opacity": 0.9,
        },
      });
      map.addLayer({
        id: "hero-route-casing",
        type: "line",
        source: "hero-route",
        layout: { "line-cap": "round", "line-join": "round" },
        paint: { "line-color": "#ffffff", "line-width": 6.5, "line-opacity": 0.95 },
      });
      map.addLayer({
        id: "hero-route-line",
        type: "line",
        source: "hero-route",
        layout: { "line-cap": "round", "line-join": "round" },
        paint: { "line-color": "#0284c7", "line-width": 3.25 },
      });
      readyRef.current = true;
      updateMapData(map, SHOWCASE_DATA[mode]);
    });

    const observer = new ResizeObserver(() => map.resize());
    observer.observe(el);
    mapRef.current = map;

    return () => {
      observer.disconnect();
      for (const m of markersRef.current) m.remove();
      markersRef.current = [];
      readyRef.current = false;
      map.remove();
      mapRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function updateMapData(map: maplibregl.Map, active: (typeof SHOWCASE_DATA)[ShowcaseMode]) {
    (map.getSource("hero-route") as maplibregl.GeoJSONSource | undefined)?.setData({
      type: "FeatureCollection",
      features: [
        {
          type: "Feature",
          properties: {},
          geometry: { type: "LineString", coordinates: active.routeCoords },
        },
      ],
    });

    (map.getSource("hero-alt") as maplibregl.GeoJSONSource | undefined)?.setData({
      type: "FeatureCollection",
      features: active.altCoords
        ? [
            {
              type: "Feature",
              properties: {},
              geometry: { type: "LineString", coordinates: active.altCoords },
            },
          ]
        : [],
    });

    for (const m of markersRef.current) m.remove();
    const created: maplibregl.Marker[] = [];

    const mkPill = (num: string, city: string, numColor: string) => {
      const root = document.createElement("div");
      root.innerHTML = `<span class="flex items-center gap-1.5 whitespace-nowrap rounded-full border border-slate-200 bg-white px-2.5 py-1 text-[11px] font-semibold text-slate-900 shadow-md"><span class="font-mono-num text-[10px] font-bold ${numColor}">${num}</span><span>${city}</span></span>`;
      return root;
    };

    const mkDot = (color: string) => {
      const root = document.createElement("div");
      root.innerHTML = `<span class="block h-3.5 w-3.5 rounded-full border-2 border-white ${color} shadow-md"></span>`;
      return root;
    };

    created.push(
      new maplibregl.Marker({ element: mkDot("bg-sky-500"), anchor: "center" })
        .setLngLat(active.origin.coords)
        .addTo(map),
      new maplibregl.Marker({
        element: mkPill("01", active.origin.city, "text-sky-600"),
        anchor: "top",
        offset: [0, 10],
      })
        .setLngLat(active.origin.coords)
        .addTo(map),
      new maplibregl.Marker({ element: mkDot("bg-emerald-500"), anchor: "center" })
        .setLngLat(active.dest.coords)
        .addTo(map),
      new maplibregl.Marker({
        element: mkPill("02", active.dest.city, "text-emerald-600"),
        anchor: "top",
        offset: [0, 10],
      })
        .setLngLat(active.dest.coords)
        .addTo(map)
    );

    if (active.altCoords) {
      const end = active.altCoords[active.altCoords.length - 1];
      const badge = document.createElement("div");
      badge.innerHTML = `<span class="font-mono-num flex items-center gap-1 whitespace-nowrap rounded-full border border-amber-500/60 bg-amber-950/90 px-2 py-0.5 text-[9px] font-bold text-amber-200 shadow-md"><span class="h-1.5 w-1.5 rounded-full bg-amber-400"></span>BADAI 3,2m</span>`;
      created.push(new maplibregl.Marker({ element: badge, anchor: "center" }).setLngLat(end).addTo(map));
    }

    markersRef.current = created;

    const bounds = new maplibregl.LngLatBounds();
    for (const c of active.routeCoords) bounds.extend(c);
    if (active.altCoords) for (const c of active.altCoords) bounds.extend(c);

    map.fitBounds(bounds, {
      padding: { top: 56, bottom: 56, left: 64, right: 64 },
      maxZoom: 6.2,
      duration: 600,
    });
  }

  useEffect(() => {
    const map = mapRef.current;
    if (!map || !readyRef.current) return;
    updateMapData(map, data);
  }, [data]);

  const activeNavKey = mode === "pre_dispatch" ? "dashboard" : "weather";

  return (
    <div className="overflow-hidden rounded-2xl border border-white/[0.1] bg-[#0b0d12] shadow-2xl shadow-black/50">
      {/* Browser Frame Chrome */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/[0.08] bg-[#10131a] px-4 py-2.5">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-1.5" aria-hidden="true">
            <span className="h-2.5 w-2.5 rounded-full bg-white/15" />
            <span className="h-2.5 w-2.5 rounded-full bg-white/15" />
            <span className="h-2.5 w-2.5 rounded-full bg-white/15" />
          </div>
          <div className="hidden items-center gap-1.5 rounded-md border border-white/[0.07] bg-[#0a0b0e] px-2.5 py-1 text-[11px] text-white/55 sm:flex">
            <Lock className="h-3 w-3 text-emerald-400/80" aria-hidden="true" />
            <span className="font-mono-num">{data.urlPath}</span>
          </div>
        </div>

        {/* Mode Switcher */}
        <div className="flex items-center gap-2.5">
          <span className="font-mono-num hidden text-[10px] tracking-wider text-[var(--accent)] md:inline">
            {data.badge}
          </span>
          <div
            role="tablist"
            aria-label="Mode pratinjau dasbor"
            className="inline-flex rounded-lg border border-white/[0.08] bg-[#0a0b0e] p-0.5"
          >
            <button
              type="button"
              role="tab"
              aria-selected={mode === "pre_dispatch"}
              onClick={() => onChangeMode("pre_dispatch")}
              className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
                mode === "pre_dispatch"
                  ? "bg-white/[0.12] text-white"
                  : "text-white/55 hover:text-white"
              }`}
            >
              Pre-Dispatch
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mode === "in_transit"}
              onClick={() => onChangeMode("in_transit")}
              className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
                mode === "in_transit"
                  ? "bg-white/[0.12] text-white"
                  : "text-white/55 hover:text-white"
              }`}
            >
              In-Transit
            </button>
          </div>
        </div>
      </div>

      {/* Replica App Top Nav */}
      <div className="flex items-center justify-between gap-4 border-b border-white/[0.07] bg-[#0d1016] px-4 py-2.5">
        <div className="flex items-center gap-5 overflow-hidden">
          <div className="flex shrink-0 items-center gap-2 text-xs font-semibold text-white">
            <BrandIcon size={18} />
            <span>Lintas Pangan</span>
          </div>
          <div className="hidden items-center gap-1 md:flex">
            {NAV_ITEMS.map(({ label, Icon, key }) => {
              const active = key === activeNavKey;
              return (
                <span
                  key={key}
                  className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-medium ${
                    active
                      ? "bg-white/[0.09] text-white ring-1 ring-white/[0.12]"
                      : "text-white/50"
                  }`}
                >
                  <Icon
                    className={`h-3 w-3 ${active ? "text-[var(--accent)]" : "text-white/40"}`}
                    aria-hidden="true"
                  />
                  {label}
                </span>
              );
            })}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <span className="font-mono-num hidden rounded-full border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-0.5 text-[10px] font-medium text-emerald-300 sm:inline-flex">
            ● BAPANAS · PIHPS · BMKG
          </span>
          <span className="font-mono-num rounded-full border border-white/[0.1] bg-white/[0.04] px-2.5 py-0.5 text-[10px] text-white/75">
            LP-DEMO
          </span>
        </div>
      </div>

      {/* Main Dashboard Showcase Bento Body */}
      <div className="grid grid-cols-1 gap-px bg-white/[0.07] lg:grid-cols-12">
        {/* Left: Map Showcase */}
        <div className="flex flex-col bg-[#0b0d12] lg:col-span-8">
          <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-3">
            <div>
              <p className="text-sm font-semibold text-white">{data.routeLabel}</p>
              <p className="text-[11px] text-white/55">{data.commodityLabel}</p>
            </div>
            <span className="rounded-full border border-[var(--accent)]/40 bg-[var(--accent)]/10 px-2.5 py-1 text-[10px] font-semibold text-[var(--accent)]">
              LAPISAN CUACA AKTIF
            </span>
          </div>

          <div className="relative h-[280px] w-full overflow-hidden border-t border-white/[0.07] bg-[#b6daf2] sm:h-[320px]">
            <div ref={mapElRef} className="h-full w-full" />

            {/* Floating Solid White Weather Card */}
            <div className="pointer-events-none absolute left-3 top-3 z-10 flex flex-col gap-0.5 rounded-xl border border-slate-200 bg-white px-3 py-2 shadow-md">
              <span className="font-mono-num text-[9px] font-bold uppercase tracking-wider text-sky-600">
                {data.weatherTitle}
              </span>
              <span className="text-xs font-semibold text-slate-900">{data.weatherDesc}</span>
              <span className="font-mono-num text-[10px] text-slate-600">{data.weatherMeta}</span>
            </div>
          </div>
        </div>

        {/* Right: KPI + BMKG Alert + HITL Rail */}
        <div className="flex flex-col justify-between gap-3 bg-[#0e1016] p-4 lg:col-span-4">
          <div className="flex flex-col gap-3">
            {/* 3 KPIs */}
            <div className="grid grid-cols-3 gap-2 lg:grid-cols-1">
              {data.kpis.map((kpi) => (
                <div
                  key={kpi.label}
                  className="rounded-xl border border-white/[0.07] bg-[#0a0b0e] px-3 py-2.5"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[10px] font-medium uppercase tracking-wider text-white/50">
                      {kpi.label}
                    </span>
                    {kpi.accent && (
                      <span className="font-mono-num hidden text-[10px] text-[var(--accent)] sm:inline">
                        {kpi.hint}
                      </span>
                    )}
                  </div>
                  <p className="font-mono-num mt-1 text-base font-semibold text-white">
                    {kpi.value}
                  </p>
                  {!kpi.accent && (
                    <p className="text-[10px] text-white/45">{kpi.hint}</p>
                  )}
                </div>
              ))}
            </div>

            {/* BMKG Alert Box */}
            <div
              className={`rounded-xl border px-3 py-2.5 ${
                data.alertTone === "amber"
                  ? "border-amber-400/30 bg-amber-400/[0.07]"
                  : "border-[var(--accent)]/25 bg-[var(--accent)]/[0.06]"
              }`}
            >
              <div className="flex items-center gap-1.5 text-xs font-semibold text-white">
                <AlertTriangle
                  className={`h-3.5 w-3.5 shrink-0 ${
                    data.alertTone === "amber" ? "text-amber-300" : "text-[var(--accent)]"
                  }`}
                  aria-hidden="true"
                />
                <span>{data.alertTitle}</span>
              </div>
              <p className="mt-1 text-[11px] leading-relaxed text-white/70">{data.alertDesc}</p>
            </div>
          </div>

          <div className="flex items-center justify-between rounded-xl border border-white/[0.07] bg-white/[0.03] px-3 py-2 text-[11px]">
            <span className="inline-flex items-center gap-1.5 text-white/80">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" aria-hidden="true" />
              Persetujuan HITL & Escrow
            </span>
            <ArrowRight className="h-3.5 w-3.5 text-white/45" aria-hidden="true" />
          </div>
        </div>
      </div>

      {/* Bottom Regional Price Arbitrage Strip */}
      <div className="border-t border-white/[0.07] bg-[#0b0d12] px-4 py-3">
        <div className="flex flex-wrap items-center justify-between gap-2 pb-2.5">
          <div className="flex items-center gap-2 text-xs font-semibold text-white">
            <TrendingUp className="h-3.5 w-3.5 text-[var(--accent)]" aria-hidden="true" />
            <span>Harga pasar regional</span>
            <span className="font-mono-num rounded bg-emerald-400/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
              Selisih {data.spread}
            </span>
          </div>
          <span className="font-mono-num text-[10px] text-white/45">{data.footer}</span>
        </div>

        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
          {data.prices.map((p) => (
            <div
              key={p.code}
              className="flex items-center justify-between gap-2 rounded-lg border border-white/[0.07] bg-[#111319] px-3 py-2"
            >
              <div className="min-w-0">
                <div className="flex items-center gap-1.5">
                  <span className="truncate text-xs font-medium text-white">{p.city}</span>
                  {p.tag && (
                    <span
                      className={`font-mono-num rounded px-1 py-px text-[8px] font-bold ${
                        p.tag === "ASAL"
                          ? "bg-white/10 text-white/75"
                          : p.tag === "ALIH"
                            ? "bg-amber-400/20 text-amber-300"
                            : "bg-[var(--accent)]/20 text-[var(--accent)]"
                      }`}
                    >
                      {p.tag}
                    </span>
                  )}
                </div>
                <span className="font-mono-num text-[10px] text-white/40">{p.code}</span>
              </div>
              <span className="font-mono-num shrink-0 text-xs font-semibold text-[var(--accent)]">
                {p.price}
              </span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
