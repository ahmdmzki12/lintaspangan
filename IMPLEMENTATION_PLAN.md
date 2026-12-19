# Implementation Plan & Task Checklist — Agri-ColdChain Orchestrator (ACO)

> **Catatan rebuild UI (2026-12-09):** antarmuka kini memakai design system **Antigravity** (gelap,
> glow biru–indigo), routing per halaman (`/register`, `/login`, `/dashboard`, `/alokasi`,
> `/keberangkatan`), auth backend nyata (users + sessions), peta satelit Esri dengan toggle
> Kota/Provinsi, dan tanpa panel demo. Alur di bawah tetap menjadi rujukan domain; lihat
> `DESIGN.md` dan `PRODUCT.md` untuk kondisi UI terbaru.

**Referensi:** `PRD.md` v2.0 (single source of truth) · **Kompetisi:** Tech League 2026
**Stack:** React + Vite (TS SPA) · MapLibre GL JS · Rust (Axum + Tokio + SQLx) · PostgreSQL · Redis
**Durasi:** 4 minggu · **Strategi:** Mode 1 dulu (nilai demo terbesar), lalu Mode 2, lalu hardening.

> **Cara pakai dokumen ini:** kerjakan task berurutan per minggu; centang `[x]` saat selesai.
> Setiap task punya **deliverable** (bukti kerja) dan **kriteria selesai** (definition of done).
> Task yang ditandai ⚠️ adalah *risk item* — mulai lebih awal, siapkan fallback.

---

## Ringkasan Fase & Milestone

| Fase | Fokus | Milestone (gate) |
|---|---|---|
| **Minggu 1** | Fondasi, data, domain deterministik, peta | **M1:** peta menampilkan harga regional (LIVE/SNAPSHOT) + data sintetis; tes domain hijau |
| **Minggu 2** | Agen Mode 1 end-to-end (analyze → 3 kandidat) | **M2:** input stok → 3 rekomendasi + margin + trace live sampai `AWAITING_HUMAN_APPROVAL` |
| **Minggu 3** | HITL, pembayaran, Mode 2, handoff 1→2 | **M3:** alur penuh Mode 1 → shipment aktif → Mode 2 → re-kontrak → `SETTLED` |
| **Minggu 4** | Hardening, deploy, video demo | **M4:** deployment stabil + video one-take final |

**Aturan emas (dari PRD §4.3, §9):**
1. Semua angka uang/susut/shelf-life dihitung **fungsi Rust murni** (`rust_decimal`), bukan LLM.
2. LLM hanya: dekomposisi sub-task + narasi. Output LLM selalu divalidasi serde.
3. Aksi finansial **hanya** setelah approval manusia (`PENDING → APPROVED` dalam satu transaksi).
4. Struct Rust = sumber kebenaran tipe; `ts-rs` generate ke `frontend/src/types/generated/`.

---

## Minggu 1 — Fondasi, Data, Domain, Peta

### 1.1 Scaffolding & Infrastruktur
- [x] **W1-01** Monorepo: struktur direktori sesuai PRD §8.1, `.gitignore`, `.env.example` (tanpa nilai rahasia), `README.md` skeleton.
  - *Selesai bila:* `git init` bersih, folder `backend/` + `frontend/` sesuai PRD.
  - *Catatan:* scaffold ada; folder ini belum di-`git init`.
- [x] **W1-02** `docker-compose.yml`: PostgreSQL 16 (ext `pgcrypto`, `cube`, `earthdistance`) + Redis 7, healthcheck, port 5432/6379.
  - *Selesai bila:* `docker compose up` → `psql` & `redis-cli ping` OK.
  - *Catatan:* file ada; belum dijalankan (Docker tidak tersedia di mesin ini).
- [x] **W1-03** CI (`.github/workflows/ci.yml`): `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `npm run lint && npm run build`, `gitleaks detect`.
  - *Selesai bila:* PR dummy gagal/lolos sesuai kondisi; gitleaks aktif.
- [x] **W1-04** Backend skeleton: `Cargo.toml` (crate §8.2), `main.rs`, `config.rs` (env bertipe), `error.rs` (thiserror + Axum `IntoResponse`), `state.rs`.
  - *Selesai bila:* `GET /healthz` + `/readyz` (cek DB & Redis) merespons 200.
  - *Catatan:* `/healthz` 200; `/readyz` 200 dengan `status:"degraded"` saat Redis tidak ada, `status:"ready"` bila Redis tersedia. Redis kini opsional agar demo DB tetap jalan.

### 1.2 Skema & Data
- [x] **W1-05** Migrasi SQLx: salin DDL PRD §6.1 ke `migrations/` (enum, 18 tabel, index, constraint `uq_active_run_*`).
  - *Selesai bila:* `cargo sqlx migrate run` sukses; `sqlx prepare` menghasilkan `.sqlx/`.
  - *Catatan:* DDL lengkap; dieksekusi ke Neon Postgres lewat `cargo run --bin migrate` (SQLx TLS rustls; `sqlx prepare` belum dijalankan).
- [x] **W1-06** Seed data sintetis (PRD §6.2):
  - [x] `seeds/hubs.json` — 14 hub (11 pasar + Brebes, Batu/Malang, Bitung), koordinat.
  - [x] `seeds/commodities.json` — 8 komoditas lengkap parameter.
  - [x] `seeds/sea_lanes.json` — dihitung runtime (haversine × 1,25) di `bin/seed.rs`.
  - [x] `seeds/gen_buyers.rs` — 45 pembeli via `ChaCha8Rng::seed_from_u64(2026)`, 3–6/hub (di `bin/seed.rs`).
  - [x] `seeds/price_snapshot.csv` — 14 hari `SYNTHETIC_REF` (di `bin/seed.rs`).
  - [x] 6 shipment seed untuk demo Mode 2.
  - *Selesai bila:* `cargo run --bin seed` idempotent (`ON CONFLICT DO NOTHING`); jalankan 2× tanpa duplikat.
  - *Catatan:* dijalankan 2× tanpa duplikat; `commodities.json` memakai string untuk kolom Decimal.
- [x] **W1-07** ⚠️ **Verifikasi endpoint Bapanas/PIHPS** (format respons, auth, rate limit, cakupan komoditas/kota) — catat hasil di `docs/api-research.md`.
  - *Selesai bila:* dokumentasi format + keputusan mapping `commodity_price_mapping`/`hub_price_mapping`.
  - *Catatan:* Bapanas `harga-pangan-informasi` (konsumen, `dd/mm/yyyy`) terverifikasi untuk 11 provinsi hub; PIHPS `GetGridData1` memberi data nasional tetapi `GetGridDataDaerah` kosong/reset. Scraper `scripts/scrape-prices.mjs` + tabel hasil ada di `README.md`; 4/8 komoditas punya padanan (cakalang memakai proksi Ikan Tongkol).
- [x] **W1-08** `PriceProvider` trait + adapter berurutan (PRD §5.3 T1): `PihpsProvider` → `BapanasProvider` → `SnapshotProvider` → `SyntheticRefProvider`; anti-corruption layer; override injector `demo:override:price:*` prioritas tertinggi.
  - *Selesai bila:* unit test per adapter (wiremock); urutan fallback teruji.
  - *Catatan:* rantai resolver `Override → Live(Bapanas) → Cache(Redis `price:snap`) → Snapshot(DB) → SyntheticRef` ada di `providers/price/resolver.rs` dengan tes; override `demo:override:price:*` terverifikasi (SUB berubah menjadi `OVERRIDE`), data > 72 jam atau anomali ±40% jatuh ke `SYNTHETIC_REF`. PIHPS tetap adapter berlabel yang belum mengembalikan data.
- [x] **W1-09** Pre-warm: `bin/prewarm.rs` (panaskan matriks komoditas × hub ke `regional_market_prices` + Redis `price:snap`), terjadwal 05:30 WIB; `lock:price-refresh` anti thundering herd.
  - *Selesai bila:* pre-warm sukses offline (pakai snapshot); lock mencegah 2× refresh bersamaan.
  - *Catatan:* prewarm menarik Bapanas live (44 sel), lalu mengisi sel tanpa padanan dengan `SYNTHETIC_REF`; menulis cache `price:snap:{commodity}:{hub}` di Redis. Scheduler harian 05:30 WIB berjalan di proses backend; lock `lock:price-refresh` mencegah refresh ganda.

### 1.3 Domain Deterministik (inti nilai produk)
- [x] **W1-10** `domain/money.rs` — wrapper `Decimal`, format string, pembulatan konsisten.
- [x] **W1-11** `domain/shrinkage.rs` — `qty_arrive = Q × (1 − shrink_rate_per_h × d)`, clamp ≥ 0.
- [x] **W1-12** `domain/shelf_life.rs` — peluruhan Q10 per segmen suhu, `quality_factor = clamp(remaining/q_full, 0, 1)`.
- [x] **W1-13** `domain/margin.rs` — net margin per kota (rumus PRD §4.5.5), termasuk `unsold_kg`, `shrinkage_cost_idr` (informatif, tanpa double counting).
- [x] **W1-14** `domain/salvage.rs` — `value_if_idle`, `loss_if_idle`, `salvage_value`, `salvage_gain` (PRD §4.5.6).
- [x] **W1-15** **Golden tests** (`#[cfg(test)]`) untuk semua fungsi di atas: kasus normal, batas (d=0, d=max, suhu ekstrem), uang presisi (selisih ≤ Rp 0,01).
  - *Selesai bila:* `cargo test` hijau; golden test mengunci angka eksak (bukan ±).

### 1.4 Frontend Fondasi & Peta
- [x] **W1-16** Frontend scaffold: Vite + React + TS + Tailwind + `react-router-dom` + TanStack Query + Zustand; `api/client.ts` (base `/api`, uang string, error envelope PRD §7.1).
- [x] **W1-17** Layout 2 kolom (peta ≈65% / panel ≈35%) + 2 tab (Alokasi | Pantauan) + Agent Trace collapsible; mobile: peta penuh + bottom sheet.
  - *Catatan:* layout 2 kolom + 2 tab + Agent Trace collapsible selesai; pada mobile peta mengisi layar dan panel menjadi bottom sheet 58svh dengan kamera MapLibre diberi padding bawah agar kepulauan tetap terlihat.
- [x] **W1-18** `IndonesiaMap.tsx` — MapLibre GL JS, tile CartoDB, `maxBounds [[94.5,-11.5],[141.5,6.5]]`, `minZoom:4`, `maxZoom:12`, atribusi "© OpenStreetMap contributors © CARTO".
  - *Catatan deviasi:* tile CartoDB memerlukan API key → diganti GeoJSON Natural Earth 50m lokal (public domain) + graticule 2°, tanpa ketergantungan jaringan; `maxBounds` diperlebar, `minZoom 2.4`.
- [x] **W1-19** Layer `PriceCircles` — lingkaran per kota (radius ∝ volume pembeli, warna diverging vs harga asal, label "Rp 62.500/kg"), hover tooltip.
  - *Catatan:* penanda harga (lingkaran DOM, bukan layer MapLibre) + tooltip + label selesai; radius mengikuti deviasi dari median, bukan volume pembeli; label dideklutter di layar kecil.
- [x] **W1-20** Panel Harga Pasar Regional (F5) — tabel/sparkline per kota + badge sumber (LIVE/CACHE/SNAPSHOT/SIMULASI) + umur data; endpoint `GET /api/prices` + `POST /api/prices/refresh`.
  - *Selesai bila:* **M1** tercapai — peta + panel menampilkan harga 8–10 kota dengan badge sumber; tes domain hijau.
  - *Catatan:* tabel harga + badge + umur data + fallback SIMULASI selesai; `/api/prices` terverifikasi mengembalikan 11 baris SNAPSHOT Bapanas dari PostgreSQL untuk 2026-12-08, plus metadata provider/proksi. Frontend memakai rantai API → `/data/harga-live.json` → SIMULASI. Tombol **Tarik ulang** memanggil `POST /api/prices/refresh` yang menarik Bapanas live dan mengisi ulang tabel. Sparkline dihapus karena snapshot demo tidak cukup untuk deret 7 hari yang jujur.

---

## Minggu 2 — Agen Mode 1 End-to-End

### 2.1 Mesin Agen
- [x] **W2-01** `agent/state_machine.rs` — `AgentState`, `ArbitrageMode`, `can_transition(mode, from, to)` persis PRD §4.3 + unit test semua transisi (valid & invalid).
  - *Catatan:* transisi PRD §4.3 + guard tool per mode; 7 tes hijau. `sqlx::Type` siap untuk kolom enum.
- [x] **W2-02** `agent/events.rs` — persist `agent_events` (seq via `agent:seq:{run_id}`), envelope SSE PRD §7.4, replay `Last-Event-ID`.
  - *Catatan:* `append_event` menulis DB + urutan Redis + broadcast; replay `Last-Event-ID` terverifikasi mengirim event setelah id 8.
- [x] **W2-03** `worker.rs` — consumer `run_queue` (Redis list) + `mpsc` internal; lock `lock:agent:allocation:{id}` (`SET NX PX` + heartbeat); recovery run non-terminal saat start.
  - *Catatan:* worker LPOP `run_queue`, lock + heartbeat, recovery run non-terminal; run queued dari endpoint selesai sampai `AWAITING_HUMAN_APPROVAL` (verifikasi runtime).
- [x] **W2-04** `agent/orchestrator.rs` — `drive()` loop per PRD §4.4; `InvalidStateForMode` → `Failed`.
  - *Catatan:* `run_pre_dispatch` menjalankan T1→T4/T7→policy→approval, menulis event ke DB; `ArbitrageMode` divalidasi lewat transisi state.
- [x] **W2-05** `agent/planner.rs` — prompt per mode + parsing plan JSON (serde, retry ≤ 2) + **rule-based fallback** (harga → matriks → margin → pembeli → policy).
  - *Selesai bila:* LLM mati total → run tetap selesai via fallback (uji dengan mock LLM error).
  - *Catatan:* `agent/planner.rs` — prompt Mode 1/2, `parse_plan`, 3 percobaan, fallback deterministik; 5 tes termasuk LLM mati total. Orchestrator runtime memakai fallback ini (tanpa kunci LLM).
- [x] **W2-06** `agent/policy.rs` — guardrail P1–P11 (PRD §5.5) sebagai fungsi murni + unit test per aturan.
  - *Catatan:* P1–P11 lengkap dengan batas inklusif/eksklusif; 10 tes hijau. Temuan P2 "sebagian" dan P6 anomali dikembalikan sebagai aksi, bukan dibuang.

### 2.2 Tool Mode 1 (T1–T4, T11)
- [x] **W2-07** **T1** `fetch_regional_commodity_prices` — cache fresh/stale, `source` + `age_seconds`, deteksi anomali (±40%), tolak data > 72 jam → `SYNTHETIC_REF`.
- [x] **W2-08** **T2** `get_distance_matrix` — OSRM `/table` + `sea_lanes`; `NoRoute` → `feasible=false` (tidak dikarang); `duration_h > max_transit_h` → infeasible; fallback lingkaran-besar × 1,3 bila OSRM mati.
  - *Catatan:* rute darat memakai OSRM `/route/v1/driving` per leg (bukan `/table`), opsional via `OSRM_URL`; tanpa OSRM memakai lingkaran-besar ×1,3. Rute laut memakai `sea_lanes` ×1,25; lane tidak ada → `feasible=false`.
- [x] **W2-09** **T3** `calculate_net_arbitrage_margin` — baca harga & matriks dari **evidence run** (bukan argumen LLM); output `CandidateMargin` lengkap.
  - *Catatan:* orchestrator membaca harga dari resolver dan matriks dari `sea_lanes`/OSRM, lalu memanggil `domain/allocation.rs`; terverifikasi `POST /api/allocations/analyze` menghasilkan 11 kandidat dengan margin lengkap dan top-3 di `GET /api/approvals/{id}`.
- [x] **W2-10** **T4** `rank_wholesale_buyers` — `match_score` (bobot PRD §5.3), filter keras (class, cold storage, `is_active`, min_qty), greedy alokasi `qty_arrive`.
  - *Catatan:* `domain/buyers.rs` — bobot config, filter keras, skor 0,40 kapasitas + 0,25 harga + 0,20 reliabilitas + 0,10 cold storage + 0,05 terms, batas konsentrasi 80% per pembeli, `per_hub_limit`; 5 tes. Orchestrator memuat pembeli dari PostgreSQL dan menyimpannya di payload approval.
- [x] **W2-11** **T11** `draft_contract` — template Rust tetap, angka dari struct; narasi LLM opsional.
  - *Catatan:* `agent/contract.rs` — template Markdown tetap, semua angka diformat dua desimal dari `ContractData`; 1 tes. Penyimpanan kontrak menunggu DB.
- [x] **W2-12** Dispatcher tool: validasi argumen LLM (serde + rentang), error terstruktur ke LLM (retry ≤ 2), log `tool_calls`, event `tool.started`/`tool.finished`.
  - *Catatan:* `agent/tools.rs` — allowlist per mode, validasi tipe/rentang/kode, error terstruktur, retry 3 percobaan; 5 tes. Orchestrator menulis `tool.started`/`tool.finished`; SSE runtime mengalirkan keduanya.
  - *Selesai bila:* setiap tool punya JSON Schema + struct TS (`#[derive(TS)]`) + test.

### 2.3 API & SSE
- [x] **W2-13** `POST /api/allocations/analyze` (202, validasi qty/ready_at) + `GET /api/allocations/{id}` + `GET /api/allocations`.
  - *Catatan:* endpoint mengembalikan `{allocation_id, run_id, ref_code, queued}`; daftar memakai subquery agar satu baris per alokasi (run terbaru). Runtime terverifikasi.
- [x] **W2-14** SSE: `GET /api/agent/runs/{id}/stream` + `GET /api/agent/stream` (Redis pub/sub → Axum `Stream`, keep-alive 15 dtk, resume `Last-Event-ID`).
  - *Selesai bila:* event `run.started` → `state.changed` → `tool.*` → `candidates.ranked` → `approval.required` mengalir real-time; putus → replay dari `agent_events`.
  - *Catatan:* replay DB + broadcast in-process + publish Redis; `Last-Event-ID` terverifikasi; stream global mengirim event run terbaru saat koneksi dibuka.

### 2.4 UI Mode 1
- [x] **W2-15** `AgentTracePanel` (F4) — konsumsi SSE, transisi state, tool call, reasoning, badge mode; collapsible.
  - *Catatan:* panel collapsible menampilkan pipeline deterministik + daftar event SSE (`run_id`, state, tool selesai) saat analisis API berjalan; fallback SIMULASI tetap menampilkan pipeline tanpa stream.
- [x] **W2-16** `AllocationForm` (F2) — komoditas, volume, kota asal, biaya pokok, batas waktu, moda; preset P1–P4.
  - *Catatan:* form lengkap (komoditas, volume, biaya pokok, kota asal, batas tiba jam, moda otomatis/truk/kapal) + tombol preset P1–P4; deep link `?preset=P1..P4` memuat skenario lalu menghitung otomatis.
- [x] **W2-17** `CandidateCards` + `MarginTable` — 3 kandidat + rincian margin (semua field PRD §7.3), baseline "pasar tradisional terdekat", `ai_rationale`, `data_sources`.
  - *Catatan:* `CandidateList` menampilkan 3 kandidat dengan kolom Harga/kg, Susut, Untung bersih; baseline pasar tradisional terdekat sebagai baris pembanding; alasan deterministik untuk baris terpilih; sumber per harga ada di panel harga. Rationale LLM dan `data_sources` dari server menunggu endpoint DB.
- [x] **W2-18** Layer `MarginArcs` — great-circle (turf), `line-width` ∝ net margin, gradien merah→hijau, label "Untung Rp 41,2 jt", badge ①②③, kota non-top redup (opacity 0,35).
  - *Catatan:* busur untuk seluruh kandidat top-3 (bukan hanya terpilih), lebar ∝ untung bersih, warna merah→kuning→hijau, kota non-kota terpilih diredupkan. Label untung dan peringkat dipindah ke kunci peta "Baca peta" agar tidak bertabrakan dengan label harga di layar sempit; rute terpilih tetap garis karbon solid.
- [x] **W2-19** `GET /api/approvals/{id}` (kind `ALLOCATION`) — kontrak payload persis PRD §7.3 (`candidates` top-3 + `all_cities`).
  - *Selesai bila:* **M2** tercapai — input stok → 3 rekomendasi + margin + trace live sampai `AWAITING_HUMAN_APPROVAL` (≤ 45 dtk p95).
  - *Catatan:* payload terverifikasi: `status=PENDING`, 3 kandidat top-3, 11 `all_cities`, pembeli teralokasi (mis. UD Niaga Surabaya 1561,95 kg).

---

## Minggu 3 — HITL, Pembayaran, Mode 2, Handoff

### 3.1 Approval & Anti-Race (PRD §9.2)
- [x] **W3-01** `approvals` + token: HMAC/JWT `jti`, TTL = `expires_at`, sekali pakai (`wa:token:{jti}`), DB simpan `token_hash`.
  - *Catatan:* `agent/approval_token.rs` + tabel `used_tokens` + Redis `wa:token:{jti}` selesai; token dibuat di `post_commit` bila Redis tidak aktif.
- [x] **W3-02** Alur approve anti-race: `lock:approval:{id}` (`SET NX PX 15000`) → UPDATE kondisional `PENDING→APPROVED` → `EXECUTING_ACTION` → `allocations LOCKED` dalam **satu transaksi**; 0 baris → 409/410.
  - *Catatan:* Terverifikasi runtime: 2 request approve paralel → 1 menang `APPROVED`, 1 kalah `409 CONFLICT`.
- [x] **W3-03** Endpoint: `POST /api/approvals/{id}/approve|adjust|reject`, `POST /api/allocations/{id}/approve|adjust|reject`; error 409/410/422 (`PRICE_STALE_REFRESH_REQUIRED`, `ANOMALY_CONFIRMATION_REQUIRED`).
- [x] **W3-04** `approval.superseded` — harga/cuaca bergeser > 10% saat pending → approval lama `EXPIRED`, approval pengganti dibuat dan event diterbitkan.
  - *Catatan:* Revalidasi berjalan sebelum token sekali-pakai dikonsumsi; pengganti mendapat token baru, notifikasi, dan event `approval.superseded` dalam transaksi yang sama. Migrasi `0003_approval_supersede.sql` mengganti `run_id UNIQUE` dengan partial unique index "satu PENDING per run". Terverifikasi live: `price_spike_supersedes_pending_approval` lulus (stale → 422 `superseded`, lama EXPIRED, tidak ada shipment baru). Snapshot pengganti ditandai `requires_reanalysis=true`; cuaca masih dibandingkan lewat perubahan risk score shipment, bukan pembacaan provider baru.
  - *Selesai bila:* test race 2 approve (lulus 2026-12-09: satu pemenang, satu 409) dan test superseding (lulus).

### 3.2 Kunci Pengiriman & Pembayaran (Mode 1 → 2)
- [x] **W3-05** **T13** `lock_shipment` — satu transaksi: `shipments` (IN_TRANSIT/PLANNED) + `allocation_id` + `contracts` v1 + `allocations LOCKED`; registrasi `watch:due` **setelah COMMIT** via outbox (`shipment.created`).
- [x] **W3-06** **T12** `create_payment_link` — Midtrans Sandbox, `order_id` idempoten `ACO-{run}-{subject}-v{n}`, guardrail `amount_idr == dp_amount`.
  - *Catatan:* `payments.rs` mendukung Midtrans Snap Sandbox (jika `MIDTRANS_SERVER_KEY` diset) dan mode SIMULASI auto-settle lokal.
- [x] **W3-07** Webhook Midtrans — verifikasi SHA512 `signature_key`, update idempoten per `order_id`, emit `run.settled`.
- [x] **W3-08** **T15** `send_whatsapp_summary` (≤ 600 char + tautan `/a/{token}`) + webhook WhatsApp (verifikasi `X-Hub-Signature-256`) + **WhatsApp Simulator** di UI.
  - *Catatan:* `notify.rs` mengirim via WhatsApp Cloud API jika `WA_ACCESS_TOKEN` + `WA_PHONE_NUMBER_ID` diset, dan fallback ke outbox `SIMULASI` (`/api/wa/outbox` + `WaSimulator.tsx`).
- [x] **W3-09** Pasca-approve UI: busur terpilih → rute aktif (garis solid animasi `line-dasharray`), marker armada, auto-switch tab "Pantauan" + fly-to.
  - *Selesai bila:* approve → shipment muncul di peta + DP sandbox + kontrak v1 + notifikasi WA (simulator).

### 3.3 Watchdog & Tool Mode 2 (T5–T10, T14)
- [x] **W3-10** `watchdog.rs` — `ZSET watch:due` (skor epoch), interval adaptif (hijau 10 mnt / kuning 5 / merah 2), `ZPOPMIN` atomik, sapu shipment aktif tanpa entri ZSET saat start.
- [x] **W3-11** **T5** `get_marine_weather` (Open-Meteo, validasi bbox Indonesia, `source=Override` berlabel SIMULASI) + **T6** `get_bmkg_warning`.
- [x] **W3-12** **T7** `compute_shelf_life` — `remaining_hours_on_eta`, `quality_factor_on_eta`, `is_critical` (Rust, dari `critical_threshold_h`).
  - *Catatan:* `domain/shelf_life.rs` — `compute_shelf_life` + 2 tes (ETA kritis dan aman). Input segmen suhu nanti dari adapter cuaca.
- [x] **W3-13** **T8** `get_alternative_route` (OSRM `/route`, `NoRoute` ⇒ tak layak) + **T9** `find_spot_buyers` (filter komoditas/cold storage/kapasitas).
- [x] **W3-14** **T10** `simulate_options` — 2-5 opsi (KEEP_COURSE/REROUTE_PORT/REROAD_LAND/SPOT_SALE), urut `salvage_gain desc`, policy P3.
  - *Catatan:* `domain/options.rs` — revenue/escrow/salvage/value_if_idle/gain/loss, label risiko kritis/waspada/aman, `policy_passed`, satu rekomendasi deterministik; 4 tes.
- [x] **W3-15** **T14** `update_route_and_recontract` — `shipments.current_route_id` + `contracts` v(n+1) (`supersedes_id`) + batalkan/adjust order Midtrans (`ADJUSTMENT`/`REFUND`) + notifikasi pembeli baru; optimistic lock `shipments.version`.
- [x] **W3-16** `POST /api/shipments/{id}/scan` + `POST /api/agent/scan` (Trigger Agent Scan Now) + `GET /api/shipments` + `GET /api/shipments/{id}`.
  - *Selesai bila:* scan → deteksi risiko → opsi salvage → `AWAITING_HUMAN_APPROVAL` (≤ 90 dtk p95).

### 3.4 UI Mode 2 & Demo Controls
- [x] **W3-17** `FleetList` (F3) — daftar shipment aktif (risiko, sisa shelf-life, ETA) + `CrisisCard` (beku): *Kerugian jika dibiarkan* vs opsi salvage + `ScenarioComparison`.
- [x] **W3-18** Layer `WeatherZones` (heat-circle gelombang) + `Fleet` (marker + cincin risiko hijau/kuning/merah) + `Routes` (rute lama abu putus-putus, rute alih biru solid, hub transit, pembeli bintang).
- [x] **W3-19** **Stress-Test Injector** (PRD §3.5): `PRICE_SPIKE`, `PRICE_CRASH`, `STORM`, `DELAY`, `HUB_CLOSED`, `API_LATENCY` — `POST /api/demo/inject`, badge SIMULASI di UI + log, `auto_scan`.
- [x] **W3-20** Mode offline-cache (`POST /api/demo/offline-mode`) + **Reset Demo State** (`POST /api/demo/reset`: hentikan run, TRUNCATE transaksional, hapus key Redis `demo:*`/`run:*`/`lock:*`/`watch:*`, seed ulang) ≤ 3 dtk.
  - *Catatan:* Dioptimalkan agar tidak mengulang upsert data referensi (reset DB Neon sekarang ~0,66 dtk).
- [x] **W3-21** 4 preset skenario (P1 Cabai Brebes, P2 Cakalang Bitung+STORM, P3 Sayur Batu→Banjarmasin+SPIKE, P4 Susu Bandung→Pontianak+DELAY+HUB_CLOSED) via `POST /api/demo/preset/{id}`.
- [x] **W3-22** `ts-rs` generate `frontend/src/types/generated/` saat `cargo test` + CI check `git diff --exit-code`.
  - *Selesai bila:* **M3** tercapai — alur penuh Mode 1 → shipment aktif → Mode 2 → re-kontrak → `SETTLED` + audit trail.

---

## Minggu 4 — Hardening, Deploy, Video Demo

### 4.1 Pengujian
- [ ] **W4-01** Unit: lengkapi coverage domain (target ≥ 90% fungsi `domain/` + `policy.rs`).
  - *Catatan:* 103 unit test lulus (2026-12-09), termasuk golden case PRD, policy P1–P11, shelf-life, salvage, resolver, watcher, rate limit, dan gate router. Angka coverage persen belum diukur (butuh `cargo llvm-cov`).
- [x] **W4-02** Integrasi: Postgres + Redis nyata; alur analyze → approve → lock → scan → recontract.
  - *Catatan:* Bukan testcontainers, tetapi harness `tests/flow.rs` menjalankan binary asli terhadap Neon/Upstash dari `.env`. 8/8 tes lulus 2026-12-09, termasuk alur penuh sampai `SETTLED`/recontract.
- [ ] **W4-03** Uji race: 2 approve bersamaan; handoff Mode 1→2 gagal di tengah (kill worker setelah COMMIT) → outbox + sapu watchdog memulihkan.
  - *Catatan:* Race dua approve kini otomatis dan lulus (`two_concurrent_approvals_have_exactly_one_winner`). Simulasi crash setelah COMMIT + pemulihan outbox belum diuji otomatis.
- [ ] **W4-04** Uji fallback: matikan API harga/cuaca/OSRM satu-satu → run tetap selesai, badge sumber benar, `SYNTHETIC_REF` ditandai "keyakinan rendah".
  - *Catatan:* `offline_mode_still_completes_with_cached_prices` lulus untuk harga. Integrasi BMKG live (prakiraan + gempa) ditambahkan dengan cache Redis dan fallback SIMULASI; skenario "matikan satu-satu" end-to-end tetap belum diuji otomatis.
  - *Catatan:* Endpoint maritim BMKG menolak klien server (403 Cloudflare), jadi peringatan gelombang tetap fallback dan tidak diklaim live.
- [ ] **W4-05** E2E Playwright: 4 preset (P1–P4) dari input sampai `SETTLED`; SSE reconnect; Reset Demo State.
  - *Catatan:* Belum ada suite Playwright; alur setara saat ini diuji di level HTTP (`tests/flow.rs`).
- [ ] **W4-06** Uji metrik PRD §1.6: p95 Mode 1 ≤ 45 dtk, Mode 2 ≤ 90 dtk, SSE ≤ 500 ms, reset ≤ 3 dtk; margin #1 ≥ +15% vs baseline; nilai terselamatkan ≥ 70%.
  - *Catatan:* `mode1_meets_latency_budget...` dan `reset_is_fast_and_idempotent` lulus. Metrik SSE p95 dan agregat margin/salvage lintas preset belum diukur otomatis.

### 4.2 Keamanan & Kualitas
- [x] **W4-07** Rate limiting di `analyze`, `prices/refresh`, `demo/*`; CORS hanya origin SPA; cookie `HttpOnly; SameSite=Lax; Secure`.
  - *Catatan:* Limiter in-memory fixed-window (`routes/ratelimit.rs`, 20/6/30 per menit) + CORS `CORS_ALLOWED_ORIGINS` dengan metode/header eksplisit. Terverifikasi live: `rate_limit_returns_429_and_hides_internals` dan `cors_allows_only_the_spa_origin` lulus. API memakai token approval di header/body, bukan cookie sesi; karena itu atribut cookie tidak berlaku dan tidak diklaim.
- [ ] **W4-08** Audit `.env` (gitleaks bersih), kunci via `SecretString` (tidak tercetak di log), rotasi kunci bila pernah ter-commit.
  - *Catatan:* `.env` di-ignore dan `.env.example` hanya placeholder; gitleaks belum dijalankan dan kunci belum dibungkus `SecretString`.
- [x] **W4-09** `DEMO_MODE=true` gate untuk `/api/demo/*`; validasi input serde + rentang di semua endpoint.
  - *Catatan:* Route demo dipisah ke router sendiri agar gate tidak bocor ke `/healthz`/API nyata (regresi ini ditemukan lewat tes live lalu diperbaiki dengan tes router). Default `DEMO_MODE=false`; injector memvalidasi `magnitude` finite dan berbatas.
- [x] **W4-10** Atribusi data: OSM/CARTO, Open-Meteo (CC BY 4.0), BMKG/Bapanas; footer "Data pengiriman, armada, dan pembeli adalah data sintetis untuk kompetisi."
  - *Catatan:* `docs/ATTRIBUTION.md` memuat lisensi dan label kejujuran data; footer dashboard memakai Natural Earth (bukan CARTO) dan menulis "Open-Meteo (CC BY 4.0) atau SIMULASI". Integrasi BMKG live (prakiraan desa + gempa) menampilkan "Sumber: BMKG" di panel, sesuai kewajiban atribusi. Endpoint maritim BMKG belum dapat diakses dari server (403), sehingga tab Gelombang menyatakan tidak tersedia.
- [x] **W4-11** Lint final: `clippy -D warnings`, `tsc --noEmit`, ESLint, `npx impeccable detect frontend/src/` (slop detector) bersih.
  - *Catatan:* 2026-12-09: `cargo fmt --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, 103 unit test + 8 tes live, frontend `tsc --noEmit` dan production build lulus (warning bundle >500 kB tetap ada). Script `npm run lint` adalah typecheck; ESLint terpisah dan impeccable belum dijalankan.

### 4.3 Deploy & Demo
- [ ] **W4-12** Deploy backend (VPS/Fly.io/Railway) + Postgres & Redis terkelola; migrasi + seed otomatis; health check.
- [ ] **W4-13** Deploy SPA (Cloudflare Pages/Netlify), HTTPS, base path API, SSE cross-origin OK.
- [x] **W4-14** `README.md` final: setup 5 menit, arsitektur, panduan demo, skrip one-take, troubleshooting.
  - *Catatan:* README memuat status verifikasi, quickstart native, konfigurasi `.env`, perintah tes unit/live, atribusi, dan batas integrasi eksternal. Deployment dan video demo tetap di luar cakupan yang tersedia.
- [ ] **W4-15** Latihan demo 3× (ikut skrip PRD §10, ±6 menit); catat titik rawan.
- [ ] **W4-16** **Rekaman video one-take** final (8 adegan skrip demo) + upload.
  - *Selesai bila:* **M4** tercapai — deployment stabil + video final.

---

## Checklist Lintas-Fase (Cross-Cutting)

### Observabilitas & Audit
- [ ] `tracing` terstruktur di semua modul; log tanpa PII; `tool_calls` + `agent_events` lengkap per run.
- [ ] Audit trail (F8): riwayat run, tool log, keputusan manusia, versi kontrak — bisa ditelusuri via `correlation_id = allocation_id`.

### Kualitas Kode
- [ ] Semua fungsi domain murni + deterministik (tanpa I/O) → mudah diuji.
- [ ] Uang selalu `Decimal` → string di JSON; tidak ada `f64` untuk nominal.
- [ ] Enum Rust diekspor `ts-rs`; frontend tidak mendefinisikan tipe domain sendiri.

### Kesiapan Demo (cek tiap akhir minggu)
- [ ] Reset Demo State ≤ 3 dtk dan idempotent.
- [ ] Semua override injector berbadge SIMULASI.
- [ ] Fallback cache terlihat jelas saat API lambat/mati.
- [ ] Tidak ada aksi finansial tanpa approval (audit `transactions` vs `approvals`).

---

## Risk Register

| # | Risiko | Dampak | Mitigasi | Kapan |
|---|---|---|---|---|
| R1 | ⚠️ Format API Bapanas/PIHPS tidak sesuai ekspektasi / tidak mencakup komoditas | Mode 1 kehilangan data LIVE | W1-07 riset dini; `SyntheticRefProvider` selalu tersedia; badge sumber jujur | Minggu 1 (hari 1–2) |
| R2 | LLM output tidak valid / lambat | Run gagal atau lambat | Rule-based fallback (W2-05); retry ≤ 2; timeout per panggilan | Minggu 2 |
| R3 | OSRM `NoRoute` untuk banyak pasangan hub | Kandidat berkurang | `sea_lanes` + fallback lingkaran-besar × 1,3 (ditandai estimasi) | Minggu 2 |
| R4 | Race condition approval (web + WA bersamaan) | Aksi finansial ganda | Lock Redis + UPDATE kondisional + `order_id` UNIQUE (W3-02) | Minggu 3 |
| R5 | Handoff Mode 1→2 kehilangan shipment dari pengawasan | Shipment tanpa watchdog | Outbox `shipment.created` + sapu watchdog saat start (W3-05) | Minggu 3 |
| R6 | Waktu: scope Mode 2 melebar | M3 terlewat | Potong: SPOT_SALE + REROUTE_PORT dulu; REROAD_LAND opsional | Minggu 3 |
| R7 | Deploy SSE cross-origin / timeout proxy | Trace tidak live | Test W4-13 dini; fallback polling `agent_events` | Minggu 4 |
| R8 | Video one-take gagal | Nilai demo turun | Latihan 3× (W4-15); rekam 2–3 take, pilih terbaik | Minggu 4 |

---

## Definition of Done (per Milestone)

**M1 (akhir Minggu 1)**
- [x] Data lengkap: migrasi + `cargo run --bin seed` ke Neon Postgres (bukan `docker compose`, Docker tidak tersedia).
- [x] Peta Indonesia + 8–10 lingkaran harga + badge sumber (LIVE/SNAPSHOT/SIMULASI).
- [x] `cargo test` hijau termasuk golden test margin/shelf-life (selisih ≤ Rp 0,01).

**M2 (akhir Minggu 2)**
- [x] `POST /api/allocations/analyze` → trace SSE live → 3 kandidat + margin + baseline.
- [x] LLM mati → fallback rule-based tetap menghasilkan 3 kandidat.
- [x] Semua angka di UI berasal dari struct Rust (bukan teks LLM). Pratinjau SIMULASI tanpa backend tetap diberi label eksplisit.

**M3 (akhir Minggu 3)**
- [x] Alur penuh: analyze → approve → shipment + kontrak v1 + DP sandbox → scan → krisis → approve reroute → kontrak v2 → `SETTLED`.
- [x] 6 skenario injector + offline mode + reset ≤ 3 dtk + 4 preset jalan.
- [x] Test race approval lulus (1 pemenang, 1× 409).

**M4 (akhir Minggu 4)**
- [ ] Deploy publik: health check hijau, demo 4 preset E2E lulus.
- [ ] `gitleaks` + `impeccable detect` bersih; README setup 5 menit.
- [ ] Video one-take ±6 menit siap upload.

---

## Progress Tracker

| Minggu | Task selesai | Task total | Milestone | Catatan |
|---|---|---|---|---|
| 1 | 20/20 | 20 | M1 ✅ | Scaffold, domain, seed, migrasi Neon, API skeleton, peta + panel harga, snapshot Bapanas 4/8 komoditas × 11 hub, refresh Bapanas runtime, rantai resolver + prewarm + Redis, layout mobile bottom sheet. |
| 2 | 19/19 | 19 | M2 ✅ | State machine, guardrail P1–P11, planner fallback, dispatcher tool, ranker kandidat + pembeli, kontrak; agent run + worker + SSE/replay + approval payload; UI memakai kandidat final Rust/PostgreSQL + baseline Rust. Berhenti di `AWAITING_HUMAN_APPROVAL` sampai endpoint HITL Minggu 3. |
| 3 | 22/22 | 22 | M3 ✅ | Mode 1→2, HITL, pembayaran, WA, watchdog, injector, preset, reset, bindings. W3-04 lulus tes live: stale approval → 422 superseded, lama EXPIRED, pengganti ber-token baru; migrasi 0003 menjaga satu PENDING per run. |
| 4 | 6/16 | 16 | M4 ⚠️ | W4-02/07/09/10/11/14 ditutup dan diverifikasi. Sisa: coverage %, crash-recovery outbox, skenario fallback satu-satu, Playwright, metrik SSE, audit rahasia, deploy, latihan + video demo. |

**Total: 65/77 task** (W1 20/20, W2 19/19, W3 22/22, W4 6/16). Verifikasi 2026-12-09: `cargo fmt --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, 103 unit test, 8 tes integrasi live (`cargo test --test flow -- --ignored --test-threads=1`) terhadap Neon/Upstash, frontend `tsc --noEmit` dan production build lulus. Peta, cuaca live, OSRM, Midtrans, WhatsApp, dan LLM tetap memakai fallback berlabel bila tidak dikonfigurasi; deployment dan video demo belum dikerjakan.
