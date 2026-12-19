# Riset API Harga (W1-07)

Status: **belum diverifikasi** — kerjakan hari 1–2 Minggu 1.

## Tujuan
Memastikan format respons, auth, rate limit, dan cakupan komoditas/kota untuk:
- PIHPS (Bank Indonesia / PIHPS Nasional)
- Bapanas

## Yang harus dicatat
- [ ] URL endpoint + metode + param wajib
- [ ] Format respons (JSON/HTML/CSV) dan contoh payload
- [ ] Auth (API key? publik?)
- [ ] Rate limit / fair use
- [ ] Cakupan komoditas (8 komoditas PRD) dan kota (10 hub)
- [ ] Pemetaan ke `commodity_price_mapping` dan `hub_price_mapping`
- [ ] Keputusan: adapter mana yang diprioritaskan, kapan jatuh ke `SYNTHETIC_REF`

## Fallback yang sudah berjalan
`SyntheticRefProvider` (harga acuan × faktor kota seeded) + snapshot 14 hari di
`regional_market_prices`, selalu berlabel `SYNTHETIC_REF`. Demo tidak pernah kosong.
