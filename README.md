<div align="center">

<a href="#lintas-pangan">
  <img src="frontend/public/favicon.svg" width="76" height="76" alt="Lintas Pangan Logo" />
</a>

# Lintas Pangan

**Agri-ColdChain Arbitrage Orchestrator untuk Rantai Pasok Pangan Nusantara**

Satu platform, satu siklus hidup muatan segar lintas pulau: agen otonom memilih pasar tujuan paling menguntungkan (**Mode 1 · `PRE_DISPATCH`**), lalu mengawal pengiriman dari risiko cuaca laut hingga tiba (**Mode 2 · `IN_TRANSIT_RESCUE`**). Seluruh kalkulasi uang, susut Q10, dan masa simpan dijalankan secara **deterministik di Rust** — manusia tetap memegang kendali persetujuan akhir (**Human-in-the-Loop**).

[![Rust](https://img.shields.io/badge/Rust-Axum%20%2B%20Tokio-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React%2018-TypeScript%20%2B%20Vite-111319?style=flat-square&logo=react&logoColor=64D2FF)](https://react.dev/)
[![MapLibre](https://img.shields.io/badge/MapLibre%20GL-Vector%20Maps-396CB2?style=flat-square&logo=maplibre&logoColor=white)](https://maplibre.org/)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-SQLx-336791?style=flat-square&logo=postgresql&logoColor=white)](https://www.postgresql.org/)
[![Redis](https://img.shields.io/badge/Redis-Upstash%20%2B%20SSE-DC382D?style=flat-square&logo=redis&logoColor=white)](https://redis.io/)
[![Docker](https://img.shields.io/badge/Docker-Single%20Container-2496ED?style=flat-square&logo=docker&logoColor=white)](./Dockerfile)
[![Tests](https://img.shields.io/badge/Backend%20Tests-110%20passed-22c55e?style=flat-square)](#pengujian--verifikasi)

![Bapanas](https://img.shields.io/badge/Harga%20Utama-Bapanas%2038%20Provinsi-0284c7?style=flat-square)
![PIHPS](https://img.shields.io/badge/Gap--Filler-PIHPS%20Bank%20Indonesia-0f766e?style=flat-square)
![BMKG](https://img.shields.io/badge/Cuaca%20%26%20Gempa-BMKG%20Live-1e40af?style=flat-square)
![Open-Meteo](https://img.shields.io/badge/Gelombang%20%26%20Angin-Open--Meteo-ea580c?style=flat-square)

**[Fitur](#fitur-utama) · [Arsitektur](#arsitektur-sistem) · [Deploy Docker](#deploy-1-container-docker) · [Quickstart](#quickstart-lokal-tanpa-docker) · [PRD](./PRD.md)**

<br />

<sub><b>Tech League 2026 — GDGoC IPB University</b> · <i>Tema: Agentic Era: Human-AI Collaboration in the Digital Economy</i></sub>

</div>

---

## Daftar Isi

- [Mengapa Lintas Pangan?](#mengapa-lintas-pangan)
- [Fitur Utama](#fitur-utama)
- [Arsitektur Sistem](#arsitektur-sistem)
- [Integrasi Data Realtime & Fallback](#integrasi-data-realtime--fallback)
- [Deploy 1 Container (Docker)](#deploy-1-container-docker)
- [Quickstart Lokal (Tanpa Docker)](#quickstart-lokal-tanpa-docker)
- [Environment Variables](#environment-variables)
- [Pengujian & Verifikasi](#pengujian--verifikasi)
- [Struktur Proyek](#struktur-proyek)
- [Dokumentasi & Atribusi](#dokumentasi--atribusi)

---

## Mengapa Lintas Pangan?

Distribusi pangan segar Indonesia (ikan, cabai, bawang, daging, telur, susu, beras, sembako) melintasi ribuan kilometer laut dan darat. Dua keputusan termahal masih sering diambil secara manual:

1. **Sebelum berangkat (`PRE_DISPATCH`):** ke kota mana muatan sebaiknya dikirim agar margin bersih tertinggi setelah dikurangi ongkos kapal/truk, susut bobot biologis (Q10), dan kapasitas pembeli grosir?
2. **Saat berlayar (`IN_TRANSIT_RESCUE`):** saat gelombang tinggi atau gempa menunda pelayaran melewati masa simpan, apakah lebih untung tetap lanjut, mengalihkan kapal ke pelabuhan terdekat, atau menjual cepat (*spot sale*)?

**Lintas Pangan** menggabungkan kedua keputusan itu dalam satu platform dengan batas **Human-AI** yang tegas: AI merencanakan dan menarasikan alasan, Rust menghitung seluruh angka keuangan secara eksak (`rust_decimal`), dan operator manusia menyetujui setiap kontrak serta transaksi escrow.

---

## Fitur Utama

- **Cakupan Nasional 38/38 Provinsi (`42` Hub):** Pelabuhan, pasar induk, dan sentra produksi dari Banda Aceh hingga Jayapura, Timika, dan Merauke — lengkap dengan kode wilayah `adm4` BMKG terverifikasi.
- **33 Komoditas dalam 7 Kategori:**
  - `PERIKANAN` (6): Ikan cakalang, Tuna segar, Udang vaname, Ikan kembung, Ikan tongkol, Ikan bandeng
  - `HORTIKULTURA` (7): Cabai rawit merah, Cabai rawit hijau, Cabai merah keriting, Cabai merah besar, Bawang merah, Bawang putih bonggol, Sayur dataran tinggi
  - `DAGING` (4): Daging sapi segar, Daging ayam ras, Daging kerbau segar, Daging kerbau beku
  - `TELUR` (1) & `SUSU` (1): Telur ayam ras, Susu segar
  - `PANGAN_POKOK` (7): Beras premium, medium, SPHP, medium non SPHP, khusus lokal, Jagung pakan, Kedelai
  - `SEMBAKO` (7): Gula konsumsi, Minyak goreng kemasan/curah, Minyakita, Tepung terigu curah/kemasan, Garam konsumsi
- **Agen Otonom Mode 1 & Mode 2:** State machine Rust dengan guardrail deterministik **P1–P11** (kapasitas pembeli, sisa umur simpan, anomali harga, nilai maksimum, dan batas persetujuan).
- **Human-in-the-Loop (HITL) & Escrow:** Persetujuan *Approve / Adjust / Reject* dengan token anti-race, kontrak berversi (`v1` → `v2`), serta faktur DP dan pelunasan via Midtrans Sandbox.
- **Multi-Tenant Bersama (Shared Workspace):** 1 organisasi/koperasi dapat berbagi 1 workspace operasional hingga **3 akun operator** dengan isolasi data ketat per `tenant_id`.
- **Papan Harga & Peta Cuaca Interaktif:** Ringkasan arbitrase (*Termurah / Rata-rata / Termahal / Selisih*), filter kota & kategori, peta koridor laut/darat dengan lapisan cuaca BMKG dan penanda gempa terkini.
- **Jejak Agen Realtime (SSE):** Streaming progres penalaran dan tool call (`T1`–`T9`) langsung ke UI melalui `Server-Sent Events`.

---

## Arsitektur Sistem

```mermaid
flowchart LR
  subgraph Client["Frontend (React + Vite + TypeScript)"]
    UI["Architectural Bento UI\n(Dashboard · Cuaca · Alokasi · Keberangkatan · Invoice)"]
  end

  subgraph Container["Single Docker Container (Port 8080)"]
    Axum["Axum API + Static SPA Server\n(tower-http ServeDir fallback)"]
    Engine["Rust Agent State Machine\n(Mode 1 & Mode 2 · Guardrail P1–P11)"]
    Worker["Background Worker & Watchdog\n(tokio + Redis ZSET)"]
  end

  subgraph Data["Penyimpanan & Cache"]
    PG[("PostgreSQL (Neon)\n11 migrations · multi-tenant")]
    RD[("Redis (Upstash)\ncache · run_queue · SSE")]
  end

  subgraph External["Sumber Data Publik"]
    BAP["Panel Harga Bapanas\n(Utama · 38 provinsi)"]
    PIH["PIHPS Bank Indonesia\n(Gap-filler · GetGridData1)"]
    BMKG["BMKG Open Data\n(Prakiraan & Gempa)"]
    OM["Open-Meteo\n(Marine + Wind)"]
    MID["Midtrans Sandbox\n(Escrow DP / Pelunasan)"]
  end

  UI -->|REST / SSE| Axum
  Axum --> Engine
  Engine --> Worker
  Axum --> PG
  Axum --> RD
  Engine --> BAP
  Engine --> PIH
  Engine --> BMKG
  Engine --> OM
  Engine --> MID
```

---

## Integrasi Data Realtime & Fallback

Prinsip transparansi Lintas Pangan: **data acuan atau simulasi tidak pernah disamarkan sebagai data live.**

| Sumber Data | Status | Peran & Label UI |
|---|---|---|
| **Panel Harga Bapanas** | Live (harian) | Sumber utama **38 provinsi** (`1.058` baris snapshot pada uji live `2026-12-19`) → **`Data BAPANAS`** |
| **PIHPS Bank Indonesia (`GetGridData1`)** | Live (hari kerja, fallback H-3) | Penutup otomatis celah *(komoditas, hub)* yang kosong di Bapanas (`128` baris tambahan pada uji live) → **`Data PIHPS`** |
| **BMKG Prakiraan Cuaca & Gempa** | Live | Prakiraan desa/kelurahan (`adm4` di 42 hub, cache 30 mnt) dan gempa terkini (cache 60 dtk) |
| **Open-Meteo Marine + Forecast** | Live (`WEATHER_LIVE=true`) | Tinggi gelombang (`marine-api`) + kecepatan angin (`api.open-meteo.com`) secara paralel |
| **BMKG Wave Warning** | Terbatas (`403`) | Fallback aman ke `regions: []` tanpa mengganggu peta; tinggi gelombang tetap tersedia dari Open-Meteo |
| **Komoditas Tanpa Seri Publik** | Referensi | *Sayur dataran tinggi*, *Tuna segar*, *Udang vaname*, *Susu segar* → **`Harga Acuan`** |
| **Pembeli, Armada, Sea Lanes & Pembayaran** | Simulasi | Data sintetis kompetisi di PostgreSQL & Midtrans Sandbox |

---

## Deploy 1 Container (Docker)

Frontend (`frontend/dist`) dan backend (`aco-backend`) dikemas menjadi **satu container produksi** non-root (`appuser`) lengkap dengan `HEALTHCHECK /healthz`, binary `migrate`, dan binary `seed`. Backend Axum otomatis melayani seluruh aset SPA sebagai fallback untuk route non-API.

### 1. Build image

```bash
docker build -t lintas-pangan .
```

### 2. Jalankan migrasi & seed database

```bash
docker run --rm -e DATABASE_URL="postgresql://..." lintas-pangan /app/migrate
docker run --rm -e DATABASE_URL="postgresql://..." lintas-pangan /app/seed
```

### 3. Jalankan aplikasi

```bash
docker run -d --name lintas-pangan \
  -p 8080:8080 \
  -e DATABASE_URL="postgresql://..." \
  -e REDIS_URL="rediss://..." \
  -e APP_SECRET="ganti-dengan-secret-panjang-acak" \
  -e BMKG_LIVE=true \
  -e WEATHER_LIVE=true \
  -e DEMO_MODE=false \
  lintas-pangan
```

Image ini langsung kompatibel dengan **Railway**, **Render**, **Fly.io**, dan **Google Cloud Run** (otomatis membaca variabel `PORT`).

---

## Quickstart Lokal (Tanpa Docker)

### Prasyarat
- Rust toolchain (`cargo`) & Node.js 20+ (`npm`)
- Koneksi PostgreSQL (Neon atau lokal) dan Redis (Upstash atau lokal)

### Langkah Menjalankan

```bash
# 1. Siapkan environment
cp .env.example .env    # isi DATABASE_URL dan REDIS_URL

# 2. Migrasi & seed (cukup sekali)
cd backend
cargo run --bin migrate
cargo run --bin seed

# 3. Jalankan backend (terminal 1)
cargo run --bin aco-backend

# 4. Jalankan frontend (terminal 2)
cd ../frontend
npm install
npm run dev
```

Akses aplikasi di `http://localhost:5173/` (API backend di `http://127.0.0.1:8080`, health check `/readyz`).

> **Akun demo default:** `admin@untungsampai.id` / `demo123` (kode tenant `LP-DEFAULT`, maks. 3 akun/tenant). Anda juga dapat mendaftar tenant baru langsung dari halaman `/register`.

---

## Environment Variables

| Variabel | Wajib | Default | Keterangan |
|---|---|---|---|
| `DATABASE_URL` | Ya | — | Connection string PostgreSQL |
| `REDIS_URL` | Ya | `redis://localhost:6379` | Connection string Redis (`rediss://` untuk Upstash) |
| `APP_SECRET` | Ya (prod) | `dev-only-change-me` | Secret penandatanganan sesi & token HITL |
| `PORT` / `BIND_ADDR` | Tidak | `8080` / `0.0.0.0:8080` | Port binding HTTP server |
| `STATIC_DIR` | Tidak | `./static` | Direktori build SPA React untuk mode 1 container |
| `BMKG_LIVE` | Tidak | `false` (`true` di Docker) | Aktifkan prakiraan cuaca & gempa BMKG live |
| `WEATHER_LIVE` | Tidak | `false` (`true` di Docker) | Aktifkan Open-Meteo Marine + Wind live |
| `DEMO_MODE` | Tidak | `false` | Membuka endpoint `/api/demo/*` (stress test) |
| `CORS_ALLOWED_ORIGINS` | Tidak | `http://localhost:5173` | Origin SPA saat FE/BE dipisah |
| `LLM_API_KEY`, `LLM_BASE_URL`, `LLM_MODEL` | Tidak | — | Opsional; fallback rule-based aktif bila kosong |
| `MIDTRANS_SERVER_KEY` | Tidak | — | Opsional; simulasi pembayaran berlabel aktif bila kosong |
| `WA_ACCESS_TOKEN`, `WA_PHONE_NUMBER_ID`, `WA_APP_SECRET` | Tidak | — | Opsional; simulator in-app aktif bila kosong |

---

## Pengujian & Verifikasi

```bash
# Backend
cd backend
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend
cd ../frontend
npm run lint
npm run build
```

Hasil verifikasi terakhir:
- **Backend:** `cargo clippy --all-targets -- -D warnings` bersih · **`110 passed; 0 failed`** (`8` tes integrasi live di `tests/flow.rs`).
- **Frontend:** `tsc --noEmit` bersih · `vite build` sukses (`1737` modul).
- **Live Data Refresh (`POST /api/prices/refresh`):** **`5,80 dtk`** · **`38/38` provinsi** · **`1.186` baris harga live** (`1.058` Bapanas + `128` PIHPS).

---

## Struktur Proyek

```text
.
├── Dockerfile                  # Build 1 container (Frontend SPA + Rust API)
├── .dockerignore
├── docker-compose.yml          # Postgres & Redis lokal (opsional)
├── PRD.md                      # Product Requirements Document v3.0
├── design.md                   # Sistem desain Architectural Bento Dark UI
├── docs/
│   ├── api-research.md         # Dokumentasi riset API Bapanas & PIHPS
│   └── ATTRIBUTION.md          # Atribusi sumber data publik & lisensi
├── backend/
│   ├── migrations/             # 0001_init.sql .. 0011_expand_catalog.sql
│   ├── seeds/                  # hubs.json (42 hub), commodities.json (33 komoditas)
│   ├── src/
│   │   ├── agent/              # State machine, guardrail P1–P11, geo, watchdog, rescue
│   │   ├── domain/             # Kalkulasi deterministik (Q10, margin, buyer, salvage)
│   │   ├── providers/          # bmkg.rs, weather.rs, price/{bapanas,pihps,resolver}.rs
│   │   ├── routes/             # REST, SSE, auth multi-tenant, static SPA fallback
│   │   └── bin/                # migrate, seed, prewarm, import_prices, reset_operational
│   └── tests/flow.rs           # Tes integrasi alur penuh
└── frontend/
    ├── public/                 # favicon.svg, site.webmanifest
    └── src/
        ├── api/                # client.ts, queries.ts, bmkg.ts, agent.ts
        ├── components/         # BrandIcon, BentoGrid, LintasTopNav, LintasSelect, RouteWeatherMap
        ├── pages/              # Landing, Login, Register, Dashboard, WeatherWatch, Allocation, Departure, Invoice
        └── stores/             # Zustand (auth, routePlan, cart)
```

---

## Dokumentasi & Atribusi

- **[PRD.md](PRD.md)** — Spesifikasi produk, arsitektur agen, state machine, DDL, dan guardrail.
- **[docs/api-research.md](docs/api-research.md)** — Catatan teknis endpoint Bapanas & PIHPS Bank Indonesia.
- **[docs/ATTRIBUTION.md](docs/ATTRIBUTION.md)** — Kredit resmi untuk BMKG, Bapanas, Bank Indonesia (PIHPS), Open-Meteo, dan Natural Earth.

> Data pengiriman, armada, pembeli, dan pembayaran sandbox bersifat sintetis untuk keperluan kompetisi.
