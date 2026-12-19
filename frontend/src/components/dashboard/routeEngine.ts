import type { BmkgForecast, BmkgSlot, BmkgWaveRegion } from "../../api/bmkg";
import type { VehicleKind } from "../../stores/useRoutePlanStore";
import type { Commodity, Hub } from "../../types/api";

const EARTH_KM = 6371;

export const VEHICLE_META: Record<
  VehicleKind,
  { labelId: string; labelEn: string; hintId: string; hintEn: string; speedKmH: number; laneFactor: number }
> = {
  auto: {
    labelId: "Otomatis (Darat / Kapal)",
    labelEn: "Auto (Road / Sea)",
    hintId: "Darat jika satu pulau, otomatis naik kapal jika menyeberang",
    hintEn: "Road by truck on same island, auto-boards ship across islands",
    speedKmH: 48,
    laneFactor: 1.22,
  },
  reefer_truck: {
    labelId: "Truk berpendingin",
    labelEn: "Reefer truck",
    hintId: "Jalur darat; otomatis naik kapal Ro-Ro bila menyeberang",
    hintEn: "Overland truck; auto-boards Ro-Ro ship when crossing sea",
    speedKmH: 48,
    laneFactor: 1.22,
  },
  pickup_box: {
    labelId: "Mobil boks",
    labelEn: "Box van",
    hintId: "Muatan ringan darat; otomatis penyeberangan bila beda pulau",
    hintEn: "Light van overland; auto-ferry when crossing islands",
    speedKmH: 52,
    laneFactor: 1.22,
  },
  reefer_ship: {
    labelId: "Kapal kargo reefer",
    labelEn: "Reefer cargo ship",
    hintId: "Jalur laut pelabuhan ke pelabuhan",
    hintEn: "Port-to-port sea lane",
    speedKmH: 26,
    laneFactor: 1.25,
  },
  multimodal: {
    labelId: "Multimoda (Truk + Kapal)",
    labelEn: "Multimodal (Truck + Ship)",
    hintId: "Truk pengumpan ke pelabuhan lalu menyeberang dengan kapal",
    hintEn: "Feeder truck to port then sea crossing by ship",
    speedKmH: 30,
    laneFactor: 1.25,
  },
};

export const SELECTABLE_VEHICLES: VehicleKind[] = [
  "auto",
  "reefer_truck",
  "pickup_box",
  "reefer_ship",
];

export type IslandId =
  | "Jawa"
  | "Sumatera"
  | "Kepri"
  | "Babel"
  | "Bali"
  | "NTB"
  | "NTT"
  | "Kalimantan"
  | "Sulawesi"
  | "Maluku"
  | "Maluku Utara"
  | "Papua";

export function getHubIsland(hub: Pick<Hub, "code" | "lat" | "lon">): IslandId {
  switch (hub.code) {
    case "JKT":
    case "SUB":
    case "SMG":
    case "BRB":
    case "BATU":
    case "BDG":
    case "JOG":
    case "SRG":
      return "Jawa";
    case "MDN":
    case "BTJ":
    case "PDG":
    case "PKU":
    case "PLG":
    case "TKG":
    case "DJB":
    case "BKS":
      return "Sumatera";
    case "BTH":
      return "Kepri";
    case "PGK":
      return "Babel";
    case "DPS":
      return "Bali";
    case "MTR":
      return "NTB";
    case "KPG":
      return "NTT";
    case "BDJ":
    case "BPN":
    case "PTK":
    case "PKY":
    case "TRK":
      return "Kalimantan";
    case "MKS":
    case "BTG":
    case "BTL":
    case "MDC":
    case "PLW":
    case "KDI":
    case "GTO":
    case "MJU":
      return "Sulawesi";
    case "AMQ":
      return "Maluku";
    case "TTE":
      return "Maluku Utara";
    case "SOQ":
    case "DJJ":
    case "MKQ":
    case "MKW":
    case "TIM":
    case "WMX":
      return "Papua";
    default:
      if (hub.lon < 106.0 && hub.lat > -6.0) return "Sumatera";
      if (hub.lon <= 114.6 && hub.lat < -5.5) return "Jawa";
      if (hub.lon <= 116.5 && hub.lat < -7.5) return "Bali";
      if (hub.lon <= 118.9 && hub.lat > -4.5) return "Kalimantan";
      if (hub.lon <= 125.8) return "Sulawesi";
      if (hub.lon <= 132.0) return "Maluku";
      return "Papua";
  }
}

export function hubRegionGroup(hub: Pick<Hub, "code" | "lat" | "lon">): string {
  switch (getHubIsland(hub)) {
    case "Jawa":
      return "Jawa";
    case "Sumatera":
    case "Kepri":
    case "Babel":
      return "Sumatera";
    case "Bali":
    case "NTB":
    case "NTT":
      return "Bali & Nusra";
    case "Kalimantan":
      return "Kalimantan";
    case "Sulawesi":
      return "Sulawesi";
    case "Maluku":
    case "Maluku Utara":
    case "Papua":
      return "Maluku & Papua";
  }
}

export function isInlandHub(code: string): boolean {
  return (
    code === "BDG" ||
    code === "BRB" ||
    code === "BATU" ||
    code === "JOG" ||
    code === "PKU" ||
    code === "PKY" ||
    code === "WMX"
  );
}

const FEEDER_PORTS: Record<string, { code: string; city: string; name: string; lat: number; lon: number }> = {
  BDG: { code: "JKT", city: "Jakarta", name: "Pelabuhan Tj. Priok", lat: -6.28, lon: 106.87 },
  BRB: { code: "SMG", city: "Semarang", name: "Pelabuhan Tj. Emas", lat: -6.97, lon: 110.42 },
  JOG: { code: "SMG", city: "Semarang", name: "Pelabuhan Tj. Emas", lat: -6.97, lon: 110.42 },
  BATU: { code: "SUB", city: "Surabaya", name: "Pelabuhan Tj. Perak", lat: -7.25, lon: 112.75 },
  PKU: { code: "BTH", city: "Batam", name: "Pelabuhan Sekupang", lat: 1.14, lon: 104.01 },
  PKY: { code: "BDJ", city: "Banjarmasin", name: "Pelabuhan Trisakti", lat: -3.32, lon: 114.59 },
  WMX: { code: "DJJ", city: "Jayapura", name: "Pelabuhan Jayapura", lat: -2.6, lon: 140.68 },
};

export interface RouteLeg {
  kind: "road" | "sea";
  mode: "truck" | "pickup" | "ship";
  modeLabelId: string;
  modeLabelEn: string;
  fromLabel: string;
  toLabel: string;
  coords: [number, number][];
  distanceKm: number;
  durationH: number;
}

export interface TransportPlan {
  requestedVehicle: VehicleKind;
  effectiveVehicle: Exclude<VehicleKind, "auto">;
  sameIsland: boolean;
  isLandOnly: boolean;
  isMultimodal: boolean;
  usesSea: boolean;
  autoBoardedShip: boolean;
  originIsland: IslandId;
  destIsland: IslandId;
  transferPort: { code: string; city: string; name: string; lat: number; lon: number } | null;
  summaryId: string;
  summaryEn: string;
  reasonId: string;
  reasonEn: string;
  legs: RouteLeg[];
  coords: [number, number][];
  distanceKm: number;
  roadKm: number;
  seaKm: number;
  nauticalMiles: number;
  durationH: number;
}

export function haversineKm(aLat: number, aLon: number, bLat: number, bLon: number): number {
  const rad = Math.PI / 180;
  const dLat = (bLat - aLat) * rad;
  const dLon = (bLon - aLon) * rad;
  const h =
    Math.sin(dLat / 2) ** 2 +
    Math.cos(aLat * rad) * Math.cos(bLat * rad) * Math.sin(dLon / 2) ** 2;
  return 2 * EARTH_KM * Math.asin(Math.sqrt(h));
}

const SEA_NODES: [number, number][] = [
  [1.8, 102.6],  // 0: Selat Malaka Selatan
  [0.9, 105.4],  // 1: Laut Natuna / Kepri
  [-2.4, 108.2], // 2: Selat Karimata
  [-5.9, 105.8], // 3: Selat Sunda
  [-5.7, 107.6], // 4: Laut Jawa Barat
  [-5.9, 110.5], // 5: Laut Jawa Tengah
  [-6.4, 113.5], // 6: Laut Jawa Timur
  [-4.8, 118.2], // 7: Selat Makassar Selatan
  [-1.1, 118.4], // 8: Selat Makassar Tengah
  [2.1, 121.6],  // 9: Laut Sulawesi
  [-4.8, 123.6], // 10: Laut Banda Barat
  [-8.1, 116.2], // 11: Selat Lombok / Laut Bali
  [-9.3, 121.5], // 12: Laut Sawu / Flores (NTB-NTT)
  [0.4, 126.4],  // 13: Laut Maluku / Halmahera
  [-1.6, 130.5], // 14: Laut Seram / Sorong
  [-1.3, 136.5], // 15: Teluk Cenderawasih / Papua Utara
  [-6.2, 134.5], // 16: Laut Arafura (Aru-Merauke)
];

const SEA_EDGES: [number, number][] = [
  [0, 1],
  [1, 2],
  [2, 3],
  [2, 4],
  [3, 4],
  [4, 5],
  [5, 6],
  [6, 7],
  [6, 11],
  [7, 8],
  [7, 10],
  [8, 9],
  [9, 13],
  [10, 11],
  [10, 12],
  [10, 13],
  [10, 14],
  [10, 16],
  [11, 12],
  [13, 14],
  [14, 15],
  [14, 16],
  [1, 4],
];

function polylineKm(coords: [number, number][]): number {
  let total = 0;
  for (let i = 1; i < coords.length; i++) {
    total += haversineKm(coords[i - 1][1], coords[i - 1][0], coords[i][1], coords[i][0]);
  }
  return total;
}

function roadWaypoints(
  a: Pick<Hub, "code" | "lat" | "lon">,
  b: Pick<Hub, "code" | "lat" | "lon">
): [number, number][] {
  const sameJawa = getHubIsland(a) === "Jawa" && getHubIsland(b) === "Jawa";
  if (sameJawa) {
    // Keep Trans-Jawa corridor firmly overland south of Java Sea coastline.
    return [
      [a.lon, a.lat],
      [(a.lon + b.lon) / 2, (a.lat + b.lat) / 2 - 0.12],
      [b.lon, b.lat],
    ];
  }
  return [
    [a.lon, a.lat],
    [(a.lon + b.lon) / 2, (a.lat + b.lat) / 2],
    [b.lon, b.lat],
  ];
}

/** Computes navigable `[lon, lat]` sea waypoints around Indonesian islands. */
export function seaLaneGeoCoords(
  a: { lat: number; lon: number },
  b: { lat: number; lon: number },
  vehicle: VehicleKind = "reefer_ship"
): [number, number][] {
  if ((vehicle !== "reefer_ship" && vehicle !== "multimodal") || haversineKm(a.lat, a.lon, b.lat, b.lon) < 220) {
    return [
      [a.lon, a.lat],
      [(a.lon + b.lon) / 2, (a.lat + b.lat) / 2],
      [b.lon, b.lat],
    ];
  }

  const nearest = (pt: { lat: number; lon: number }) => {
    let bestIdx = 0;
    let bestD = Infinity;
    SEA_NODES.forEach(([lat, lon], idx) => {
      const d = haversineKm(pt.lat, pt.lon, lat, lon);
      if (d < bestD) {
        bestD = d;
        bestIdx = idx;
      }
    });
    return bestIdx;
  };

  const start = nearest(a);
  const goal = nearest(b);
  const n = SEA_NODES.length;
  const dist = new Array<number>(n).fill(Infinity);
  const prev = new Array<number | null>(n).fill(null);
  const visited = new Array<boolean>(n).fill(false);
  dist[start] = 0;

  for (let iter = 0; iter < n; iter++) {
    let u = -1;
    let best = Infinity;
    for (let i = 0; i < n; i++) {
      if (!visited[i] && dist[i] < best) {
        best = dist[i];
        u = i;
      }
    }
    if (u === -1 || u === goal) break;
    visited[u] = true;
    for (const [x, y] of SEA_EDGES) {
      const v = x === u ? y : y === u ? x : -1;
      if (v === -1) continue;
      const w = haversineKm(SEA_NODES[u][0], SEA_NODES[u][1], SEA_NODES[v][0], SEA_NODES[v][1]);
      if (dist[u] + w < dist[v]) {
        dist[v] = dist[u] + w;
        prev[v] = u;
      }
    }
  }

  const path: number[] = [];
  let cur: number | null = goal;
  while (cur !== null) {
    path.push(cur);
    if (cur === start) break;
    cur = prev[cur];
  }
  path.reverse();

  const coords: [number, number][] = [[a.lon, a.lat]];
  for (const idx of path) {
    const [lat, lon] = SEA_NODES[idx];
    if (
      haversineKm(a.lat, a.lon, lat, lon) > 45 &&
      haversineKm(b.lat, b.lon, lat, lon) > 45
    ) {
      coords.push([lon, lat]);
    }
  }
  coords.push([b.lon, b.lat]);
  return coords;
}

/**
 * Resolves integrated land/sea transport plan for any origin & destination pair:
 * - Same island -> overland truck / box van (unless long coastal ship forced).
 * - Cross-island -> automatically boards a ship (with feeder truck if inland).
 */
export function resolveTransportPlan(
  origin: Hub,
  dest: Hub,
  requestedVehicle: VehicleKind = "auto"
): TransportPlan {
  const originIsland = getHubIsland(origin);
  const destIsland = getHubIsland(dest);
  const sameIsland = originIsland === destIsland;
  const originInland = isInlandHub(origin.code);
  const destInland = isInlandHub(dest.code);
  const straightKm = haversineKm(origin.lat, origin.lon, dest.lat, dest.lon);

  if (sameIsland) {
    const forceCoastalShip =
      requestedVehicle === "reefer_ship" && !originInland && !destInland && straightKm >= 220;

    if (forceCoastalShip) {
      const seaCoords = seaLaneGeoCoords(origin, dest, "reefer_ship");
      const seaKm = Math.max(40, Math.round(polylineKm(seaCoords) * 1.05));
      const durationH = Math.max(2, Math.round(seaKm / VEHICLE_META.reefer_ship.speedKmH));
      return {
        requestedVehicle,
        effectiveVehicle: "reefer_ship",
        sameIsland: true,
        isLandOnly: false,
        isMultimodal: false,
        usesSea: true,
        autoBoardedShip: false,
        originIsland,
        destIsland,
        transferPort: null,
        summaryId: "Kapal kargo reefer (pesisir)",
        summaryEn: "Reefer cargo ship (coastal)",
        reasonId: `Rute pesisir ${originIsland} via kapal kargo reefer.`,
        reasonEn: `Coastal ${originIsland} route by reefer cargo ship.`,
        legs: [
          {
            kind: "sea",
            mode: "ship",
            modeLabelId: "Kapal kargo reefer",
            modeLabelEn: "Reefer cargo ship",
            fromLabel: origin.city,
            toLabel: dest.city,
            coords: seaCoords,
            distanceKm: seaKm,
            durationH,
          },
        ],
        coords: seaCoords,
        distanceKm: seaKm,
        roadKm: 0,
        seaKm,
        nauticalMiles: Math.max(20, Math.round(seaKm * 0.539957)),
        durationH,
      };
    }

    const landMode: "pickup_box" | "reefer_truck" =
      requestedVehicle === "pickup_box" ? "pickup_box" : "reefer_truck";
    const meta = VEHICLE_META[landMode];
    const coords = roadWaypoints(origin, dest);
    const roadKm = Math.max(25, Math.round(polylineKm(coords) * meta.laneFactor));
    const durationH = Math.max(1, Math.round(roadKm / meta.speedKmH));
    const isPickup = landMode === "pickup_box";
    return {
      requestedVehicle,
      effectiveVehicle: landMode,
      sameIsland: true,
      isLandOnly: true,
      isMultimodal: false,
      usesSea: false,
      autoBoardedShip: false,
      originIsland,
      destIsland,
      transferPort: null,
      summaryId: `${meta.labelId} · Jalur Darat`,
      summaryEn: `${meta.labelEn} · Overland`,
      reasonId: `Satu pulau (${originIsland}) — cukup lewat darat dengan ${isPickup ? "mobil boks" : "truk berpendingin"}.`,
      reasonEn: `Same island (${originIsland}) — overland ${isPickup ? "box van" : "reefer truck"} is sufficient.`,
      legs: [
        {
          kind: "road",
          mode: isPickup ? "pickup" : "truck",
          modeLabelId: meta.labelId,
          modeLabelEn: meta.labelEn,
          fromLabel: origin.city,
          toLabel: dest.city,
          coords,
          distanceKm: roadKm,
          durationH,
        },
      ],
      coords,
      distanceKm: roadKm,
      roadKm,
      seaKm: 0,
      nauticalMiles: 0,
      durationH,
    };
  }

  // Cross-island: automatically boards a ship (with road leg(s) if inland or truck/pickup/Ro-Ro).
  const roadMode: "pickup" | "truck" = requestedVehicle === "pickup_box" ? "pickup" : "truck";
  const roadMeta = roadMode === "pickup" ? VEHICLE_META.pickup_box : VEHICLE_META.reefer_truck;
  const feederPort = originInland ? FEEDER_PORTS[origin.code] ?? null : null;
  const destFeederPort = destInland ? FEEDER_PORTS[dest.code] ?? null : null;
  const javaBaliRoro =
    (originIsland === "Jawa" && destIsland === "Bali") ||
    (originIsland === "Bali" && destIsland === "Jawa");

  const legs: RouteLeg[] = [];
  let seaStart: { lat: number; lon: number; city: string } = origin;
  let seaEnd: { lat: number; lon: number; city: string } = dest;

  if (feederPort) {
    const leg1Coords = roadWaypoints(origin, { code: feederPort.code, lat: feederPort.lat, lon: feederPort.lon });
    const leg1Km = Math.max(25, Math.round(polylineKm(leg1Coords) * roadMeta.laneFactor));
    const leg1H = Math.max(1, Math.round(leg1Km / roadMeta.speedKmH));
    legs.push({
      kind: "road",
      mode: roadMode,
      modeLabelId: `${roadMeta.labelId} (Darat → Pelabuhan)`,
      modeLabelEn: `${roadMeta.labelEn} (Road → Port)`,
      fromLabel: origin.city,
      toLabel: feederPort.city,
      coords: leg1Coords,
      distanceKm: leg1Km,
      durationH: leg1H,
    });
    seaStart = feederPort;
  } else if (javaBaliRoro && originIsland === "Jawa" && origin.code !== "SUB") {
    const banyuwangi = { code: "BWX", city: "Ketapang", lat: -8.14, lon: 114.4 };
    const leg1Coords = roadWaypoints(origin, banyuwangi);
    const leg1Km = Math.max(40, Math.round(polylineKm(leg1Coords) * roadMeta.laneFactor));
    const leg1H = Math.max(2, Math.round(leg1Km / roadMeta.speedKmH));
    legs.push({
      kind: "road",
      mode: roadMode,
      modeLabelId: `${roadMeta.labelId} (Tol Darat)`,
      modeLabelEn: `${roadMeta.labelEn} (Highway)`,
      fromLabel: origin.city,
      toLabel: "Pel. Ketapang",
      coords: leg1Coords,
      distanceKm: leg1Km,
      durationH: leg1H,
    });
    seaStart = banyuwangi;
  }

  if (destFeederPort) {
    seaEnd = destFeederPort;
  }

  const seaCoords = seaLaneGeoCoords(seaStart, seaEnd, "reefer_ship");
  const seaKm = Math.max(30, Math.round(polylineKm(seaCoords) * 1.05));
  const seaH = Math.max(2, Math.round(seaKm / VEHICLE_META.reefer_ship.speedKmH));
  legs.push({
    kind: "sea",
    mode: "ship",
    modeLabelId: javaBaliRoro
      ? "Kapal Ro-Ro Penyeberangan"
      : requestedVehicle === "reefer_truck" || requestedVehicle === "pickup_box"
        ? "Kapal Ro-Ro / Kargo Reefer"
        : "Kapal kargo reefer",
    modeLabelEn: javaBaliRoro ? "Ro-Ro Ferry Crossing" : "Reefer cargo ship",
    fromLabel: seaStart.city,
    toLabel: seaEnd.city,
    coords: seaCoords,
    distanceKm: seaKm,
    durationH: seaH,
  });

  if (destFeederPort) {
    const leg3Coords = roadWaypoints(
      { code: destFeederPort.code, lat: destFeederPort.lat, lon: destFeederPort.lon },
      dest
    );
    const leg3Km = Math.max(25, Math.round(polylineKm(leg3Coords) * roadMeta.laneFactor));
    const leg3H = Math.max(1, Math.round(leg3Km / roadMeta.speedKmH));
    legs.push({
      kind: "road",
      mode: roadMode,
      modeLabelId: `${roadMeta.labelId} (Pelabuhan → Tujuan)`,
      modeLabelEn: `${roadMeta.labelEn} (Port → Dest)`,
      fromLabel: destFeederPort.city,
      toLabel: dest.city,
      coords: leg3Coords,
      distanceKm: leg3Km,
      durationH: leg3H,
    });
  }

  const coords: [number, number][] = [];
  for (const leg of legs) {
    for (const pt of leg.coords) {
      const last = coords[coords.length - 1];
      if (!last || last[0] !== pt[0] || last[1] !== pt[1]) {
        coords.push(pt);
      }
    }
  }

  const roadKm = legs.filter((l) => l.kind === "road").reduce((s, l) => s + l.distanceKm, 0);
  const totalSeaKm = legs.filter((l) => l.kind === "sea").reduce((s, l) => s + l.distanceKm, 0);
  const distanceKm = roadKm + totalSeaKm;
  const durationH = legs.reduce((s, l) => s + l.durationH, 0);
  const isMultimodal =
    legs.some((l) => l.kind === "road") ||
    requestedVehicle === "reefer_truck" ||
    requestedVehicle === "pickup_box";
  const autoBoardedShip = requestedVehicle !== "reefer_ship";

  return {
    requestedVehicle,
    effectiveVehicle: isMultimodal ? "multimodal" : "reefer_ship",
    sameIsland: false,
    isLandOnly: false,
    isMultimodal,
    usesSea: true,
    autoBoardedShip,
    originIsland,
    destIsland,
    transferPort: feederPort,
    summaryId: isMultimodal ? "Multimoda · Truk + Kapal" : "Kapal kargo reefer · Jalur Laut",
    summaryEn: isMultimodal ? "Multimodal · Truck + Ship" : "Reefer cargo ship · Sea Lane",
    reasonId: isMultimodal
      ? `Menyeberang ${originIsland} → ${destIsland} — muatan truk otomatis naik kapal${feederPort ? ` via ${feederPort.city}` : ""}.`
      : `Lintas pulau ${originIsland} → ${destIsland} — otomatis memakai kapal kargo reefer.`,
    reasonEn: isMultimodal
      ? `Crossing ${originIsland} → ${destIsland} — truck cargo automatically boards ship${feederPort ? ` via ${feederPort.city}` : ""}.`
      : `Inter-island ${originIsland} → ${destIsland} — automatically uses reefer cargo ship.`,
    legs,
    coords,
    distanceKm,
    roadKm,
    seaKm: totalSeaKm,
    nauticalMiles: Math.max(15, Math.round(totalSeaKm * 0.539957)),
    durationH,
  };
}

export function routeStats(origin: Hub, dest: Hub, vehicle: VehicleKind) {
  const plan = resolveTransportPlan(origin, dest, vehicle);
  const meta = VEHICLE_META[plan.effectiveVehicle];
  return {
    distanceKm: plan.distanceKm,
    roadKm: plan.roadKm,
    seaKm: plan.seaKm,
    nauticalMiles: plan.nauticalMiles,
    durationH: plan.durationH,
    meta,
    coords: plan.coords,
    plan,
  };
}

/**
 * Samples a point along a geographic [lon, lat] polyline at normalized distance t in [0, 1].
 */
export function sampleGeoPolyline(coords: [number, number][], t: number): [number, number] {
  if (coords.length === 0) return [117.5, -2.5];
  if (coords.length === 1) return coords[0];
  const clamped = Math.min(1, Math.max(0, t));
  const segLens: number[] = [];
  let total = 0;
  for (let i = 1; i < coords.length; i++) {
    const len = Math.hypot(coords[i][0] - coords[i - 1][0], coords[i][1] - coords[i - 1][1]);
    segLens.push(len);
    total += len;
  }
  if (total === 0) return coords[0];
  let target = total * clamped;
  for (let i = 0; i < segLens.length; i++) {
    if (target <= segLens[i] || i === segLens.length - 1) {
      const ratio = segLens[i] === 0 ? 0 : target / segLens[i];
      return [
        coords[i][0] + (coords[i + 1][0] - coords[i][0]) * ratio,
        coords[i][1] + (coords[i + 1][1] - coords[i][1]) * ratio,
      ];
    }
    target -= segLens[i];
  }
  return coords[coords.length - 1];
}

export function timezoneForLon(lon: number): "WIB" | "WITA" | "WIT" {
  if (lon >= 127.5) return "WIT";
  if (lon >= 115.0) return "WITA";
  return "WIB";
}

export function ianaForLon(lon: number): string {
  if (lon >= 127.5) return "Asia/Jayapura";
  if (lon >= 115.0) return "Asia/Makassar";
  return "Asia/Jakarta";
}

export function computeCommodityShrinkage(
  commodity: Commodity,
  departKg: number,
  durationH: number,
  scheduleFactor = 1
): { shrinkPct: number; shrinkKg: number; arrivalKg: number } {
  const ratePerH = Number(commodity.shrink_rate_per_h) || 0.0015;
  const q10 = Number((commodity as Commodity & { q10?: string }).q10) || 2.2;
  const targetTemp = Number(commodity.target_temp_c) || 4;
  const transitTemp = targetTemp + (commodity.requires_cold_chain ? 1 : 4);
  const tempFactor = q10 ** ((transitTemp - targetTemp) / 10);
  const rawPct = Math.min(25, Math.max(0.2, ratePerH * durationH * tempFactor * scheduleFactor * 100));
  const shrinkPct = Number(rawPct.toFixed(2));
  const shrinkKg = Math.round((departKg * shrinkPct) / 100);
  const arrivalKg = Math.max(0, departKg - shrinkKg);
  return { shrinkPct, shrinkKg, arrivalKg };
}

export type DynamicWeatherKind = "sun" | "cloud" | "rain" | "cloud-green";

export interface DynamicWaypoint {
  id: string;
  name: string;
  dayKey: string;
  dayLabel: string;
  timeText: string;
  conditionText: string;
  conditionShort: string;
  tempC: number | null;
  rainPct: number | null;
  kind: DynamicWeatherKind;
  lon: number;
  lat: number;
  fromBmkg: boolean;
}

function slotRainPct(slot: BmkgSlot): number {
  const desc = (slot.weather_desc ?? "").toLowerCase();
  if (desc.includes("lebat") || desc.includes("petir")) return 85;
  if (desc.includes("sedang")) return 70;
  if (desc.includes("ringan") || desc.includes("hujan")) return 55;
  if ((slot.tp ?? 0) > 2) return 75;
  if ((slot.tp ?? 0) > 0.2) return 45;
  if (desc.includes("berawan")) return 25;
  return Math.min(35, Math.max(10, Math.round((slot.hu ?? 50) * 0.25)));
}

function kindFromRain(rainPct: number | null, isDest = false): DynamicWeatherKind {
  if (rainPct === null) return isDest ? "cloud-green" : "cloud";
  if (rainPct >= 50) return "rain";
  if (isDest && rainPct < 40) return "cloud-green";
  if (rainPct <= 20) return "sun";
  return "cloud";
}

export function buildDynamicWaypoints(params: {
  origin: Hub;
  dest: Hub;
  vehicle: VehicleKind;
  departIso: string;
  durationH: number;
  bmkgOrigin: BmkgForecast | null;
  bmkgDest: BmkgForecast | null;
  waves: BmkgWaveRegion[];
  bmkgLoading?: boolean;
}): {
  waypoints: DynamicWaypoint[];
  dayTabs: { key: string; label: string }[];
  alertTitle: string;
  alertDesc: string;
  hasBmkgLive: boolean;
} {
  const { origin, dest, vehicle, departIso, durationH, bmkgOrigin, bmkgDest, waves, bmkgLoading } =
    params;
  const plan = resolveTransportPlan(origin, dest, vehicle);
  const geoCoords = plan.coords;
  const geo1 = geoCoords[0] ?? [origin.lon, origin.lat];
  const geo2 = geoCoords[geoCoords.length - 1] ?? [dest.lon, dest.lat];
  const mid1Geo = sampleGeoPolyline(geoCoords, 0.35);
  const mid2Geo = sampleGeoPolyline(geoCoords, 0.68);

  const departDate = new Date(departIso);
  const startMs = Number.isNaN(departDate.getTime()) ? Date.now() : departDate.getTime();

  const fmtDay = (ms: number, lon: number) =>
    new Date(ms).toLocaleDateString("id-ID", {
      weekday: "short",
      day: "numeric",
      month: "short",
      timeZone: ianaForLon(lon),
    });

  const fmtTime = (ms: number, lon: number) => {
    const t = new Date(ms).toLocaleTimeString("id-ID", {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
      timeZone: ianaForLon(lon),
    });
    return `${t} ${timezoneForLon(lon)}`;
  };

  const t0 = startMs;
  const t1 = startMs + durationH * 0.35 * 3600_000;
  const t2 = startMs + durationH * 0.68 * 3600_000;
  const t3 = startMs + durationH * 3600_000;

  const oSlot = bmkgOrigin?.days?.[0]?.slots?.[0] ?? null;
  const m1Slot = bmkgOrigin?.days?.[0]?.slots?.[2] ?? oSlot;
  const m2Slot = bmkgDest?.days?.[1]?.slots?.[0] ?? bmkgDest?.days?.[0]?.slots?.[2] ?? null;
  const dSlot = bmkgDest?.days?.[1]?.slots?.[1] ?? bmkgDest?.days?.[0]?.slots?.[3] ?? bmkgDest?.days?.[0]?.slots?.[0] ?? null;

  const waveAlert = plan.usesSea
    ? waves.find((r) =>
        r.areas.some((a) => a.category.toLowerCase() !== "rendah" && a.category.toLowerCase() !== "tenang")
      )
    : undefined;

  const unavailableLabel = bmkgLoading ? "Memuat BMKG…" : "Data BMKG belum tersedia";

  const makeSlotMeta = (slot: BmkgSlot | null, waveBoost = false) => {
    if (!slot) {
      return {
        tempC: null as number | null,
        rainPct: waveBoost && waveAlert ? 70 : (null as number | null),
        desc: waveBoost && waveAlert ? "Gelombang tinggi" : unavailableLabel,
        fromBmkg: false,
      };
    }
    const rain = waveBoost && waveAlert ? Math.max(70, slotRainPct(slot)) : slotRainPct(slot);
    return {
      tempC: slot.t !== null ? Math.round(slot.t) : null,
      rainPct: rain,
      desc: slot.weather_desc ?? "Prakiraan BMKG",
      fromBmkg: true,
    };
  };

  const oMeta = makeSlotMeta(oSlot);
  const m1Meta = makeSlotMeta(m1Slot);
  const m2Meta = makeSlotMeta(m2Slot, true);
  const dMeta = makeSlotMeta(dSlot);

  const day0Key = new Date(t0).toISOString().slice(0, 10);
  const day3Key = new Date(t3).toISOString().slice(0, 10);
  const day0Label = fmtDay(t0, origin.lon);
  const day3Label = fmtDay(t3, dest.lon);

  const waypoints: DynamicWaypoint[] = [
    {
      id: origin.code,
      name: origin.city,
      dayKey: day0Key,
      dayLabel: day0Label,
      timeText: fmtTime(t0, origin.lon),
      conditionText: `${fmtTime(t0, origin.lon)} · ${oMeta.desc}`,
      conditionShort: oMeta.desc,
      tempC: oMeta.tempC,
      rainPct: oMeta.rainPct,
      kind: kindFromRain(oMeta.rainPct),
      lon: geo1[0],
      lat: geo1[1],
      fromBmkg: oMeta.fromBmkg,
    },
    {
      id: "corridor-1",
      name: plan.isLandOnly
        ? `Ruas darat ${origin.city}`
        : plan.transferPort
          ? `Pel. ${plan.transferPort.city}`
          : `Perairan ${origin.city}`,
      dayKey: new Date(t1).toISOString().slice(0, 10),
      dayLabel: fmtDay(t1, (origin.lon + dest.lon) / 2),
      timeText: fmtTime(t1, (origin.lon + dest.lon) / 2),
      conditionText: `${fmtTime(t1, (origin.lon + dest.lon) / 2)} · ${m1Meta.desc}`,
      conditionShort: m1Meta.desc,
      tempC: m1Meta.tempC,
      rainPct: m1Meta.rainPct,
      kind: kindFromRain(m1Meta.rainPct),
      lon: mid1Geo[0],
      lat: mid1Geo[1],
      fromBmkg: m1Meta.fromBmkg,
    },
    {
      id: "corridor-2",
      name: plan.isLandOnly ? `Tol menuju ${dest.city}` : `Jalur menuju ${dest.city}`,
      dayKey: new Date(t2).toISOString().slice(0, 10),
      dayLabel: fmtDay(t2, dest.lon),
      timeText: fmtTime(t2, dest.lon),
      conditionText: `${fmtDay(t2, dest.lon)}, ${fmtTime(t2, dest.lon)} · ${m2Meta.desc}`,
      conditionShort: m2Meta.desc,
      tempC: m2Meta.tempC,
      rainPct: m2Meta.rainPct,
      kind: kindFromRain(m2Meta.rainPct),
      lon: mid2Geo[0],
      lat: mid2Geo[1],
      fromBmkg: m2Meta.fromBmkg,
    },
    {
      id: dest.code,
      name: dest.city,
      dayKey: day3Key,
      dayLabel: day3Label,
      timeText: fmtTime(t3, dest.lon),
      conditionText: `${day3Label}, ${fmtTime(t3, dest.lon)} · ${dMeta.desc}`,
      conditionShort: dMeta.desc,
      tempC: dMeta.tempC,
      rainPct: dMeta.rainPct,
      kind: kindFromRain(dMeta.rainPct, true),
      lon: geo2[0],
      lat: geo2[1],
      fromBmkg: dMeta.fromBmkg,
    },
  ];

  const uniqueDays = new Map<string, string>();
  uniqueDays.set(day0Key, day0Label);
  uniqueDays.set(day3Key, day3Label);

  const dayTabs = [
    { key: "all", label: "Semua titik" },
    ...[...uniqueDays.entries()].slice(0, 2).map(([key, label]) => ({ key, label })),
  ];

  const hasBmkgLive = Boolean(bmkgOrigin || bmkgDest || waves.length > 0);
  const riskiest = [...waypoints]
    .filter((w) => w.rainPct !== null)
    .sort((a, b) => (b.rainPct ?? 0) - (a.rainPct ?? 0))[0];

  const alertTitle = waveAlert
    ? `Peringatan gelombang: ${waveAlert.region}`
    : riskiest && (riskiest.rainPct ?? 0) >= 50
      ? `Waspada hujan di ${riskiest.name}`
      : hasBmkgLive
        ? `Prakiraan BMKG ${origin.city} → ${dest.city}`
        : `BMKG live belum terhubung`;

  const alertDesc = waveAlert
    ? `${waveAlert.synoptic.slice(0, 120)}${waveAlert.synoptic.length > 120 ? "…" : ""}`
    : riskiest
      ? `Peluang hujan ${riskiest.rainPct}% saat estimasi lintas ${riskiest.timeText}.`
      : "Pastikan backend aktif dengan BMKG_LIVE=true untuk memuat prakiraan cuaca BMKG secara langsung.";

  return {
    waypoints,
    dayTabs,
    alertTitle,
    alertDesc,
    hasBmkgLive,
  };
}
