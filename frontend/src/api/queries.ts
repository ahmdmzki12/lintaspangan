import { useQuery } from "@tanstack/react-query";
import type { BmkgForecast, BmkgQuake, BmkgWaveRegion } from "./bmkg";
import { getJson, postJson, tenantInfoRequest, type TenantInfo } from "./client";
import { loadSnapshot, type PriceSnapshot } from "./snapshot";
import type { FleetShipment, PaymentRecord, ShipmentDetail } from "./w3";
import type {
  Commodity,
  Hub,
  PriceRow,
  PricesResponse,
} from "../types/api";

/** Mirrors `backend/seeds/hubs.json` when backend DB is unreachable. */
export const SEEDED_HUBS: Hub[] = [
  { id: 1, code: "JKT", name: "Pasar Induk Kramat Jati", city: "Jakarta", kind: "PASAR_INDUK", is_market: true, lat: -6.28, lon: 106.87 },
  { id: 2, code: "SUB", name: "Pasar Keputran", city: "Surabaya", kind: "PASAR_INDUK", is_market: true, lat: -7.25, lon: 112.75 },
  { id: 3, code: "SMG", name: "Pasar Johar", city: "Semarang", kind: "PASAR_INDUK", is_market: true, lat: -6.97, lon: 110.42 },
  { id: 4, code: "DPS", name: "Pasar Badung", city: "Denpasar", kind: "PASAR_INDUK", is_market: true, lat: -8.65, lon: 115.22 },
  { id: 5, code: "MKS", name: "Pasar Terong", city: "Makassar", kind: "PASAR_INDUK", is_market: true, lat: -5.14, lon: 119.42 },
  { id: 6, code: "BTG", name: "Pasar Bitung", city: "Bitung", kind: "PASAR_INDUK", is_market: true, lat: 1.44, lon: 125.13 },
  { id: 7, code: "BDJ", name: "Pasar Sentra Antasari", city: "Banjarmasin", kind: "PASAR_INDUK", is_market: true, lat: -3.32, lon: 114.59 },
  { id: 8, code: "BPN", name: "Pasar Klandasan", city: "Balikpapan", kind: "PASAR_INDUK", is_market: true, lat: -1.27, lon: 116.83 },
  { id: 9, code: "MDN", name: "Pasar Central", city: "Medan", kind: "PASAR_INDUK", is_market: true, lat: 3.59, lon: 98.67 },
  { id: 10, code: "AMQ", name: "Pasar Mardika", city: "Ambon", kind: "PASAR_INDUK", is_market: true, lat: -3.7, lon: 128.18 },
  { id: 11, code: "BRB", name: "Sentra Cabai Brebes", city: "Brebes", kind: "SENTRA_PRODUKSI", is_market: false, lat: -6.87, lon: 109.04 },
  { id: 12, code: "BATU", name: "Sentra Sayur Batu", city: "Batu", kind: "SENTRA_PRODUKSI", is_market: false, lat: -7.87, lon: 112.52 },
  { id: 13, code: "BTL", name: "Pelabuhan Bitung", city: "Bitung", kind: "PELABUHAN", is_market: false, lat: 1.44, lon: 125.13 },
  { id: 14, code: "PTK", name: "Pasar Flamboyan", city: "Pontianak", kind: "PASAR_INDUK", is_market: true, lat: -0.02, lon: 109.34 },
  { id: 15, code: "BDG", name: "Pasar Induk Caringin", city: "Bandung", kind: "PASAR_INDUK", is_market: true, lat: -6.95, lon: 107.58 },
  { id: 16, code: "JOG", name: "Pasar Induk Giwangan", city: "Yogyakarta", kind: "PASAR_INDUK", is_market: true, lat: -7.83, lon: 110.39 },
  { id: 17, code: "BTJ", name: "Pasar Al-Mahirah", city: "Banda Aceh", kind: "PASAR_INDUK", is_market: true, lat: 5.57, lon: 95.34 },
  { id: 18, code: "PDG", name: "Pasar Raya Padang", city: "Padang", kind: "PASAR_INDUK", is_market: true, lat: -0.95, lon: 100.36 },
  { id: 19, code: "PKU", name: "Pasar Induk Pekanbaru", city: "Pekanbaru", kind: "PASAR_INDUK", is_market: true, lat: 0.51, lon: 101.44 },
  { id: 20, code: "BTH", name: "Pasar Induk Jodoh", city: "Batam", kind: "PASAR_INDUK", is_market: true, lat: 1.14, lon: 104.01 },
  { id: 21, code: "PLG", name: "Pasar Induk Jakabaring", city: "Palembang", kind: "PASAR_INDUK", is_market: true, lat: -3.02, lon: 104.78 },
  { id: 22, code: "TKG", name: "Pasar Induk Tamin", city: "Bandar Lampung", kind: "PASAR_INDUK", is_market: true, lat: -5.42, lon: 105.26 },
  { id: 23, code: "MTR", name: "Pasar Mandalika", city: "Mataram", kind: "PASAR_INDUK", is_market: true, lat: -8.59, lon: 116.13 },
  { id: 24, code: "KPG", name: "Pasar Oeba Kupang", city: "Kupang", kind: "PASAR_INDUK", is_market: true, lat: -10.16, lon: 123.59 },
  { id: 25, code: "PKY", name: "Pasar Besar Palangka Raya", city: "Palangka Raya", kind: "PASAR_INDUK", is_market: true, lat: -2.21, lon: 113.92 },
  { id: 26, code: "TRK", name: "Pasar Gusher Tarakan", city: "Tarakan", kind: "PASAR_INDUK", is_market: true, lat: 3.31, lon: 117.59 },
  { id: 27, code: "MDC", name: "Pasar Bersehati", city: "Manado", kind: "PASAR_INDUK", is_market: true, lat: 1.49, lon: 124.84 },
  { id: 28, code: "PLW", name: "Pasar Inpres Manonda", city: "Palu", kind: "PASAR_INDUK", is_market: true, lat: -0.89, lon: 119.86 },
  { id: 29, code: "KDI", name: "Pasar Mandonga", city: "Kendari", kind: "PASAR_INDUK", is_market: true, lat: -3.97, lon: 122.51 },
  { id: 30, code: "TTE", name: "Pasar Higienis Ternate", city: "Ternate", kind: "PASAR_INDUK", is_market: true, lat: 0.79, lon: 127.38 },
  { id: 31, code: "SOQ", name: "Pasar Sentral Remu", city: "Sorong", kind: "PASAR_INDUK", is_market: true, lat: -0.88, lon: 131.26 },
  { id: 32, code: "DJJ", name: "Pasar Youtefa", city: "Jayapura", kind: "PASAR_INDUK", is_market: true, lat: -2.6, lon: 140.68 },
  { id: 33, code: "MKQ", name: "Pasar Wamanggu", city: "Merauke", kind: "PASAR_INDUK", is_market: true, lat: -8.49, lon: 140.4 },
  { id: 34, code: "DJB", name: "Pasar Angso Duo", city: "Jambi", kind: "PASAR_INDUK", is_market: true, lat: -1.59, lon: 103.61 },
  { id: 35, code: "BKS", name: "Pasar Panorama", city: "Bengkulu", kind: "PASAR_INDUK", is_market: true, lat: -3.8, lon: 102.27 },
  { id: 36, code: "PGK", name: "Pasar Pembangunan", city: "Pangkal Pinang", kind: "PASAR_INDUK", is_market: true, lat: -2.13, lon: 106.11 },
  { id: 37, code: "SRG", name: "Pasar Induk Rau", city: "Serang", kind: "PASAR_INDUK", is_market: true, lat: -6.12, lon: 106.16 },
  { id: 38, code: "GTO", name: "Pasar Sentral Gorontalo", city: "Gorontalo", kind: "PASAR_INDUK", is_market: true, lat: 0.54, lon: 123.06 },
  { id: 39, code: "MJU", name: "Pasar Baru Mamuju", city: "Mamuju", kind: "PASAR_INDUK", is_market: true, lat: -2.68, lon: 118.89 },
  { id: 40, code: "MKW", name: "Pasar Wosi", city: "Manokwari", kind: "PASAR_INDUK", is_market: true, lat: -0.87, lon: 134.06 },
  { id: 41, code: "TIM", name: "Pasar Sentral Timika", city: "Timika", kind: "PASAR_INDUK", is_market: true, lat: -4.55, lon: 136.89 },
  { id: 42, code: "WMX", name: "Pasar Jibama", city: "Wamena", kind: "PASAR_INDUK", is_market: true, lat: -4.09, lon: 138.95 },
];

/** Mirrors `backend/seeds/commodities.json` when backend DB is unreachable. */
export const SEEDED_COMMODITIES: Commodity[] = [
  { id: 1, name: "Cabai rawit merah", class: "HORTIKULTURA", requires_cold_chain: false, target_temp_c: "10", shelf_life_ref_h: "72", shrink_rate_per_h: "0.002", reference_price_per_kg: "60000", handling_per_kg: "300" },
  { id: 2, name: "Bawang merah", class: "HORTIKULTURA", requires_cold_chain: false, target_temp_c: "10", shelf_life_ref_h: "168", shrink_rate_per_h: "0.001", reference_price_per_kg: "32000", handling_per_kg: "200" },
  { id: 3, name: "Sayur dataran tinggi", class: "HORTIKULTURA", requires_cold_chain: true, target_temp_c: "4", shelf_life_ref_h: "96", shrink_rate_per_h: "0.004", reference_price_per_kg: "12000", handling_per_kg: "250" },
  { id: 4, name: "Ikan cakalang", class: "PERIKANAN", requires_cold_chain: true, target_temp_c: "-18", shelf_life_ref_h: "240", shrink_rate_per_h: "0.002", reference_price_per_kg: "28000", handling_per_kg: "400" },
  { id: 5, name: "Tuna segar", class: "PERIKANAN", requires_cold_chain: true, target_temp_c: "0", shelf_life_ref_h: "120", shrink_rate_per_h: "0.0015", reference_price_per_kg: "85000", handling_per_kg: "500" },
  { id: 6, name: "Udang vaname", class: "PERIKANAN", requires_cold_chain: true, target_temp_c: "-18", shelf_life_ref_h: "300", shrink_rate_per_h: "0.0012", reference_price_per_kg: "95000", handling_per_kg: "450" },
  { id: 7, name: "Daging sapi segar", class: "DAGING", requires_cold_chain: true, target_temp_c: "2", shelf_life_ref_h: "168", shrink_rate_per_h: "0.0015", reference_price_per_kg: "130000", handling_per_kg: "600" },
  { id: 8, name: "Susu segar", class: "SUSU", requires_cold_chain: true, target_temp_c: "4", shelf_life_ref_h: "48", shrink_rate_per_h: "0.001", reference_price_per_kg: "18000", handling_per_kg: "350" },
  { id: 9, name: "Ikan kembung", class: "PERIKANAN", requires_cold_chain: true, target_temp_c: "0", shelf_life_ref_h: "120", shrink_rate_per_h: "0.002", reference_price_per_kg: "38000", handling_per_kg: "350" },
  { id: 10, name: "Ikan tongkol", class: "PERIKANAN", requires_cold_chain: true, target_temp_c: "0", shelf_life_ref_h: "144", shrink_rate_per_h: "0.0018", reference_price_per_kg: "34000", handling_per_kg: "350" },
  { id: 11, name: "Ikan bandeng", class: "PERIKANAN", requires_cold_chain: true, target_temp_c: "0", shelf_life_ref_h: "144", shrink_rate_per_h: "0.0018", reference_price_per_kg: "36000", handling_per_kg: "350" },
  { id: 12, name: "Bawang putih bonggol", class: "HORTIKULTURA", requires_cold_chain: false, target_temp_c: "15", shelf_life_ref_h: "360", shrink_rate_per_h: "0.0006", reference_price_per_kg: "40000", handling_per_kg: "200" },
  { id: 13, name: "Cabai merah keriting", class: "HORTIKULTURA", requires_cold_chain: false, target_temp_c: "10", shelf_life_ref_h: "84", shrink_rate_per_h: "0.002", reference_price_per_kg: "48000", handling_per_kg: "280" },
  { id: 14, name: "Cabai merah besar", class: "HORTIKULTURA", requires_cold_chain: false, target_temp_c: "10", shelf_life_ref_h: "96", shrink_rate_per_h: "0.0018", reference_price_per_kg: "46000", handling_per_kg: "280" },
  { id: 15, name: "Daging ayam ras", class: "DAGING", requires_cold_chain: true, target_temp_c: "0", shelf_life_ref_h: "120", shrink_rate_per_h: "0.0018", reference_price_per_kg: "38000", handling_per_kg: "400" },
  { id: 16, name: "Telur ayam ras", class: "TELUR", requires_cold_chain: false, target_temp_c: "15", shelf_life_ref_h: "336", shrink_rate_per_h: "0.0008", reference_price_per_kg: "29000", handling_per_kg: "300" },
  { id: 17, name: "Daging kerbau segar", class: "DAGING", requires_cold_chain: true, target_temp_c: "2", shelf_life_ref_h: "168", shrink_rate_per_h: "0.0015", reference_price_per_kg: "120000", handling_per_kg: "550" },
  { id: 18, name: "Daging kerbau beku", class: "DAGING", requires_cold_chain: true, target_temp_c: "-18", shelf_life_ref_h: "720", shrink_rate_per_h: "0.0004", reference_price_per_kg: "98000", handling_per_kg: "500" },
  { id: 19, name: "Beras premium", class: "PANGAN_POKOK", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "15500", handling_per_kg: "150" },
  { id: 20, name: "Beras medium", class: "PANGAN_POKOK", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "13500", handling_per_kg: "150" },
  { id: 21, name: "Beras SPHP", class: "PANGAN_POKOK", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "12500", handling_per_kg: "120" },
  { id: 22, name: "Beras medium non SPHP", class: "PANGAN_POKOK", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "13800", handling_per_kg: "140" },
  { id: 23, name: "Beras khusus lokal", class: "PANGAN_POKOK", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "17500", handling_per_kg: "160" },
  { id: 24, name: "Jagung pakan peternak", class: "PANGAN_POKOK", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "1440", shrink_rate_per_h: "0.0002", reference_price_per_kg: "6200", handling_per_kg: "120" },
  { id: 25, name: "Kedelai biji kering", class: "PANGAN_POKOK", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "10800", handling_per_kg: "140" },
  { id: 26, name: "Gula konsumsi", class: "SEMBAKO", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "18000", handling_per_kg: "150" },
  { id: 27, name: "Minyak goreng kemasan", class: "SEMBAKO", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "19500", handling_per_kg: "180" },
  { id: 28, name: "Minyak goreng curah", class: "SEMBAKO", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "1440", shrink_rate_per_h: "0.0002", reference_price_per_kg: "16500", handling_per_kg: "180" },
  { id: 29, name: "Minyakita", class: "SEMBAKO", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "16800", handling_per_kg: "160" },
  { id: 30, name: "Tepung terigu curah", class: "SEMBAKO", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "1440", shrink_rate_per_h: "0.0002", reference_price_per_kg: "10500", handling_per_kg: "140" },
  { id: 31, name: "Tepung terigu kemasan", class: "SEMBAKO", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2160", shrink_rate_per_h: "0.0001", reference_price_per_kg: "13200", handling_per_kg: "150" },
  { id: 32, name: "Garam konsumsi", class: "SEMBAKO", requires_cold_chain: false, target_temp_c: "25", shelf_life_ref_h: "2880", shrink_rate_per_h: "0.0001", reference_price_per_kg: "11500", handling_per_kg: "130" },
  { id: 33, name: "Cabai rawit hijau", class: "HORTIKULTURA", requires_cold_chain: false, target_temp_c: "10", shelf_life_ref_h: "84", shrink_rate_per_h: "0.002", reference_price_per_kg: "48000", handling_per_kg: "280" },
];

export function useBackendHealth() {
  return useQuery({
    queryKey: ["healthz"],
    queryFn: () => getJson<{ status: string }>("/healthz"),
    refetchInterval: 30_000,
    retry: false,
  });
}

export function useTenantInfo(enabled = true) {
  return useQuery({
    queryKey: ["tenant-info"],
    enabled,
    queryFn: (): Promise<TenantInfo> => tenantInfoRequest(),
    staleTime: 60_000,
    retry: false,
  });
}

export async function refreshMarketPrices() {
  return postJson<{ status: string; rows: number; hubs: number }>("/api/prices/refresh");
}

export function usePriceSnapshot() {
  return useQuery({
    queryKey: ["price-snapshot"],
    queryFn: (): Promise<PriceSnapshot | null> => loadSnapshot(),
    staleTime: 5 * 60_000,
  });
}

export function useHubs() {
  return useQuery({
    queryKey: ["hubs"],
    queryFn: async (): Promise<Hub[]> => {
      try {
        const list = await getJson<Hub[]>("/api/hubs");
        if (Array.isArray(list) && list.length > 0) return list;
      } catch {
        /* fallback to seeded backend hubs */
      }
      return SEEDED_HUBS;
    },
  });
}

export function useCommodities() {
  return useQuery({
    queryKey: ["commodities"],
    queryFn: async (): Promise<Commodity[]> => {
      try {
        const api = await getJson<Commodity[]>("/api/commodities");
        if (Array.isArray(api) && api.length > 0) return api;
      } catch {
        /* fallback to seeded backend commodities */
      }
      return [...SEEDED_COMMODITIES];
    },
  });
}

async function resolveCommodityPrices(
  commodity: Commodity,
  snap: PriceSnapshot | null
): Promise<PricesResponse> {
  try {
    const api = await getJson<PricesResponse>(`/api/prices?commodity_id=${commodity.id}`);
    if (api.prices?.length) return { ...api, origin: "api" };
  } catch {
    /* backend offline; use crawled Bapanas/PIHPS snapshot */
  }

  const entry = snap?.commodities?.[String(commodity.id)];
  if (snap && entry && Object.keys(entry.prices ?? {}).length > 0) {
    const ageSeconds = Math.max(0, Math.round((Date.now() - Date.parse(snap.generated_at)) / 1000));
    const prices: PriceRow[] = SEEDED_HUBS.filter((h) => h.is_market).map((hub) => {
      const cell = entry.prices[hub.code];
      if (cell) {
        return {
          hub_code: hub.code,
          hub_city: hub.city,
          price_per_kg: cell.price_per_kg,
          price_date: snap.period_date,
          source: "SNAPSHOT",
          age_seconds: ageSeconds,
          provider: cell.provider,
          provider_commodity: cell.provider_commodity,
          proxy: cell.proxy,
        };
      }
      return {
        hub_code: hub.code,
        hub_city: hub.city,
        price_per_kg: commodity.reference_price_per_kg,
        price_date: snap.period_date,
        source: "SYNTHETIC_REF",
        age_seconds: ageSeconds,
        provider: "ACUAN",
      };
    });
    return {
      commodity_id: commodity.id,
      date: snap.period_date,
      prices,
      snapshot: true,
      origin: "snapshot",
      provider: snap.provider,
      generated_at: snap.generated_at,
      coverage: entry.coverage,
    };
  }

  const today = snap?.period_date ?? new Date().toISOString().slice(0, 10);
  const prices: PriceRow[] = SEEDED_HUBS.filter((h) => h.is_market).map((hub) => ({
    hub_code: hub.code,
    hub_city: hub.city,
    price_per_kg: commodity.reference_price_per_kg,
    price_date: today,
    source: "SYNTHETIC_REF",
    age_seconds: 0,
    provider: "ACUAN",
  }));

  return {
    commodity_id: commodity.id,
    date: today,
    prices,
    origin: "api",
    provider: "ACUAN",
    coverage: 0,
  };
}

export function useAllCommodityPrices(commodities: Commodity[]) {
  const ids = commodities.map((c) => c.id).join(",");
  return useQuery({
    queryKey: ["all-commodity-prices", ids],
    enabled: commodities.length > 0,
    queryFn: async (): Promise<Record<number, PricesResponse>> => {
      const snap = await loadSnapshot();
      const entries = await Promise.all(
        commodities.map(async (c) => [c.id, await resolveCommodityPrices(c, snap)] as const)
      );
      return Object.fromEntries(entries);
    },
  });
}

export function useShipments() {
  return useQuery({
    queryKey: ["shipments"],
    queryFn: async (): Promise<FleetShipment[]> => {
      try {
        const res = await getJson<{ shipments: FleetShipment[] }>("/api/shipments");
        return res.shipments ?? [];
      } catch {
        return [];
      }
    },
    refetchInterval: 15_000,
    retry: false,
  });
}

export function useShipmentDetail(id: string | null) {
  return useQuery({
    queryKey: ["shipment", id],
    enabled: Boolean(id),
    queryFn: () => getJson<ShipmentDetail>(`/api/shipments/${id}`),
    refetchInterval: 15_000,
    retry: false,
  });
}

export function usePayments() {
  return useQuery({
    queryKey: ["payments"],
    queryFn: async (): Promise<PaymentRecord[]> => {
      try {
        const res = await getJson<{ payments: PaymentRecord[] }>("/api/payments");
        return res.payments ?? [];
      } catch {
        return [];
      }
    },
    refetchInterval: 15_000,
    retry: false,
  });
}

export function useBmkgForecast(hubCode: string | null) {
  return useQuery({
    queryKey: ["bmkg-forecast", hubCode],
    enabled: Boolean(hubCode),
    queryFn: async (): Promise<BmkgForecast | null> => {
      try {
        const res = await getJson<{ data: BmkgForecast }>(
          `/api/bmkg/forecast?hub=${encodeURIComponent(hubCode ?? "SUB")}`
        );
        return res.data ?? null;
      } catch {
        return null;
      }
    },
    staleTime: 5 * 60_000,
    retry: false,
  });
}

export function useBmkgWaveWarnings() {
  return useQuery({
    queryKey: ["bmkg-waves"],
    queryFn: async (): Promise<BmkgWaveRegion[]> => {
      try {
        const res = await getJson<{ data: { regions: BmkgWaveRegion[] } }>(
          "/api/bmkg/wave-warnings"
        );
        return res.data?.regions ?? [];
      } catch {
        return [];
      }
    },
    staleTime: 10 * 60_000,
    retry: false,
  });
}

export interface BmkgQuakeReport {
  source: string;
  gempa: BmkgQuake;
  shakemap_url?: string | null;
}

export function useBmkgQuake() {
  return useQuery({
    queryKey: ["bmkg-quake"],
    queryFn: async (): Promise<BmkgQuakeReport | null> => {
      try {
        const res = await getJson<{
          data: {
            source: string;
            shakemap_url?: string | null;
            gempa: Record<string, string | undefined>;
          };
        }>("/api/bmkg/quake");
        const raw = res.data?.gempa;
        if (!raw) return null;
        return {
          source: res.data.source ?? "BMKG",
          shakemap_url: res.data.shakemap_url ?? null,
          gempa: {
            tanggal: raw.tanggal ?? raw.Tanggal ?? "",
            jam: raw.jam ?? raw.Jam ?? "",
            magnitude: raw.magnitude ?? raw.Magnitude ?? "",
            kedalaman: raw.kedalaman ?? raw.Kedalaman ?? "",
            wilayah: raw.wilayah ?? raw.Wilayah ?? "",
            potensi: raw.potensi ?? raw.Potensi ?? "",
            dirasakan: raw.dirasakan ?? raw.Dirasakan ?? "",
            coordinates: raw.coordinates ?? raw.Coordinates ?? "",
          },
        };
      } catch {
        return null;
      }
    },
    staleTime: 60_000,
    refetchInterval: 120_000,
    retry: false,
  });
}
