import { useMemo } from "react";
import {
  SEEDED_COMMODITIES,
  SEEDED_HUBS,
  useBmkgForecast,
  useBmkgWaveWarnings,
  useCommodities,
  useHubs,
  usePriceSnapshot,
  useShipments,
} from "../../api/queries";
import type { FleetShipment } from "../../api/w3";
import { useRoutePlanStore, type VehicleKind } from "../../stores/useRoutePlanStore";
import {
  buildDynamicWaypoints,
  ianaForLon,
  routeStats,
  timezoneForLon,
} from "./routeEngine";

interface ShipmentWithManifest extends FleetShipment {
  vehicle_kind?: VehicleKind;
  manifest?: { commodity_id: number; name: string; qty_kg: string }[];
}

export interface ActiveCorridorOptions {
  preferLiveShipment?: boolean;
}

export function useActiveCorridor(options: ActiveCorridorOptions = {}) {
  const { preferLiveShipment = false } = options;
  const hubsQuery = useHubs();
  const commoditiesQuery = useCommodities();
  const shipmentsQuery = useShipments();
  const snapshotQuery = usePriceSnapshot();
  const wavesQuery = useBmkgWaveWarnings();

  const {
    originCode,
    destCode,
    vehicle,
    shipmentRef,
    departIso,
    selectedSchedule,
    activeShipmentId,
    manifest,
  } = useRoutePlanStore();

  const hubs = hubsQuery.data ?? SEEDED_HUBS;
  const commodities = commoditiesQuery.data ?? SEEDED_COMMODITIES;
  const liveShipments = shipmentsQuery.data ?? [];

  const activeLiveShipment: ShipmentWithManifest | null = useMemo(() => {
    if (!liveShipments.length) return null;
    if (activeShipmentId) {
      return (liveShipments.find((s) => s.id === activeShipmentId) as ShipmentWithManifest) ?? null;
    }
    return preferLiveShipment ? (liveShipments[0] as ShipmentWithManifest) : null;
  }, [liveShipments, activeShipmentId, preferLiveShipment]);

  const originHub = useMemo(() => {
    const code = activeLiveShipment?.origin_code ?? originCode;
    return hubs.find((h) => h.code === code) ?? hubs.find((h) => h.code === "SUB") ?? hubs[0];
  }, [hubs, originCode, activeLiveShipment]);

  const destHub = useMemo(() => {
    const code = activeLiveShipment?.dest_code ?? destCode;
    return (
      hubs.find((h) => h.code === code && h.code !== originHub.code) ??
      hubs.find((h) => h.code === "MKS" && h.code !== originHub.code) ??
      hubs.find((h) => h.is_market && h.code !== originHub.code) ??
      hubs.find((h) => h.code !== originHub.code) ??
      hubs[1]
    );
  }, [hubs, destCode, originHub, activeLiveShipment]);

  const bmkgOrigin = useBmkgForecast(originHub.code);
  const bmkgDest = useBmkgForecast(destHub.code);

  const activeVehicle = activeLiveShipment?.vehicle_kind ?? vehicle;

  const stats = useMemo(
    () => routeStats(originHub, destHub, activeVehicle),
    [originHub, destHub, activeVehicle]
  );

  const scheduleOffsetMs = selectedSchedule === "shift6h" ? 6 * 3600_000 : 0;
  const effectiveDepartIso = useMemo(() => {
    if (activeLiveShipment?.departed_at) return activeLiveShipment.departed_at;
    const baseMs = Date.parse(departIso) || Date.now();
    return new Date(baseMs + scheduleOffsetMs).toISOString();
  }, [activeLiveShipment, departIso, scheduleOffsetMs]);

  const effectiveEtaIso = useMemo(() => {
    if (activeLiveShipment?.eta) return activeLiveShipment.eta;
    const baseMs = Date.parse(effectiveDepartIso) || Date.now();
    return new Date(baseMs + stats.durationH * 3600_000).toISOString();
  }, [activeLiveShipment, effectiveDepartIso, stats.durationH]);

  const weatherModel = useMemo(
    () =>
      buildDynamicWaypoints({
        origin: originHub,
        dest: destHub,
        vehicle: activeVehicle,
        departIso: effectiveDepartIso,
        durationH: stats.durationH,
        bmkgOrigin: bmkgOrigin.data ?? null,
        bmkgDest: bmkgDest.data ?? null,
        waves: wavesQuery.data ?? [],
        bmkgLoading: bmkgOrigin.isLoading || bmkgDest.isLoading,
      }),
    [
      originHub,
      destHub,
      activeVehicle,
      effectiveDepartIso,
      stats.durationH,
      bmkgOrigin.data,
      bmkgOrigin.isLoading,
      bmkgDest.data,
      bmkgDest.isLoading,
      wavesQuery.data,
    ]
  );

  const cargoSummary = useMemo(() => {
    if (activeLiveShipment) {
      const kg = Number(activeLiveShipment.qty_kg) || 0;
      const tons = (kg / 1000).toLocaleString("id-ID", { maximumFractionDigits: 1 });
      const items = activeLiveShipment.manifest ?? [];
      if (items.length > 0) {
        const parts = items.slice(0, 3).map((m) => {
          const t = (Number(m.qty_kg) / 1000).toLocaleString("id-ID", { maximumFractionDigits: 1 });
          return `${m.name} ${t} t`;
        });
        return {
          totalKg: kg,
          headline: `${tons} ton`,
          detail: `${parts.join(" · ")}${items.length > 3 ? ` (+${items.length - 3} lainnya)` : ""}`,
        };
      }
      return {
        totalKg: kg,
        headline: `${tons} ton`,
        detail: `${activeLiveShipment.commodity} · ${Math.round(kg).toLocaleString("id-ID")} kg`,
      };
    }

    const byId = new Map(commodities.map((c) => [c.id, c]));
    const totalKg = manifest.reduce((sum, m) => sum + (m.weightKg || 0), 0);
    const tons = (totalKg / 1000).toLocaleString("id-ID", { maximumFractionDigits: 1 });
    const topParts = [...manifest]
      .filter((m) => m.weightKg > 0)
      .sort((a, b) => b.weightKg - a.weightKg)
      .slice(0, 3)
      .map((m) => {
        const name = byId.get(m.commodityId)?.name ?? `Komoditas #${m.commodityId}`;
        const t = (m.weightKg / 1000).toLocaleString("id-ID", { maximumFractionDigits: 1 });
        return `${name} ${t} t`;
      });

    return {
      totalKg,
      headline: `${tons} ton`,
      detail:
        topParts.length > 0
          ? `${topParts.join(" · ")}${manifest.length > 3 ? ` (+${manifest.length - 3} lainnya)` : ""}`
          : "Belum ada komoditas",
    };
  }, [activeLiveShipment, commodities, manifest]);

  const timingSummary = useMemo(() => {
    const startMs = Date.parse(effectiveDepartIso) || Date.now();
    const etaMs = Date.parse(effectiveEtaIso) || startMs + stats.durationH * 3600_000;
    const tz = timezoneForLon(destHub.lon);
    const zone = ianaForLon(destHub.lon);

    const startLabel = new Date(startMs).toLocaleDateString("id-ID", {
      day: "numeric",
      month: "short",
      timeZone: ianaForLon(originHub.lon),
    });
    const endLabel = new Date(etaMs).toLocaleDateString("id-ID", {
      day: "numeric",
      month: "short",
      year: "numeric",
      timeZone: zone,
    });
    const etaDateHead = new Date(etaMs).toLocaleDateString("id-ID", {
      weekday: "short",
      day: "numeric",
      month: "short",
      timeZone: zone,
    });
    const etaTimeHead = new Date(etaMs).toLocaleTimeString("id-ID", {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
      timeZone: zone,
    });

    const elapsedMs = Math.max(0, Math.min(etaMs - startMs, Date.now() - startMs));
    const totalMs = Math.max(1, etaMs - startMs);
    const progressPct = Math.round((elapsedMs / totalMs) * 100);
    const elapsedH = Math.round((elapsedMs / 3600_000) * 10) / 10;

    return {
      dateRangeLabel: `${startLabel}–${endLabel}`,
      etaHeadline: `${etaDateHead} · ${etaTimeHead}`,
      etaShort: `${etaDateHead} · ${etaTimeHead} ${tz}`,
      etaDetail: `${tz} · Durasi perjalanan ±${stats.durationH} jam`,
      progressPct,
      elapsedH,
      totalH: stats.durationH,
    };
  }, [effectiveDepartIso, effectiveEtaIso, originHub.lon, destHub.lon, stats.durationH]);

  return {
    hubs,
    commodities,
    liveShipments,
    activeLiveShipment,
    snapshot: snapshotQuery.data ?? null,
    originHub,
    destHub,
    vehicle: activeVehicle,
    requestedVehicle: vehicle,
    transportPlan: stats.plan,
    routeGeoCoords: activeLiveShipment?.route_geojson?.coordinates ?? null,
    refCode: activeLiveShipment ? `ID ${activeLiveShipment.ref_code}` : `ID ${shipmentRef}`,
    stats,
    weatherModel,
    cargoSummary,
    timingSummary,
    effectiveDepartIso,
    effectiveEtaIso,
  };
}
