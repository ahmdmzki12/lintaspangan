-- 0007_multi_commodity_shipments.sql
-- Support multi-commodity manifest and explicit transport vehicle on shipments.

ALTER TABLE shipments
  ADD COLUMN IF NOT EXISTS vehicle_kind TEXT NOT NULL DEFAULT 'reefer_ship',
  ADD COLUMN IF NOT EXISTS manifest JSONB NOT NULL DEFAULT '[]'::jsonb;
