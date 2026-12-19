-- 0009_invoice_settlement.sql
-- Link Midtrans invoices directly to shipments (for arrival & direct shipments),
-- allow final settlement invoices ('FINAL'), and allow invoices without an approval row.

ALTER TABLE transactions
  ADD COLUMN IF NOT EXISTS shipment_id UUID REFERENCES shipments(id) ON DELETE CASCADE,
  ALTER COLUMN approval_id DROP NOT NULL;

ALTER TABLE transactions DROP CONSTRAINT IF EXISTS transactions_kind_check;
ALTER TABLE transactions
  ADD CONSTRAINT transactions_kind_check CHECK (kind IN ('DP','ADJUSTMENT','FINAL','REFUND'));

CREATE INDEX IF NOT EXISTS idx_transactions_shipment ON transactions(shipment_id);
