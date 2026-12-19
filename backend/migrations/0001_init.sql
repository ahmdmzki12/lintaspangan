-- 0001_init.sql — PRD §6.1
CREATE EXTENSION IF NOT EXISTS "pgcrypto";
CREATE EXTENSION IF NOT EXISTS "cube";
CREATE EXTENSION IF NOT EXISTS "earthdistance";

CREATE TYPE commodity_class  AS ENUM ('PERIKANAN','HORTIKULTURA','DAGING','SUSU');
CREATE TYPE arbitrage_mode   AS ENUM ('PRE_DISPATCH','IN_TRANSIT_RESCUE');
CREATE TYPE agent_state      AS ENUM ('IDLE','MONITORING','DECOMPOSING','TOOL_CALLING','POLICY_CHECK',
  'AWAITING_HUMAN_APPROVAL','EXECUTING_ACTION','SETTLED','REJECTED','EXPIRED','FAILED');
CREATE TYPE allocation_status AS ENUM ('DRAFT','ANALYZING','AWAITING_APPROVAL','LOCKED','REJECTED','EXPIRED');
CREATE TYPE shipment_status  AS ENUM ('PLANNED','IN_TRANSIT','AT_RISK','DIVERTED','DELIVERED','SALVAGED','LOST');
CREATE TYPE option_kind      AS ENUM ('KEEP_COURSE','REROUTE_PORT','REROAD_LAND','SPOT_SALE');
CREATE TYPE approval_kind    AS ENUM ('ALLOCATION','RESCUE');
CREATE TYPE approval_status  AS ENUM ('PENDING','APPROVED','ADJUSTED','REJECTED','EXPIRED');
CREATE TYPE payment_status   AS ENUM ('CREATED','PENDING','SETTLEMENT','EXPIRE','CANCEL','DENY');
CREATE TYPE price_source     AS ENUM ('LIVE','CACHE','SNAPSHOT','SYNTHETIC_REF','OVERRIDE');

CREATE TABLE hubs (
  id        SMALLSERIAL PRIMARY KEY,
  code      VARCHAR(8) NOT NULL UNIQUE,
  name      TEXT NOT NULL,
  city      TEXT NOT NULL,
  kind      TEXT NOT NULL CHECK (kind IN ('PELABUHAN','PASAR_INDUK','BANDARA_KARGO','SENTRA_PRODUKSI')),
  is_market BOOLEAN NOT NULL DEFAULT TRUE,
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
  lat DOUBLE PRECISION NOT NULL CHECK (lat BETWEEN -11.5 AND 6.5),
  lon DOUBLE PRECISION NOT NULL CHECK (lon BETWEEN 94.5 AND 141.5),
  osm_ref   TEXT
);

CREATE TABLE commodities (
  id                    SMALLSERIAL PRIMARY KEY,
  name                  TEXT NOT NULL UNIQUE,
  class                 commodity_class NOT NULL,
  requires_cold_chain   BOOLEAN NOT NULL,
  target_temp_c         NUMERIC(4,1) NOT NULL,
  ref_temp_c            NUMERIC(4,1) NOT NULL,
  shelf_life_ref_h      NUMERIC(7,2) NOT NULL,
  q10                   NUMERIC(4,2) NOT NULL,
  q_full_h              NUMERIC(7,2) NOT NULL,
  critical_threshold_h  NUMERIC(6,2) NOT NULL,
  min_arrival_shelf_h   NUMERIC(6,2) NOT NULL,
  max_transit_h         NUMERIC(6,2) NOT NULL,
  shrink_rate_per_h     NUMERIC(8,6) NOT NULL CHECK (shrink_rate_per_h >= 0),
  reference_price_per_kg NUMERIC(15,2) NOT NULL,
  handling_per_kg       NUMERIC(15,2) NOT NULL DEFAULT 0
);

CREATE TABLE commodity_price_mapping (
  commodity_id SMALLINT NOT NULL REFERENCES commodities(id),
  provider     TEXT NOT NULL,
  provider_commodity_code TEXT NOT NULL,
  PRIMARY KEY (commodity_id, provider)
);
CREATE TABLE hub_price_mapping (
  hub_id SMALLINT NOT NULL REFERENCES hubs(id),
  provider TEXT NOT NULL,
  provider_region_code TEXT NOT NULL,
  PRIMARY KEY (hub_id, provider)
);

CREATE TABLE regional_market_prices (
  id           BIGSERIAL PRIMARY KEY,
  commodity_id SMALLINT NOT NULL REFERENCES commodities(id),
  hub_id       SMALLINT NOT NULL REFERENCES hubs(id),
  price_date   DATE NOT NULL,
  price_per_kg NUMERIC(15,2) NOT NULL CHECK (price_per_kg > 0),
  source       price_source NOT NULL,
  fetched_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  raw          JSONB,
  UNIQUE (commodity_id, hub_id, price_date, source)
);
CREATE INDEX idx_rmp_lookup ON regional_market_prices(commodity_id, price_date DESC, hub_id);

CREATE TABLE sea_lanes (
  from_hub_id SMALLINT NOT NULL REFERENCES hubs(id),
  to_hub_id   SMALLINT NOT NULL REFERENCES hubs(id),
  distance_nm NUMERIC(8,1) NOT NULL,
  duration_h  NUMERIC(6,1) NOT NULL,
  rate_per_kg_nm NUMERIC(10,4) NOT NULL,
  port_fee_idr NUMERIC(15,2) NOT NULL DEFAULT 0,
  PRIMARY KEY (from_hub_id, to_hub_id)
);

CREATE TABLE vehicles (
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  plate_or_name TEXT NOT NULL UNIQUE,
  kind          TEXT NOT NULL CHECK (kind IN ('KAPAL_REEFER','TRUK_REEFER','PICKUP_BOX')),
  capacity_kg   NUMERIC(12,2) NOT NULL,
  cost_per_km   NUMERIC(15,2) NOT NULL
);

CREATE TABLE buyers (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  name              TEXT NOT NULL,
  type              TEXT NOT NULL CHECK (type IN ('RESTORAN','HOTEL','PASAR_INDUK','PENGOLAH','RETAIL','KOPERASI','GROSIR')),
  hub_id            SMALLINT NOT NULL REFERENCES hubs(id),
  lat DOUBLE PRECISION NOT NULL, lon DOUBLE PRECISION NOT NULL,
  has_cold_storage  BOOLEAN NOT NULL,
  reliability_score NUMERIC(3,2) NOT NULL CHECK (reliability_score BETWEEN 0 AND 1),
  is_wholesale      BOOLEAN NOT NULL DEFAULT FALSE,
  is_spot_buyer     BOOLEAN NOT NULL DEFAULT FALSE,
  is_active         BOOLEAN NOT NULL DEFAULT TRUE,
  wa_msisdn         TEXT,
  is_synthetic      BOOLEAN NOT NULL DEFAULT TRUE
);
CREATE INDEX idx_buyers_hub ON buyers(hub_id);
CREATE INDEX idx_buyers_geo ON buyers USING gist (ll_to_earth(lat, lon));

CREATE TABLE buyer_commodity_profiles (
  buyer_id     UUID NOT NULL REFERENCES buyers(id) ON DELETE CASCADE,
  commodity_id SMALLINT NOT NULL REFERENCES commodities(id),
  min_qty_kg   NUMERIC(12,2) NOT NULL DEFAULT 0,
  max_qty_kg   NUMERIC(12,2) NOT NULL,
  price_factor NUMERIC(4,3) NOT NULL CHECK (price_factor BETWEEN 0.300 AND 1.500),
  payment_terms_days SMALLINT NOT NULL DEFAULT 0,
  PRIMARY KEY (buyer_id, commodity_id)
);

CREATE TABLE allocations (
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  ref_code       TEXT NOT NULL UNIQUE,
  commodity_id   SMALLINT NOT NULL REFERENCES commodities(id),
  origin_hub_id  SMALLINT NOT NULL REFERENCES hubs(id),
  qty_kg         NUMERIC(12,2) NOT NULL CHECK (qty_kg > 0),
  cost_per_kg    NUMERIC(15,2) NOT NULL CHECK (cost_per_kg >= 0),
  vehicle_kind   TEXT NOT NULL,
  ready_at       TIMESTAMPTZ NOT NULL,
  status         allocation_status NOT NULL DEFAULT 'DRAFT',
  price_snapshot_at TIMESTAMPTZ,
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE allocation_candidates (
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  allocation_id UUID NOT NULL REFERENCES allocations(id) ON DELETE CASCADE,
  run_id        UUID NOT NULL,
  dest_hub_id   SMALLINT NOT NULL REFERENCES hubs(id),
  leg_kind      TEXT NOT NULL,
  price_per_kg  NUMERIC(15,2) NOT NULL,
  price_source  price_source NOT NULL,
  price_age_s   INT NOT NULL,
  distance_km   NUMERIC(9,2) NOT NULL,
  duration_h    NUMERIC(7,2) NOT NULL,
  qty_arrive_kg NUMERIC(12,2) NOT NULL,
  shrinkage_kg  NUMERIC(12,2) NOT NULL,
  shrinkage_cost_idr NUMERIC(15,2) NOT NULL,
  remaining_hours_on_arrival NUMERIC(7,2) NOT NULL,
  quality_factor NUMERIC(4,3) NOT NULL,
  revenue_idr   NUMERIC(15,2) NOT NULL,
  cogs_idr      NUMERIC(15,2) NOT NULL,
  transport_cost_idr NUMERIC(15,2) NOT NULL,
  handling_cost_idr  NUMERIC(15,2) NOT NULL,
  escrow_fee_idr     NUMERIC(15,2) NOT NULL,
  net_margin_idr     NUMERIC(15,2) NOT NULL,
  margin_pct    NUMERIC(8,4) NOT NULL,
  unsold_kg     NUMERIC(12,2) NOT NULL DEFAULT 0,
  dp_amount     NUMERIC(15,2) NOT NULL DEFAULT 0,
  rank          SMALLINT,
  policy_passed BOOLEAN NOT NULL,
  policy_notes  JSONB,
  route_geojson JSONB,
  UNIQUE (allocation_id, run_id, dest_hub_id)
);
CREATE INDEX idx_ac_alloc_rank ON allocation_candidates(allocation_id, rank);

CREATE TABLE candidate_buyer_allocations (
  candidate_id UUID NOT NULL REFERENCES allocation_candidates(id) ON DELETE CASCADE,
  buyer_id     UUID NOT NULL REFERENCES buyers(id),
  alloc_kg     NUMERIC(12,2) NOT NULL,
  unit_price   NUMERIC(15,2) NOT NULL,
  match_score  NUMERIC(4,3) NOT NULL,
  PRIMARY KEY (candidate_id, buyer_id)
);

CREATE TABLE shipments (
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  ref_code        TEXT NOT NULL UNIQUE,
  allocation_id   UUID REFERENCES allocations(id),
  candidate_id    UUID REFERENCES allocation_candidates(id),
  commodity_id    SMALLINT NOT NULL REFERENCES commodities(id),
  vehicle_id      UUID REFERENCES vehicles(id),
  origin_hub_id   SMALLINT NOT NULL REFERENCES hubs(id),
  dest_hub_id     SMALLINT NOT NULL REFERENCES hubs(id),
  qty_kg          NUMERIC(12,2) NOT NULL CHECK (qty_kg > 0),
  cargo_value     NUMERIC(15,2) NOT NULL CHECK (cargo_value >= 0),
  expected_revenue_idr NUMERIC(15,2) NOT NULL,
  departed_at     TIMESTAMPTZ NOT NULL,
  eta             TIMESTAMPTZ NOT NULL,
  cur_lat DOUBLE PRECISION, cur_lon DOUBLE PRECISION,
  route_geojson   JSONB NOT NULL,
  status          shipment_status NOT NULL DEFAULT 'IN_TRANSIT',
  risk_score      NUMERIC(5,2) NOT NULL DEFAULT 0,
  remaining_shelf_h NUMERIC(7,2),
  next_scan_at    TIMESTAMPTZ,
  version         INT NOT NULL DEFAULT 0,
  updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_shipments_status ON shipments(status);
CREATE INDEX idx_shipments_eta ON shipments(eta);
CREATE INDEX idx_shipments_alloc ON shipments(allocation_id);

CREATE TABLE agent_runs (
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  arbitrage_mode  arbitrage_mode NOT NULL,
  allocation_id   UUID REFERENCES allocations(id),
  shipment_id     UUID REFERENCES shipments(id),
  trigger         TEXT NOT NULL CHECK (trigger IN ('SCHEDULED','MANUAL','INJECTOR','USER_INPUT')),
  state           agent_state NOT NULL DEFAULT 'IDLE',
  plan            JSONB,
  summary         TEXT,
  started_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
  finished_at     TIMESTAMPTZ,
  CHECK ( (arbitrage_mode='PRE_DISPATCH' AND allocation_id IS NOT NULL)
       OR (arbitrage_mode='IN_TRANSIT_RESCUE' AND shipment_id IS NOT NULL) )
);
CREATE UNIQUE INDEX uq_active_run_shipment ON agent_runs(shipment_id)
  WHERE arbitrage_mode='IN_TRANSIT_RESCUE'
    AND state NOT IN ('SETTLED','REJECTED','EXPIRED','FAILED','IDLE');
CREATE UNIQUE INDEX uq_active_run_allocation ON agent_runs(allocation_id)
  WHERE arbitrage_mode='PRE_DISPATCH'
    AND state NOT IN ('SETTLED','REJECTED','EXPIRED','FAILED','IDLE');

CREATE TABLE agent_events (
  id BIGSERIAL PRIMARY KEY,
  run_id UUID NOT NULL REFERENCES agent_runs(id) ON DELETE CASCADE,
  correlation_id UUID,
  seq INT NOT NULL, type TEXT NOT NULL, payload JSONB NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (run_id, seq)
);

CREATE TABLE tool_calls (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  run_id UUID NOT NULL REFERENCES agent_runs(id) ON DELETE CASCADE,
  tool_name TEXT NOT NULL, args JSONB NOT NULL, result JSONB,
  status TEXT NOT NULL CHECK (status IN ('OK','ERROR','CACHE_HIT','OVERRIDE','SNAPSHOT')),
  duration_ms INT, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_tool_calls_run ON tool_calls(run_id);

CREATE TABLE options (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  run_id UUID NOT NULL REFERENCES agent_runs(id) ON DELETE CASCADE,
  kind option_kind NOT NULL,
  buyer_id UUID REFERENCES buyers(id),
  qty_kg NUMERIC(12,2) NOT NULL,
  revenue_idr NUMERIC(15,2) NOT NULL,
  transport_cost_idr NUMERIC(15,2) NOT NULL,
  handling_cost_idr  NUMERIC(15,2) NOT NULL,
  escrow_fee_idr     NUMERIC(15,2) NOT NULL,
  salvage_value_idr  NUMERIC(15,2) NOT NULL,
  value_if_idle_idr  NUMERIC(15,2) NOT NULL,
  loss_if_idle_idr   NUMERIC(15,2) NOT NULL,
  salvage_gain_idr   NUMERIC(15,2) NOT NULL,
  dp_amount NUMERIC(15,2) NOT NULL DEFAULT 0,
  remaining_hours_on_arrival NUMERIC(7,2) NOT NULL,
  quality_factor NUMERIC(4,3) NOT NULL,
  is_recommended BOOLEAN NOT NULL DEFAULT FALSE,
  policy_passed BOOLEAN NOT NULL, policy_notes JSONB, route_geojson JSONB
);

CREATE TABLE approvals (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  run_id UUID NOT NULL UNIQUE REFERENCES agent_runs(id) ON DELETE CASCADE,
  kind approval_kind NOT NULL,
  candidate_id UUID REFERENCES allocation_candidates(id),
  option_id    UUID REFERENCES options(id),
  status approval_status NOT NULL DEFAULT 'PENDING',
  channel TEXT CHECK (channel IN ('WEB','WHATSAPP')),
  decided_by TEXT, adjust_payload JSONB, reason TEXT,
  token_hash TEXT NOT NULL, expires_at TIMESTAMPTZ NOT NULL,
  decided_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK ((status='PENDING') = (decided_at IS NULL)),
  CHECK ( status NOT IN ('APPROVED','ADJUSTED')
          OR (kind='ALLOCATION' AND candidate_id IS NOT NULL)
          OR (kind='RESCUE'     AND option_id    IS NOT NULL) )
);

CREATE TABLE contracts (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  shipment_id UUID REFERENCES shipments(id),
  approval_id UUID NOT NULL REFERENCES approvals(id),
  version INT NOT NULL DEFAULT 1,
  supersedes_id UUID REFERENCES contracts(id),
  buyer_ids UUID[] NOT NULL,
  revenue_idr NUMERIC(15,2) NOT NULL,
  body_md TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE transactions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  approval_id UUID NOT NULL REFERENCES approvals(id),
  contract_id UUID REFERENCES contracts(id),
  kind TEXT NOT NULL DEFAULT 'DP' CHECK (kind IN ('DP','ADJUSTMENT','REFUND')),
  order_id TEXT NOT NULL UNIQUE,
  amount_idr NUMERIC(15,2) NOT NULL CHECK (amount_idr > 0),
  status payment_status NOT NULL DEFAULT 'CREATED',
  redirect_url TEXT, raw_notification JSONB, settled_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE notifications (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  approval_id UUID REFERENCES approvals(id),
  channel TEXT NOT NULL, to_addr TEXT NOT NULL, body TEXT NOT NULL, status TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
