-- no-transaction
-- Expand commodity_class enum to cover full Bapanas food commodity categories.
ALTER TYPE commodity_class ADD VALUE IF NOT EXISTS 'TELUR';
ALTER TYPE commodity_class ADD VALUE IF NOT EXISTS 'PANGAN_POKOK';
ALTER TYPE commodity_class ADD VALUE IF NOT EXISTS 'SEMBAKO';
