export interface SnapshotCell {
  price_per_kg: string;
  source: string;
  provider: string;
  provider_commodity: string;
  proxy: boolean;
}

export interface SnapshotCommodity {
  app_name: string;
  coverage: number;
  total_hubs: number;
  note: string | null;
  prices: Record<string, SnapshotCell>;
  alternates?: Record<string, { provider: string; price_per_kg: string }>;
}

export interface PriceSnapshot {
  schema_version: number;
  provider: string;
  generated_at: string;
  period_date: string;
  level?: string;
  hubs?: Record<string, { city: string; province: string }>;
  commodities: Record<string, SnapshotCommodity>;
}

let cached: Promise<PriceSnapshot | null> | null = null;

export function loadSnapshot(): Promise<PriceSnapshot | null> {
  if (!cached) {
    cached = fetch("/data/harga-live.json", { cache: "no-store" })
      .then(async (res) => {
        if (!res.ok) return null;
        const data = (await res.json()) as PriceSnapshot;
        return data?.schema_version === 1 && data.commodities ? data : null;
      })
      .catch(() => null);
  }
  return cached;
}
