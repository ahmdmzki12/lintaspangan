export interface CandidateMargin {
  server_candidate_id?: string;
  hub_code: string;
  city: string;
  leg_kind?: string;
  rank: number;
  price_per_kg: number;
  qty_arrive_kg: number;
  shrink_kg: number;
  sellable_kg: number;
  arrival_shelf_h: number;
  quality_factor: number;
  duration_h: number;
  distance_km: number;
  net_margin_idr: number;
  margin_pct: number;
  feasible: boolean;
  reason: string | null;
}

/** Wire shapes for `GET /api/allocations/{id}`. Money and mass arrive as
 * decimal strings; the UI only converts at the rendering boundary. */
export interface ServerCandidate {
  id: string;
  hub_code: string;
  city: string;
  leg_kind?: string;
  price_per_kg: string;
  source: string;
  age_seconds: number;
  distance_km: string;
  duration_h: string;
  qty_arrive_kg: string;
  shrinkage_kg: string;
  remaining_hours_on_arrival: string;
  unsold_kg: string;
  quality_factor: string;
  revenue_idr: string;
  transport_cost_idr: string;
  handling_cost_idr: string;
  escrow_fee_idr: string;
  net_margin_idr: string;
  margin_pct: string;
  rank: number;
  policy_passed: boolean;
  policy_notes: unknown;
}

export interface ServerAllocation {
  id: string;
  ref_code: string;
  commodity_id: number;
  commodity: string;
  origin_hub_code: string;
  qty_kg: string;
  cost_per_kg: string;
  vehicle: string;
  status: string;
  shipment_id?: string | null;
  approval_id: string | null;
  run: { id: string; state: string; rationale?: string | null } | null;
  baseline: {
    label: string;
    hub_code: string;
    city: string;
    price_per_kg: string;
    net_margin_idr: string;
  } | null;
  candidates: ServerCandidate[];
}

/** Convert the authoritative Rust rows into the view model used by the
 * candidate list. Only ranked rows (top-3) are shown. */
export function candidatesFromServer(allocation: ServerAllocation): CandidateMargin[] {
  return allocation.candidates
    .filter((c) => c.rank >= 1)
    .sort((a, b) => a.rank - b.rank)
    .slice(0, 3)
    .map((c) => ({
      server_candidate_id: c.id,
      hub_code: c.hub_code,
      city: c.city,
      leg_kind: c.leg_kind,
      rank: c.rank,
      price_per_kg: Number(c.price_per_kg),
      qty_arrive_kg: Number(c.qty_arrive_kg),
      shrink_kg: Number(c.shrinkage_kg),
      sellable_kg: Number(c.qty_arrive_kg),
      arrival_shelf_h: Number(c.remaining_hours_on_arrival),
      quality_factor: Number(c.quality_factor),
      duration_h: Number(c.duration_h),
      distance_km: Number(c.distance_km),
      net_margin_idr: Number(c.net_margin_idr),
      margin_pct: Number(c.margin_pct),
      feasible: true,
      reason: c.policy_passed ? null : "Sebagian guardrail policy belum lolos.",
    }));
}
