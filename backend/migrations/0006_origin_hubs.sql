-- 0006_origin_hubs.sql — lengkapi sentra produksi yang dipakai form alokasi.
-- Seed awal memuat BRB, BATU, BTL; Bandung (BDG) dipakai untuk skenario susu segar.

INSERT INTO hubs (code, name, city, kind, is_market, is_active, lat, lon)
VALUES ('BDG', 'Sentra Susu Bandung', 'Bandung', 'SENTRA_PRODUKSI', false, true, -6.92, 107.62)
ON CONFLICT (code) DO NOTHING;
