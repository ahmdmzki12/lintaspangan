export type PriceSource =
  | "LIVE"
  | "CACHE"
  | "SNAPSHOT"
  | "SYNTHETIC_REF"
  | "OVERRIDE"
  | "SIMULASI";

export interface Hub {
  id: number;
  code: string;
  name: string;
  city: string;
  kind: string;
  is_market: boolean;
  lat: number;
  lon: number;
}

export interface Commodity {
  id: number;
  name: string;
  class: string;
  requires_cold_chain: boolean;
  target_temp_c: string;
  shelf_life_ref_h: string;
  shrink_rate_per_h: string;
  reference_price_per_kg: string;
  handling_per_kg: string;
}

export interface PriceRow {
  hub_code: string;
  hub_city: string;
  price_per_kg: string;
  price_date: string;
  source: PriceSource;
  age_seconds: number;
  /** Public source behind a SNAPSHOT row, e.g. BAPANAS or PIHPS. */
  provider?: string;
  /** Commodity name at the source (may be a proxy, e.g. Ikan Tongkol). */
  provider_commodity?: string;
  proxy?: boolean;
}

export interface PricesResponse {
  commodity_id: number;
  date: string;
  prices: PriceRow[];
  /** Set by the offline demo fallback only; the API never sets it. */
  demo?: boolean;
  /** True when the browser is reading /data/harga-live.json instead of the DB. */
  snapshot?: boolean;
  /** Which branch of the fallback chain produced this payload. */
  origin?: "api" | "snapshot" | "demo";
  provider?: string;
  generated_at?: string;
  coverage?: number;
}
