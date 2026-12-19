-- BMKG village forecast (adm4) per hub. Codes follow the Kemendagri
-- level-IV list that BMKG references; each was verified against
-- api.bmkg.go.id/publik/prakiraan-cuaca on 2026-12-09.
ALTER TABLE hubs ADD COLUMN IF NOT EXISTS adm4 TEXT;

UPDATE hubs SET adm4 = v.adm4
FROM (VALUES
  ('JKT',  '31.71.03.1001'),
  ('SUB',  '35.78.07.1001'),
  ('SMG',  '33.74.01.1001'),
  ('DPS',  '51.71.03.1005'),
  ('MKS',  '73.71.04.1001'),
  ('BTG',  '71.72.07.1001'),
  ('BTL',  '71.72.06.1001'),
  ('BDJ',  '63.71.05.1001'),
  ('BPN',  '64.71.06.1001'),
  ('MDN',  '12.71.17.1001'),
  ('AMQ',  '81.71.02.1010'),
  ('BRB',  '33.29.09.1002'),
  ('BATU', '35.79.01.1001'),
  ('PTK',  '61.71.05.1001')
) AS v(code, adm4)
WHERE hubs.code = v.code;
