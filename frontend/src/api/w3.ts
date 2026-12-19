export type ShipmentStatus =
  | "PLANNED"
  | "IN_TRANSIT"
  | "AT_RISK"
  | "DIVERTED"
  | "DELIVERED"
  | "SALVAGED"
  | "LOST";

export type LineString = { type: "LineString"; coordinates: [number, number][] };

export interface WeatherSnapshot {
  wave_m: string;
  wind_kmh: string;
  source: string;
  simulated: boolean;
  captured_at: string | null;
}

export interface FleetShipment {
  id: string;
  ref_code: string;
  commodity: string;
  origin_code: string;
  origin_city: string;
  dest_code: string;
  dest_city: string;
  qty_kg: string;
  cargo_value: string;
  departed_at: string;
  eta: string;
  status: ShipmentStatus;
  risk_score: string;
  remaining_shelf_h: string | null;
  route_geojson: LineString;
  position: [number, number];
  origin: [number, number];
  destination: [number, number];
  active_run_id: string | null;
  active_run_state: string | null;
  weather: WeatherSnapshot | null;
}

export interface RescueOption {
  id: string;
  kind: string;
  buyer_id: string | null;
  buyer_name: string | null;
  dest_hub_id?: number | null;
  dest_hub_code?: string | null;
  dest_city?: string | null;
  qty_kg: string;
  revenue_idr: string;
  transport_cost_idr: string;
  handling_cost_idr: string;
  escrow_fee_idr: string;
  salvage_value_idr: string;
  value_if_idle_idr: string;
  loss_if_idle_idr: string;
  salvage_gain_idr: string;
  dp_amount: string;
  remaining_hours_on_arrival: string;
  quality_factor: string;
  recommended: boolean;
  policy_passed: boolean;
  risk: string | null;
  route_geojson: LineString | null;
  approval_id: string | null;
  approval_status: string | null;
}

export interface ShipmentPayment {
  order_id: string;
  kind: string;
  status: string;
  amount_idr?: string;
  redirect_url: string | null;
  settled_at: string | null;
  created_at?: string;
  simulated?: boolean;
}

export interface PaymentRecord extends ShipmentPayment {
  shipment_id?: string | null;
  ref_code?: string | null;
  origin_city?: string | null;
  dest_city?: string | null;
  commodity?: string | null;
}

export interface ShipmentDetail extends Omit<FleetShipment, "weather" | "position" | "origin" | "destination" | "active_run_id" | "active_run_state"> {
  allocation_id: string | null;
  position?: [number, number];
  origin?: [number, number];
  destination?: [number, number];
  active_run_id?: string | null;
  active_run_state?: string | null;
  candidate_id: string | null;
  expected_revenue_idr: string;
  version: number;
  run: { id: string; state: string; finished_at: string | null; rationale: string | null } | null;
  options: RescueOption[];
  contracts: { id: string; version: number; body_md: string; created_at: string }[];
  payments: ShipmentPayment[];
  weather?: {
    wave_m: string;
    wind_kmh: string;
    risk_score: string;
    source: string;
    simulated: boolean;
    captured_at: string | null;
    payload?: unknown;
  } | null;
}

export interface ApprovalOutcome {
  approval_id: string;
  run_id: string;
  status: string;
  shipment_id: string | null;
  contract_id: string | null;
  order_id: string | null;
  redirect_url: string | null;
  simulated_payment: boolean;
  notification_id: string | null;
  dp_amount?: string;
  invoice_kind?: string;
}
