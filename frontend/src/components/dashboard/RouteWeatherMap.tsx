import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import maplibregl from "maplibre-gl";
import "maplibre-gl/dist/maplibre-gl.css";
import { Layers, LocateFixed, MapPin, Minus, Plus, Route } from "lucide-react";
import type { VehicleKind } from "../../stores/useRoutePlanStore";
import type { Hub } from "../../types/api";
import {
  sampleGeoPolyline,
  seaLaneGeoCoords,
  type DynamicWaypoint,
  type RouteLeg,
} from "./routeEngine";

interface Props {
  origin: Hub;
  dest: Hub;
  vehicle?: VehicleKind;
  legs?: RouteLeg[];
  routeGeoCoords?: [number, number][] | null;
  routeSubtitle: string;
  waypoints: DynamicWaypoint[];
  selectedWaypoint: DynamicWaypoint;
  onSelectWaypoint: (id: string) => void;
  weatherActive: boolean;
  onToggleWeather: () => void;
  variant?: "dashboard" | "ship-tracking";
  shipProgress?: number;
  divertPreviewCoords?: [number, number][] | null;
  quakeAlert?: {
    lat: number;
    lon: number;
    magnitude: string;
    wilayah: string;
    tsunami: boolean;
  } | null;
  labels: {
    mapTitle: string;
    weatherActive: string;
    weatherInactive: string;
    nationalMap: string;
    legendRoute: string;
    legendRainPotential: string;
    legendModerateRain: string;
    baseMapCredit: string;
    shipPositionLabel?: string;
  };
}

type BaseMapMode = "street" | "satellite";

const ROUTE_SRC = "lp-route-legs";
const DIVERT_SRC = "lp-divert-route";
const RAIN_SRC = "lp-weather-rain";
const TRANSFER_SRC = "lp-transfer-ports";

// Razor-sharp WebGL vector tiles (keyless, Google Maps-style bright palette)
const STREET_VECTOR_STYLE = "https://tiles.openfreemap.org/styles/liberty";

const SATELLITE_STYLE: maplibregl.StyleSpecification = {
  version: 8,
  sources: {
    satellite: {
      type: "raster",
      tiles: [
        "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}",
      ],
      tileSize: 256,
      maxzoom: 18,
    },
    satLabels: {
      type: "raster",
      tiles: [
        "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x}",
      ],
      tileSize: 256,
      maxzoom: 18,
    },
  },
  layers: [
    { id: "base-satellite", type: "raster", source: "satellite" },
    { id: "base-sat-labels", type: "raster", source: "satLabels" },
  ],
};

function computeScaleKm(map: maplibregl.Map): number {
  const center = map.getCenter();
  const zoom = map.getZoom();
  const metersPerPx =
    (156543.03392 * Math.cos((center.lat * Math.PI) / 180)) / Math.pow(2, zoom);
  const kmFor80Px = (metersPerPx * 80) / 1000;
  if (kmFor80Px >= 100) return Math.round(kmFor80Px / 50) * 50;
  if (kmFor80Px >= 20) return Math.round(kmFor80Px / 10) * 10;
  return Math.max(1, Math.round(kmFor80Px));
}

function emptyFc(): GeoJSON.FeatureCollection {
  return { type: "FeatureCollection", features: [] };
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function buildShipSvg(isTruck: boolean): string {
  if (isTruck) {
    return `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2"/><path d="M15 18H9"/><path d="M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.624l-3.48-4.35A1 1 0 0 0 17.52 8H14"/><circle cx="17" cy="18" r="2"/><circle cx="7" cy="18" r="2"/></svg>`;
  }
  return `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 21c.6.5 1.2 1 2.5 1 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1 .6.5 1.2 1 2.5 1 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1"/><path d="M19.38 20A11.6 11.6 0 0 0 21 14l-9-4-9 4c0 2.9.94 5.34 2.81 7.76"/><path d="M19 13V7a2 2 0 0 0-2-2H7a2 2 0 0 0-2 2v6"/><path d="M12 10v4"/><path d="M12 2v3"/></svg>`;
}

function attachOverlayLayers(map: maplibregl.Map, isSat: boolean) {
  if (map.getSource(ROUTE_SRC)) return;

  map.addSource(RAIN_SRC, { type: "geojson", data: emptyFc() });
  map.addSource(ROUTE_SRC, { type: "geojson", data: emptyFc() });
  map.addSource(DIVERT_SRC, { type: "geojson", data: emptyFc() });
  map.addSource(TRANSFER_SRC, { type: "geojson", data: emptyFc() });

  // Weather rain glow circles
  map.addLayer({
    id: "lp-rain-glow",
    type: "circle",
    source: RAIN_SRC,
    paint: {
      "circle-radius": [
        "interpolate",
        ["linear"],
        ["zoom"],
        4,
        ["case", ["==", ["get", "moderate"], 1], 54, 44],
        8,
        ["case", ["==", ["get", "moderate"], 1], 108, 90],
      ],
      "circle-color": ["case", ["==", ["get", "moderate"], 1], "#0284c7", "#38bdf8"],
      "circle-opacity": ["case", ["==", ["get", "moderate"], 1], 0.28, 0.2],
      "circle-blur": 0.9,
    },
  });

  // Route casing for Google Maps-style pop
  map.addLayer({
    id: "lp-route-casing",
    type: "line",
    source: ROUTE_SRC,
    layout: { "line-cap": "round", "line-join": "round" },
    paint: {
      "line-color": isSat ? "#0f172a" : "#ffffff",
      "line-width": 7,
      "line-opacity": 0.92,
    },
  });

  // Route main stroke
  map.addLayer({
    id: "lp-route-line",
    type: "line",
    source: ROUTE_SRC,
    layout: { "line-cap": "round", "line-join": "round" },
    paint: {
      "line-color": [
        "case",
        ["==", ["get", "kind"], "road"],
        isSat ? "#34d399" : "#059669",
        isSat ? "#38bdf8" : "#0284c7",
      ],
      "line-width": 3.5,
    },
  });

  // Diversion preview dashed route
  map.addLayer({
    id: "lp-divert-casing",
    type: "line",
    source: DIVERT_SRC,
    filter: ["==", ["get", "role"], "line"],
    layout: { "line-cap": "round", "line-join": "round" },
    paint: {
      "line-color": "#0f172a",
      "line-width": 6,
      "line-opacity": 0.55,
    },
  });
  map.addLayer({
    id: "lp-divert-line",
    type: "line",
    source: DIVERT_SRC,
    filter: ["==", ["get", "role"], "line"],
    layout: { "line-cap": "round", "line-join": "round" },
    paint: {
      "line-color": "#f59e0b",
      "line-width": 3,
      "line-dasharray": [2.2, 1.8],
    },
  });
  map.addLayer({
    id: "lp-divert-end",
    type: "circle",
    source: DIVERT_SRC,
    filter: ["==", ["get", "role"], "end"],
    paint: {
      "circle-radius": 6,
      "circle-color": "#f59e0b",
      "circle-stroke-color": "#ffffff",
      "circle-stroke-width": 2,
    },
  });

  // Transfer port dots (multimodal)
  map.addLayer({
    id: "lp-transfer-dots",
    type: "circle",
    source: TRANSFER_SRC,
    paint: {
      "circle-radius": 6,
      "circle-color": "#f59e0b",
      "circle-stroke-color": "#ffffff",
      "circle-stroke-width": 2,
    },
  });
}

export default function RouteWeatherMap({
  origin,
  dest,
  vehicle = "auto",
  legs,
  routeGeoCoords = null,
  routeSubtitle,
  waypoints,
  selectedWaypoint,
  onSelectWaypoint,
  weatherActive,
  onToggleWeather,
  variant = "dashboard",
  shipProgress = 0.53,
  divertPreviewCoords = null,
  quakeAlert = null,
  labels,
}: Props) {
  const isShipTracking = variant === "ship-tracking";
  const mapWrapRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<maplibregl.Map | null>(null);
  const markersRef = useRef<maplibregl.Marker[]>([]);
  const onSelectRef = useRef(onSelectWaypoint);
  onSelectRef.current = onSelectWaypoint;

  const [baseMode, setBaseMode] = useState<BaseMapMode>("street");
  const baseModeRef = useRef<BaseMapMode>("street");
  baseModeRef.current = baseMode;

  const [styleEpoch, setStyleEpoch] = useState(0);
  const [scaleKm, setScaleKm] = useState(500);
  const [zoomLevel, setZoomLevel] = useState(4.6);

  const geoCoords = useMemo<[number, number][]>(
    () =>
      routeGeoCoords && routeGeoCoords.length >= 2
        ? routeGeoCoords
        : seaLaneGeoCoords(origin, dest, vehicle),
    [routeGeoCoords, origin, dest, vehicle]
  );

  const hasRoadLeg = Boolean(legs?.some((l) => l.kind === "road"));
  const hasSeaLeg = legs && legs.length > 0 ? legs.some((l) => l.kind === "sea") : true;
  const isTruckNow = Boolean(
    legs &&
      legs.length > 0 &&
      ((legs.length === 1 && legs[0].kind === "road") ||
        (legs.length > 1 && shipProgress < 0.25 && legs[0].kind === "road"))
  );

  const shipGeo = useMemo(
    () => sampleGeoPolyline(geoCoords, Math.min(0.92, Math.max(0.08, shipProgress))),
    [geoCoords, shipProgress]
  );

  const routeFc = useMemo<GeoJSON.FeatureCollection>(() => {
    const activeLegs = legs && legs.length > 0 ? legs : null;
    if (activeLegs) {
      return {
        type: "FeatureCollection",
        features: activeLegs.map((leg) => ({
          type: "Feature",
          properties: { kind: leg.kind },
          geometry: { type: "LineString", coordinates: leg.coords },
        })),
      };
    }
    return {
      type: "FeatureCollection",
      features: [
        {
          type: "Feature",
          properties: { kind: "sea" },
          geometry: { type: "LineString", coordinates: geoCoords },
        },
      ],
    };
  }, [legs, geoCoords]);

  const transferFc = useMemo<GeoJSON.FeatureCollection>(() => {
    if (!legs || legs.length <= 1) return emptyFc();
    return {
      type: "FeatureCollection",
      features: legs.slice(0, -1).map((leg) => ({
        type: "Feature",
        properties: {},
        geometry: {
          type: "Point",
          coordinates: leg.coords[leg.coords.length - 1],
        },
      })),
    };
  }, [legs]);

  const divertFc = useMemo<GeoJSON.FeatureCollection>(() => {
    if (!divertPreviewCoords || divertPreviewCoords.length < 2) return emptyFc();
    const end = divertPreviewCoords[divertPreviewCoords.length - 1];
    return {
      type: "FeatureCollection",
      features: [
        {
          type: "Feature",
          properties: { role: "line" },
          geometry: { type: "LineString", coordinates: divertPreviewCoords },
        },
        {
          type: "Feature",
          properties: { role: "end" },
          geometry: { type: "Point", coordinates: end },
        },
      ],
    };
  }, [divertPreviewCoords]);

  const rainFc = useMemo<GeoJSON.FeatureCollection>(() => {
    if (!weatherActive) return emptyFc();
    return {
      type: "FeatureCollection",
      features: waypoints
        .filter((wp) => wp.rainPct !== null && wp.rainPct >= 25)
        .map((wp) => ({
          type: "Feature",
          properties: {
            moderate: (wp.rainPct ?? 0) >= 50 ? 1 : 0,
          },
          geometry: { type: "Point", coordinates: [wp.lon, wp.lat] },
        })),
    };
  }, [weatherActive, waypoints]);

  const fitToRoute = useCallback(
    (animate = true) => {
      const map = mapRef.current;
      if (!map) return;
      const bounds = new maplibregl.LngLatBounds();
      for (const [lon, lat] of geoCoords) bounds.extend([lon, lat]);
      if (divertPreviewCoords) {
        for (const [lon, lat] of divertPreviewCoords) bounds.extend([lon, lat]);
      }
      if (bounds.isEmpty()) {
        map.easeTo({ center: [117.5, -2.5], zoom: 4.5, duration: animate ? 500 : 0 });
        return;
      }
      map.fitBounds(bounds, {
        padding: { top: 96, bottom: 92, left: 108, right: 112 },
        maxZoom: 8.5,
        duration: animate ? 650 : 0,
      });
    },
    [geoCoords, divertPreviewCoords]
  );

  // Initialize MapLibre instance once with razor-sharp vector tiles
  useEffect(() => {
    const el = mapWrapRef.current;
    if (!el) return;

    const map = new maplibregl.Map({
      container: el,
      style: STREET_VECTOR_STYLE,
      center: [117.5, -2.5],
      zoom: 4.6,
      minZoom: 3.5,
      maxZoom: 15,
      attributionControl: false,
      dragRotate: false,
      pitchWithRotate: false,
      touchPitch: false,
    });

    map.on("style.load", () => {
      attachOverlayLayers(map, baseModeRef.current === "satellite");
      setScaleKm(computeScaleKm(map));
      setZoomLevel(map.getZoom());
      setStyleEpoch((n) => n + 1);
    });

    const syncMetrics = () => {
      setScaleKm(computeScaleKm(map));
      setZoomLevel(map.getZoom());
    };
    map.on("zoom", syncMetrics);
    map.on("moveend", syncMetrics);

    const observer = new ResizeObserver(() => map.resize());
    observer.observe(el);

    mapRef.current = map;
    return () => {
      observer.disconnect();
      for (const m of markersRef.current) m.remove();
      markersRef.current = [];
      map.remove();
      mapRef.current = null;
      setStyleEpoch(0);
    };
  }, []);

  // Switch between razor-sharp vector street map and Esri satellite imagery
  const lastModeRef = useRef<BaseMapMode>("street");
  useEffect(() => {
    const map = mapRef.current;
    if (!map || styleEpoch === 0 || lastModeRef.current === baseMode) return;
    lastModeRef.current = baseMode;
    map.setStyle(baseMode === "satellite" ? SATELLITE_STYLE : STREET_VECTOR_STYLE);
  }, [baseMode, styleEpoch]);

  // Update GeoJSON sources whenever route/weather/diversion or style change
  useEffect(() => {
    const map = mapRef.current;
    if (!map || styleEpoch === 0) return;
    (map.getSource(ROUTE_SRC) as maplibregl.GeoJSONSource | undefined)?.setData(routeFc);
    (map.getSource(TRANSFER_SRC) as maplibregl.GeoJSONSource | undefined)?.setData(transferFc);
    (map.getSource(DIVERT_SRC) as maplibregl.GeoJSONSource | undefined)?.setData(divertFc);
    (map.getSource(RAIN_SRC) as maplibregl.GeoJSONSource | undefined)?.setData(rainFc);
  }, [styleEpoch, routeFc, transferFc, divertFc, rainFc]);

  // Fit bounds smoothly when route corridor changes
  const corridorKey = `${origin.code}-${dest.code}-${vehicle}`;
  const lastFittedKey = useRef<string | null>(null);
  useEffect(() => {
    if (styleEpoch === 0) return;
    const animate = lastFittedKey.current !== null && lastFittedKey.current !== corridorKey;
    if (lastFittedKey.current === corridorKey) return;
    lastFittedKey.current = corridorKey;
    fitToRoute(animate);
  }, [styleEpoch, corridorKey, fitToRoute]);

  // Render interactive DOM markers (NEVER put CSS transition/transition-transform on Marker root!)
  useEffect(() => {
    const map = mapRef.current;
    if (!map || styleEpoch === 0) return;

    for (const m of markersRef.current) m.remove();
    const created: maplibregl.Marker[] = [];

    // Waypoint dots — hover scale goes on INNER span so MapLibre's GPU transform never lags
    for (const wp of waypoints) {
      const isSelected = wp.id === selectedWaypoint.id;
      const root = document.createElement("div");
      root.className = "cursor-pointer";
      const inner = document.createElement("button");
      inner.type = "button";
      inner.setAttribute("aria-label", wp.name);
      inner.className = isSelected
        ? "block h-4 w-4 rounded-full border-2 border-[#0f172a] bg-white shadow-md"
        : "block h-3 w-3 rounded-full border-2 border-white bg-[#0284c7] shadow-md transition-transform hover:scale-125";
      inner.onclick = (ev) => {
        ev.stopPropagation();
        onSelectRef.current(wp.id);
      };
      root.appendChild(inner);
      created.push(
        new maplibregl.Marker({ element: root, anchor: "center" }).setLngLat([wp.lon, wp.lat]).addTo(map)
      );
    }

    const originGeo = geoCoords[0] ?? [origin.lon, origin.lat];
    const destGeo = geoCoords[geoCoords.length - 1] ?? [dest.lon, dest.lat];
    const originIsWest = originGeo[0] <= destGeo[0];

    // Origin pill badge — plain outer wrapper for zero-lag tracking
    const originRoot = document.createElement("div");
    const originBtn = document.createElement("button");
    originBtn.type = "button";
    originBtn.className =
      "flex cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border border-slate-900/15 bg-white/95 px-2.5 py-1 text-[11px] font-semibold text-slate-900 shadow-md transition-colors hover:bg-white";
    originBtn.innerHTML = `<span class="font-mono-num text-[10px] font-bold text-sky-600">01</span><span>${escapeHtml(origin.city)}</span>`;
    originBtn.onclick = (ev) => {
      ev.stopPropagation();
      onSelectRef.current(origin.code);
    };
    originRoot.appendChild(originBtn);
    created.push(
      new maplibregl.Marker({
        element: originRoot,
        anchor: originIsWest ? "top-left" : "top-right",
        offset: originIsWest ? [-8, 12] : [8, 12],
      })
        .setLngLat(originGeo)
        .addTo(map)
    );

    // Destination pill badge
    const destRoot = document.createElement("div");
    const destBtn = document.createElement("button");
    destBtn.type = "button";
    destBtn.className =
      "flex cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border border-slate-900/15 bg-white/95 px-2.5 py-1 text-[11px] font-semibold text-slate-900 shadow-md transition-colors hover:bg-white";
    destBtn.innerHTML = `<span class="font-mono-num text-[10px] font-bold text-emerald-600">02</span><span>${escapeHtml(dest.city)}</span>`;
    destBtn.onclick = (ev) => {
      ev.stopPropagation();
      onSelectRef.current(dest.code);
    };
    destRoot.appendChild(destBtn);
    created.push(
      new maplibregl.Marker({
        element: destRoot,
        anchor: originIsWest ? "top-right" : "top-left",
        offset: originIsWest ? [8, 12] : [-8, 12],
      })
        .setLngLat(destGeo)
        .addTo(map)
    );

    // Quake / Tsunami badge
    if (quakeAlert) {
      const quakeEl = document.createElement("div");
      const badgeTone = quakeAlert.tsunami
        ? "border-rose-500/70 bg-rose-950/90 text-rose-200"
        : "border-amber-500/70 bg-amber-950/90 text-amber-200";
      const dotTone = quakeAlert.tsunami ? "bg-rose-400" : "bg-amber-400";
      quakeEl.innerHTML = `<span class="font-mono-num pointer-events-none flex items-center gap-1.5 whitespace-nowrap rounded-full border px-2.5 py-0.5 text-[9px] font-bold shadow-md ${badgeTone}"><span class="h-1.5 w-1.5 rounded-full ${dotTone}"></span>M${escapeHtml(quakeAlert.magnitude)} · ${quakeAlert.tsunami ? "TSUNAMI" : "GEMPA"}</span>`;
      created.push(
        new maplibregl.Marker({ element: quakeEl, anchor: "center" })
          .setLngLat([quakeAlert.lon, quakeAlert.lat])
          .addTo(map)
      );
    }

    // Vessel / Truck live marker ONLY in ship-tracking mode
    if (isShipTracking) {
      const shipWrap = document.createElement("div");
      shipWrap.className = "pointer-events-none flex flex-col items-center gap-1";
      const labelText = escapeHtml(
        labels.shipPositionLabel ?? (isTruckNow ? "POSISI TRUK" : "POSISI KAPAL")
      );
      shipWrap.innerHTML = `
        <div class="flex h-8 w-8 items-center justify-center rounded-full border-2 border-white bg-[#0f172a] text-white shadow-lg">
          ${buildShipSvg(isTruckNow)}
        </div>
        <span class="font-mono-num whitespace-nowrap rounded-full border border-slate-900/15 bg-white/95 px-2 py-0.5 text-[9px] font-bold tracking-[0.06em] text-slate-900 shadow-sm">
          ${labelText}
        </span>
      `;
      created.push(
        new maplibregl.Marker({ element: shipWrap, anchor: "center" }).setLngLat(shipGeo).addTo(map)
      );
    }

    markersRef.current = created;
  }, [
    styleEpoch,
    waypoints,
    selectedWaypoint.id,
    origin.code,
    origin.city,
    origin.lon,
    origin.lat,
    dest.code,
    dest.city,
    dest.lon,
    dest.lat,
    geoCoords,
    quakeAlert,
    isShipTracking,
    isTruckNow,
    shipGeo,
    labels.shipPositionLabel,
  ]);

  const handleZoomIn = () => mapRef.current?.zoomIn({ duration: 220 });
  const handleZoomOut = () => mapRef.current?.zoomOut({ duration: 220 });
  const toggleBaseMode = () => setBaseMode((prev) => (prev === "street" ? "satellite" : "street"));

  return (
    <section
      className="glass glass-spec flex min-w-0 flex-1 flex-col overflow-hidden"
      aria-label={labels.mapTitle}
    >
      <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-4">
        <div className="flex items-center gap-3">
          {isShipTracking ? (
            <MapPin className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
          ) : (
            <Route className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
          )}
          <div className="flex flex-col gap-0.5">
            <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
              {labels.mapTitle}
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">{routeSubtitle}</p>
          </div>
        </div>

        <button
          type="button"
          onClick={onToggleWeather}
          aria-pressed={weatherActive}
          className={`glass-pill glass-interactive flex items-center gap-2 px-3.5 py-1.5 text-xs font-medium ${
            weatherActive ? "border-[var(--accent)]/50 text-[var(--accent)]" : "text-white/70"
          }`}
        >
          <Layers className="h-3.5 w-3.5" aria-hidden="true" />
          <span>{weatherActive ? labels.weatherActive : labels.weatherInactive}</span>
        </button>
      </div>

      {/* Interactive Google Maps-style viewport */}
      <div className="relative h-[440px] w-full overflow-hidden border-y border-white/[0.08] bg-[#b6daf2] sm:h-[480px]">
        <div ref={mapWrapRef} className="h-full w-full" />

        {/* Top-left HUD: National badge + selected waypoint weather card */}
        <div className="pointer-events-none absolute left-3.5 top-3.5 z-10 flex flex-col items-start gap-2">
          <div className="flex items-center gap-2 rounded-full border border-slate-200/90 bg-white px-3 py-1.5 shadow-md">
            <span className="h-2 w-2 rounded-full bg-sky-500" />
            <span className="font-mono-num text-[10px] font-bold tracking-[0.1em] text-slate-900">
              INDONESIA
            </span>
            <span className="text-slate-400">·</span>
            <span className="text-[10px] font-medium text-slate-600">{labels.nationalMap}</span>
          </div>

          <div className="flex flex-col items-start gap-0.5 rounded-2xl border border-slate-200/90 bg-white px-3.5 py-2 shadow-md">
            <p className="font-mono-num text-[9px] font-bold uppercase tracking-[0.08em] text-sky-600">
              {selectedWaypoint.name.toUpperCase()}
            </p>
            <p className="text-xs font-semibold text-slate-900">
              {selectedWaypoint.conditionShort}
              {selectedWaypoint.rainPct !== null ? ` · ${selectedWaypoint.rainPct}%` : ""}
            </p>
            <p className="font-mono-num text-[10px] text-slate-600">
              {selectedWaypoint.timeText}
              {selectedWaypoint.tempC !== null ? ` · ${selectedWaypoint.tempC}°C` : ""}
            </p>
          </div>
        </div>

        {/* Bottom-left: Google Maps-style "Lapisan" preview toggle */}
        <div className="absolute bottom-3.5 left-3.5 z-10 flex items-end gap-3">
          <button
            type="button"
            onClick={toggleBaseMode}
            aria-label={baseMode === "street" ? "Ubah ke tampilan satelit" : "Ubah ke tampilan peta"}
            className="group relative h-[62px] w-[62px] cursor-pointer overflow-hidden rounded-xl border-2 border-white bg-slate-900 shadow-lg transition hover:scale-[1.03]"
          >
            {baseMode === "street" ? (
              <div
                className="h-full w-full"
                style={{
                  backgroundImage:
                    "url('https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/4/8/13')",
                  backgroundSize: "cover",
                  backgroundPosition: "center",
                }}
              />
            ) : (
              <div
                className="h-full w-full"
                style={{
                  backgroundImage:
                    "url('https://server.arcgisonline.com/ArcGIS/rest/services/World_Street_Map/MapServer/tile/4/8/13')",
                  backgroundSize: "cover",
                  backgroundPosition: "center",
                }}
              />
            )}
            <div className="absolute inset-x-0 bottom-0 flex items-center justify-center gap-1 bg-gradient-to-t from-slate-950/90 via-slate-950/60 to-transparent px-1 pb-1 pt-2.5 text-[10px] font-semibold text-white">
              <Layers className="h-2.5 w-2.5" aria-hidden="true" />
              <span>{baseMode === "street" ? "Satelit" : "Peta"}</span>
            </div>
          </button>

          <div className="pointer-events-none hidden flex-col gap-0.5 rounded-lg bg-slate-950/60 px-2 py-1 text-white backdrop-blur-sm sm:flex">
            <span className="font-mono-num text-[9px] font-semibold">≈ {scaleKm} km</span>
            <div className="h-1 w-16 border-b border-l border-r border-white/80" />
          </div>
        </div>

        {/* Bottom-right: Google Maps-style Recenter + Zoom In/Out stack */}
        <div className="absolute bottom-3.5 right-3.5 z-10 flex flex-col items-center gap-2">
          <button
            type="button"
            onClick={() => fitToRoute(true)}
            aria-label="Pusatkan ke rute"
            title="Pusatkan ke rute"
            className="flex h-9 w-9 cursor-pointer items-center justify-center rounded-lg border border-slate-900/10 bg-white/95 text-slate-700 shadow-md transition hover:bg-white hover:text-slate-950"
          >
            <LocateFixed className="h-4 w-4" aria-hidden="true" />
          </button>

          <div className="flex flex-col overflow-hidden rounded-lg border border-slate-900/10 bg-white/95 shadow-md">
            <button
              type="button"
              onClick={handleZoomIn}
              disabled={zoomLevel >= 14.9}
              aria-label="Perbesar peta"
              className="flex h-9 w-9 cursor-pointer items-center justify-center text-slate-700 transition hover:bg-slate-100 hover:text-slate-950 disabled:opacity-40"
            >
              <Plus className="h-4 w-4" aria-hidden="true" />
            </button>
            <div className="mx-1.5 h-px bg-slate-200" />
            <button
              type="button"
              onClick={handleZoomOut}
              disabled={zoomLevel <= 3.6}
              aria-label="Perkecil peta"
              className="flex h-9 w-9 cursor-pointer items-center justify-center text-slate-700 transition hover:bg-slate-100 hover:text-slate-950 disabled:opacity-40"
            >
              <Minus className="h-4 w-4" aria-hidden="true" />
            </button>
          </div>
        </div>
      </div>

      {/* Harmonized Legend & Attribution Footer */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-3">
        <div className="flex flex-wrap items-center gap-4">
          {hasRoadLeg && (
            <div className="flex items-center gap-1.5">
              <span className="inline-block h-2 w-2 rounded-full bg-emerald-500" />
              <span className="text-xs text-[var(--text-secondary)]">Jalur darat (truk)</span>
            </div>
          )}
          {hasSeaLeg && (
            <div className="flex items-center gap-1.5">
              <span className="inline-block h-2 w-2 rounded-full bg-sky-500" />
              <span className="text-xs text-[var(--text-secondary)]">
                {hasRoadLeg ? "Jalur laut (kapal)" : labels.legendRoute}
              </span>
            </div>
          )}
          <div className="flex items-center gap-1.5">
            <span className="inline-block h-2 w-2 rounded-full bg-[#38bdf8]/70" />
            <span className="text-xs text-[var(--text-secondary)]">
              {labels.legendRainPotential}
            </span>
          </div>
          <div className="flex items-center gap-1.5">
            <span className="inline-block h-2 w-2 rounded-full bg-sky-600" />
            <span className="text-xs text-[var(--text-secondary)]">
              {labels.legendModerateRain}
            </span>
          </div>
          {divertPreviewCoords && divertPreviewCoords.length > 1 && (
            <div className="flex items-center gap-1.5">
              <span className="inline-block h-0.5 w-3 border-t-2 border-dashed border-amber-400" />
              <span className="text-xs text-[var(--text-secondary)]">Rute pengalihan</span>
            </div>
          )}
          {quakeAlert && (
            <div className="flex items-center gap-1.5">
              <span
                className={`inline-block h-2 w-2 rounded-full ${
                  quakeAlert.tsunami ? "bg-rose-500" : "bg-amber-400"
                }`}
              />
              <span className="text-xs text-[var(--text-secondary)]">
                {quakeAlert.tsunami ? "Peringatan tsunami" : "Gempa BMKG"}
              </span>
            </div>
          )}
        </div>
        <p className="font-mono-num text-[10px] tracking-[0.06em] text-[var(--text-muted)]">
          © OpenFreeMap · OpenStreetMap · Esri · BMKG
        </p>
      </div>
    </section>
  );
}
