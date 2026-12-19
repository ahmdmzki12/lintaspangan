-- 0002_w3.sql — HITL execution, watchdog, weather audit, demo injectors
CREATE TABLE IF NOT EXISTS outbox (
  id           BIGSERIAL PRIMARY KEY,
  topic        TEXT NOT NULL,
  payload      JSONB NOT NULL,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  processed_at TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS idx_outbox_pending ON outbox(id) WHERE processed_at IS NULL;

CREATE TABLE IF NOT EXISTS weather_snapshots (
  id          BIGSERIAL PRIMARY KEY,
  shipment_id UUID REFERENCES shipments(id) ON DELETE CASCADE,
  lat         DOUBLE PRECISION NOT NULL,
  lon         DOUBLE PRECISION NOT NULL,
  wave_m      NUMERIC(6,2) NOT NULL DEFAULT 0,
  wind_kmh    NUMERIC(6,2) NOT NULL DEFAULT 0,
  risk_score  NUMERIC(5,2) NOT NULL DEFAULT 0,
  source      TEXT NOT NULL,
  is_simulated BOOLEAN NOT NULL DEFAULT TRUE,
  payload     JSONB,
  captured_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_weather_shipment ON weather_snapshots(shipment_id, captured_at DESC);

CREATE TABLE IF NOT EXISTS demo_injections (
  id          BIGSERIAL PRIMARY KEY,
  kind        TEXT NOT NULL,
  target      TEXT,
  magnitude   NUMERIC(8,3),
  payload     JSONB NOT NULL DEFAULT '{}'::jsonb,
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS used_tokens (
  jti         TEXT PRIMARY KEY,
  approval_id UUID NOT NULL,
  channel     TEXT NOT NULL,
  used_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE shipments ADD COLUMN IF NOT EXISTS weather_risk NUMERIC(5,2) NOT NULL DEFAULT 0;
ALTER TABLE shipments ADD COLUMN IF NOT EXISTS current_route_id TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS uq_contract_shipment_version
  ON contracts(shipment_id, version) WHERE shipment_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_shipments_scan ON shipments(next_scan_at)
  WHERE status IN ('PLANNED','IN_TRANSIT','AT_RISK','DIVERTED');
