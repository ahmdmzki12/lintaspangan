# PRD — Lintas Pangan (Nusantara Agri-ColdChain Arbitrage Orchestrator)

**Kompetisi:** Tech League 2026 — GDGoC IPB University (Cabang Software Development)
**Tema:** *Agentic Era: Human-AI Collaboration in the Digital Economy*
**Versi:** 3.0 (Multi-Tenant, 38 Provinsi, Bapanas+PIHPS Terpadu, Single-Container Deploy) · **Status:** Siap demo & deploy
**Stack terkunci:** React 18 + Vite (TypeScript SPA) · Tailwind CSS · Rust (Axum + Tokio + SQLx) · PostgreSQL (Neon) · Redis (Upstash) · Docker (1 Container)

**Nama produk resmi:** **Lintas Pangan** (sebelumnya memakai nama kerja *Agri-ColdChain Orchestrator (ACO)* / *UntungSampai*).

**Riwayat perubahan v3.0:**
- Branding resmi diseragamkan ke **Lintas Pangan** (dengan *Architectural Bento Grid* dark UI).
- Cakupan diperluas menjadi **38/38 provinsi Indonesia (`42` hub)** dengan kode `adm4` BMKG terverifikasi dan **33 komoditas** dalam **7 kategori** (`PERIKANAN`, `HORTIKULTURA`, `DAGING`, `TELUR`, `SUSU`, `PANGAN_POKOK`, `SEMBAKO`).
- Integrasi harga menjadi satu kesatuan: **Panel Harga Bapanas** (utama harian) + **PIHPS Bank Indonesia `GetGridData1`** (penutup celah otomatis per provinsi) dengan upsert batch `UNNEST`.
- Integrasi cuaca live: **BMKG open data** (`forecast` + `quake`) + **Open-Meteo Marine & Forecast** paralel (`wave_height` + `wind_speed_10m`).
- **Shared Multi-Tenant Workspace** (migrasi `0010`–`0011`): 1 organisasi/koperasi berbagi 1 database operasional hingga **3 akun operator** dengan isolasi `tenant_id`.
- Packaging produksi **1 container Dockerfile** (build React SPA + Rust/Axum + `ServeDir` fallback + `HEALTHCHECK` + non-root user).

---

## 1. Product Overview & Problem Statement

### 1.1 Konteks
Indonesia memiliki ±17.000 pulau; komoditas segar (cabai, bawang, ikan, daging, susu) berpindah lintas pulau lewat kapal, truk berpendingin, dan pelabuhan transit. Dua keputusan paling mahal di rantai ini diambil manual lewat WhatsApp dan telepon:

1. **Sebelum kirim:** *ke kota mana* stok sebaiknya dijual? Harga antar-kota bisa selisih 20–60% per hari, tetapi ongkos, susut bobot, dan kapasitas pembeli grosir ikut menentukan untung bersih.
2. **Saat di jalan:** gelombang tinggi atau penutupan pelabuhan menunda kiriman melewati masa simpan; keputusan penyelamatan lambat dan tanpa hitungan jelas.

### 1.2 Problem Statement
Admin koperasi/pengepul tidak punya sistem yang (a) membandingkan *net margin* antar-kota secara presisi, (b) mengunci pengiriman dan DP dalam satu langkah, (c) mengawasi pengiriman aktif terhadap cuaca, dan (d) menyiapkan penyelamatan (reroute, pembeli darurat, re-kontrak) dalam hitungan menit.

### 1.3 Value Proposition
**Satu platform, satu siklus hidup muatan:** agen otonom *memilih tujuan terbaik* (Mode 1), lalu *mengawal sampai tiba* (Mode 2). Manusia hanya meninjau dan menyetujui. Semua angka uang, susut, dan shelf-life dihitung fungsi Rust deterministik; LLM hanya merencanakan dan menarasikan.

### 1.4 Dua Mode Operasional
| | **Mode 1 — Pre-Dispatch Market Arbitrage** | **Mode 2 — In-Transit Disruption Rescue** |
|---|---|---|
| Enum | `PRE_DISPATCH` | `IN_TRANSIT_RESCUE` |
| Entitas utama | `allocation` (stok siap kirim) | `shipment` aktif |
| Pemicu | Admin input stok → "Analisis Alokasi" | Watchdog terjadwal / "Trigger Agent Scan Now" / Stress-Test Injector |
| Data eksternal | Harga pangan regional, OSRM Distance Matrix | Open-Meteo Marine, BMKG, OSRM Route |
| Keluaran | 3 kota tujuan terbaik + margin bersih | Skenario salvage vs dibiarkan |
| Persetujuan | **Approve & Kunci Pengiriman** | **Approve Reroute & Re-Contract** |
| Aksi pasca-approve | Buat `shipment`, kontrak v1, DP Midtrans, WhatsApp | Ubah rute, kontrak v2, tagihan escrow baru, notifikasi pembeli baru |

### 1.5 Transisi Mulus Mode 1 → Mode 2
```
[Input stok] → allocation(DRAFT) → Agen Mode 1 → 3 kandidat → HITL "Approve & Kunci"
   → (satu transaksi DB) membuat shipment(IN_TRANSIT/PLANNED) + contract v1 + transaction(DP)
   → shipment didaftarkan ke Watchdog (Redis ZSET watch:due) → tampil di tab "Pantauan Armada & Krisis"
   → Watchdog memanggil Mode 2 bila risiko ≥ ambang → ... → SETTLED / DELIVERED
```
`allocations.id` tetap tertaut ke `shipments.allocation_id` sehingga audit lengkap: *mengapa kota ini dipilih* (Mode 1) dan *apa yang terjadi di jalan* (Mode 2). Semua event berbagi `correlation_id = allocation_id`.

### 1.6 Metrik Keberhasilan (terukur)
| Metrik | Target |
|---|---|
| Waktu input stok → 3 rekomendasi siap disetujui (Mode 1) | ≤ 45 detik p95 |
| Waktu deteksi gangguan → proposal salvage siap (Mode 2) | ≤ 90 detik p95 |
| Akurasi hitungan margin/shelf-life vs *golden test* | 100% (selisih ≤ Rp 0,01) |
| Peningkatan margin rekomendasi #1 vs "kirim ke kota asal tradisional" pada skenario simulasi | ≥ 15% |
| Nilai muatan terselamatkan pada skenario badai simulasi | ≥ 70% |
| Aksi finansial tanpa persetujuan manusia | 0 |
| Ketersediaan demo saat API harga/cuaca lambat | 100% (fallback cache Redis) |
| Latensi event SSE worker → klien | ≤ 500 ms p95 |
| Waktu *Reset Demo State* | ≤ 3 detik |

### 1.7 Non-Goals
Integrasi ERP korporat nyata, pembayaran produksi (di luar Midtrans Sandbox), GPS perangkat keras IoT, dan aplikasi mobile native. *(Catatan: multi-tenant bersama hingga 3 akun/tenant **telah diimplementasikan** pada v3.0.)*

---

## 2. User Personas & End-to-End App Flow

### 2.1 Persona Tunggal
**Bu Ratna (42), Admin Operasional Koperasi, Brebes/Makassar/Bitung.** Mengelola stok dan 6–15 pengiriman aktif per hari; memakai WhatsApp sepanjang hari; nyaman dengan peta dan tabel sederhana; tidak nyaman dengan istilah teknis AI. Kebutuhan: tahu *dijual ke mana supaya untung paling besar*, *berapa untung bersihnya*, dan *apa yang harus dilakukan bila di jalan bermasalah*.

### 2.2 Alur Mode 1 — Alokasi Kiriman Baru
```
1. INPUT      Tab "Alokasi Kiriman Baru": komoditas, volume (kg), kota asal, biaya pokok/kg,
              batas waktu berangkat, moda (truk reefer / kapal reefer).
2. ANALISIS   POST /api/allocations/analyze → run PRE_DISPATCH (state DECOMPOSING).
3. HARGA      Tool fetch_regional_commodity_prices: harga hari ini di 8–10 kota (cache + fallback).
4. JARAK      Tool get_distance_matrix (OSRM table) + tabel jalur laut → jarak, durasi, biaya.
5. HITUNG     Rust: shrinkage, shelf-life saat tiba, net margin per kota (calculate_net_arbitrage_margin).
6. PEMBELI    Tool rank_wholesale_buyers: kecocokan kapasitas/kebutuhan pembeli grosir per kota.
7. POLICY     POLICY_CHECK: guardrail (kapasitas, shelf-life tiba, anomali harga, nilai maksimum).
8. HITL       AWAITING_HUMAN_APPROVAL: 3 kota terbaik + rincian margin (web + WhatsApp).
9. KUNCI      Approve & Kunci Pengiriman → shipment aktif, kontrak v1, DP Midtrans, WhatsApp.
```

### 2.3 Alur Mode 2 — Pantauan Armada & Krisis
```
1. PANTAU     Watchdog (tokio interval + ZSET watch:due) memindai shipment aktif.
2. DETEKSI    Open-Meteo Marine + BMKG di titik-titik rute → skor risiko & ETA baru.
3. PENALARAN  Bila sisa shelf-life saat tiba < ambang → DECOMPOSING (LLM merencanakan sub-task).
4. TOOL CALL  Cari hub transit terdekat, OSRM rute darat, pembeli darurat/cold storage.
5. HITUNG     Rust: loss_if_idle vs salvage_value → simulate_options.
6. POLICY     Guardrail.
7. HITL       Kartu eskalasi krisis (beku): Approve Reroute & Re-Contract / Adjust / Reject.
8. EKSEKUSI   Ubah garis rute, kontrak v2, escrow baru/penyesuaian, notifikasi pembeli baru.
9. SETTLED    Webhook Midtrans → SETTLED; audit trail lengkap.
```

### 2.4 Alur Alternatif
- **Adjust:** pengguna mengubah volume/harga/pembeli/kota → agen kembali ke `TOOL_CALLING` → hitung ulang → approval baru.
- **Reject:** run ditutup `REJECTED` (Mode 1: allocation kembali `DRAFT`; Mode 2: shipment tetap rute lama, ditandai `AT_RISK` dengan alasan).
- **Timeout approval:** `EXPIRED` setelah 30 menit (Mode 1: 60 menit); notifikasi eskalasi.
- **Mode 1 kedaluwarsa harga:** bila harga berumur > 6 jam saat approve, UI meminta *refresh harga* sebelum kunci.

---

## 3. Core Features, UI & Map Visualization

### 3.1 Modul Fitur
| Kode | Modul | Rincian |
|---|---|---|
| F1 | **Peta Interaktif Indonesia** | MapLibre GL JS, tile CartoDB Basemaps. `maxBounds` `[[94.5,-11.5],[141.5,6.5]]`, `minZoom:4`, `maxZoom:12`. |
| F2 | **Tab "Alokasi Kiriman Baru"** | Form stok, hasil analisis, 3 rekomendasi, tombol **Approve & Kunci Pengiriman**. |
| F3 | **Tab "Pantauan Armada & Krisis"** | Daftar shipment aktif (risiko, sisa shelf-life, ETA), kartu eskalasi krisis, tombol **Approve Reroute & Re-Contract**. |
| F4 | **Live Agent Execution Trace** | Panel SSE real-time: transisi state, tool call, ringkasan reasoning; badge mode. |
| F5 | **Panel Harga Pasar Regional** | Tabel/sparkline harga per kota, label sumber (LIVE/CACHE/SNAPSHOT/SIMULASI) dan umur data. |
| F6 | **Notifikasi & Persetujuan WhatsApp** | Ringkasan + tautan persetujuan bertoken sekali pakai; mode mock + WhatsApp Simulator. |
| F7 | **Kontrak & Pembayaran** | Draf kontrak berversi (v1, v2…) + Midtrans payment link DP/escrow. |
| F8 | **Audit Trail** | Riwayat run, tool log, keputusan manusia, versi kontrak. |

### 3.2 Layout
Dua kolom: **peta (≈65%)** + **panel aksi (≈35%)** dengan dua tab utama. Di bawah panel: Agent Trace (collapsible). Di mobile: peta penuh + bottom sheet. Bahasa antarmuka: Indonesia lapangan ("Untung Bersih", "Susut Bobot", "Sisa Umur Simpan", "Kunci Pengiriman").

### 3.3 Visualisasi Peta — Mode 1 (Alokasi)
- **Marker asal** (ikon gudang) dan **lingkaran harga per kota** (`circle` layer; radius ∝ volume pembeli, warna *diverging* terhadap harga asal; label "Rp 62.500/kg").
- **Busur perbandingan margin** (great-circle `line` layer, `line-width` ∝ net margin, `line-color` gradien merah→hijau). Label di titik tengah: "Untung Rp 41,2 jt".
- **Top-3** diberi badge peringkat ①②③ dan kartu pop-up ringkas; kota non-top ditampilkan redup (opacity 0,35).
- **Hover** pada kota: tooltip rincian (harga, jarak, durasi, susut, ongkos, untung bersih).
- **Setelah Approve:** busur terpilih menjadi *rute aktif* (garis solid beranimasi `line-dasharray`), marker armada muncul di asal; tab pindah otomatis ke "Pantauan Armada & Krisis" dengan *fly-to* ke shipment baru.

### 3.4 Visualisasi Peta — Mode 2 (Krisis)
- Layer **zona cuaca** (heat-circle gelombang dari Open-Meteo/BMKG/override); marker armada dengan **cincin risiko** (hijau/kuning/merah).
- **Kartu eskalasi krisis** muncul di panel (dan pop-up di peta): sisa umur simpan saat tiba, *Kerugian jika dibiarkan*, opsi salvage.
- Preview opsi: rute lama (abu-abu putus-putus), rute alih (biru solid), hub transit (marker bulat), pembeli darurat (marker bintang).
- Setelah Approve: rute lama digeser ke riwayat, rute baru solid; animasi marker mengikuti rute baru.

### 3.5 Demo Controls (wajib)
1. **"Trigger Agent Scan Now"** — memicu pemindaian Watchdog segera (Mode 2) untuk semua/sebagian shipment.
2. **"Analisis Alokasi"** — memicu Mode 1 dari form (termasuk preset).
3. **Stress-Test Injector (diperbarui, mencakup kedua mode)** — tab di panel demo:

| Skenario | Mode yang diuji | Parameter | Efek (override Redis) |
|---|---|---|---|
| `PRICE_SPIKE` | Mode 1 | komoditas, kota, `delta_pct` (mis. +45%) | `demo:override:price:{commodity}:{hub}` → harga kota naik; peringkat berubah |
| `PRICE_CRASH` | Mode 1 | komoditas, kota, `delta_pct` (−40%) | Kota favorit jatuh dari top-3 |
| `STORM` | Mode 2 | shipment, `wave_height_m`, `wind_speed_kn` | Override cuaca di titik rute |
| `DELAY` | Mode 2 | shipment, `extra_delay_h` | ETA mundur, shelf-life tergerus |
| `HUB_CLOSED` | Keduanya | `hub_code` | Hub dikeluarkan dari kandidat/rute |
| `API_LATENCY` | Keduanya | `service`, `latency_ms` | Menyimulasikan lambat/mati → fallback cache terlihat |

   Setiap override ditandai badge **SIMULASI** di UI dan log. Opsi `auto_scan=true` langsung memicu run terkait.
4. **Mode offline-cache** — paksa semua tool memakai cache/snapshot.
5. **"Reset Demo State"** — satu klik: hentikan run aktif, `TRUNCATE` tabel transaksional, hapus key Redis `demo:*`/`run:*`/`lock:*`/`watch:*`, seed ulang.
6. **Preset skenario (4):**
   - *P1 Cabai rawit 2 ton, Brebes* → Mode 1 (lalu Mode 2 pada shipment hasilnya).
   - *P2 Cakalang 5 ton, Bitung* → Mode 1 + `STORM` di Laut Sulawesi/Makassar.
   - *P3 Sayur dataran tinggi, Batu/Malang → Banjarmasin* → `PRICE_SPIKE` di kota tujuan.
   - *P4 Susu segar Bandung → Pontianak* → `DELAY` + `HUB_CLOSED`.

---

## 4. System Architecture & Rust Agent State Machine

### 4.1 Diagram Arsitektur
```mermaid
flowchart LR
  subgraph Client
    SPA[Vite React SPA\nMapLibre · TanStack Query · Zustand\nTab: Alokasi | Pantauan]
    WA[WhatsApp User]
  end
  subgraph Backend[Rust Backend]
    API[Axum Server\nREST + SSE + Webhooks]
    W[Tokio Worker\nAgent Orchestrator\nMode 1 + Mode 2]
    WD[Watchdog Scheduler]
  end
  PG[(PostgreSQL)]
  R[(Redis\nCache · Lock · Pub/Sub · ZSET)]
  LLM[LLM API]
  EXT[Harga Pangan Bapanas/PIHPS · Open-Meteo · BMKG\nOSRM · Midtrans Sandbox · WhatsApp]

  SPA -- REST --> API
  SPA <-- SSE --> API
  WA <-- Webhook --> API
  API --> PG
  API <--> R
  WD --> W
  W --> PG
  W <--> R
  W -- plan/narasi --> LLM
  W -- tool calls --> EXT
  W -- PUBLISH events --> R
  R -- SUBSCRIBE --> API
```

### 4.2 Pola Konkurensi
- **Satu proses, tiga peran:** `api` (Axum), `worker` (consumer queue run), `watchdog` (scheduler). Semua `tokio::spawn`, dapat dipisah proses kelak.
- **Antrean run:** `mpsc` internal + `run_queue` Redis list untuk ketahanan restart.
- **Watchdog:** `ZSET watch:due` (skor = epoch next_scan). Interval adaptif: risiko hijau 10 mnt, kuning 5 mnt, merah 2 mnt; `ZPOPMIN` atomik per shipment.
- **Kunci:** Mode 2 → `lock:agent:shipment:{id}`; Mode 1 → `lock:agent:allocation:{id}` (`SET NX PX`, heartbeat).
- **SSE fan-out:** worker `PUBLISH agent:events:{run_id}` + `agent:events:all`; Axum SSE `Stream` dari subscriber Redis; event dipersist di `agent_events` (replay `Last-Event-ID`).
- **Pembagian tugas:** **LLM** = dekomposisi sub-task + narasi rekomendasi. **Rust deterministik** = semua angka (harga efektif, susut, shelf-life, ongkos, margin), ranking, policy, transisi state.

### 4.3 State Machine (Rust) dengan `arbitrage_mode`
```rust
use serde::{Serialize, Deserialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[sqlx(type_name = "arbitrage_mode", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum ArbitrageMode { PreDispatch, InTransitRescue }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[sqlx(type_name = "agent_state", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum AgentState {
    Idle, Monitoring, Decomposing, ToolCalling, PolicyCheck,
    AwaitingHumanApproval, ExecutingAction, Settled,
    Rejected, Expired, Failed,
}

impl AgentState {
    pub fn can_transition(self, to: AgentState, mode: ArbitrageMode) -> bool {
        use AgentState::*; use ArbitrageMode::*;
        match (mode, self, to) {
            // entri per mode
            (PreDispatch,     Idle, Decomposing) => true,     // user klik "Analisis Alokasi"
            (InTransitRescue, Idle, Monitoring)  => true,     // watchdog / manual scan
            (InTransitRescue, Monitoring, Idle)  => true,     // tidak ada gangguan
            (InTransitRescue, Monitoring, Decomposing) => true,
            // umum
            (_, Decomposing, ToolCalling) | (_, ToolCalling, ToolCalling)
          | (_, ToolCalling, Decomposing) | (_, ToolCalling, PolicyCheck)
          | (_, PolicyCheck, ToolCalling) | (_, PolicyCheck, AwaitingHumanApproval)
          | (_, AwaitingHumanApproval, ExecutingAction)
          | (_, AwaitingHumanApproval, ToolCalling)          // Adjust
          | (_, AwaitingHumanApproval, Rejected)
          | (_, AwaitingHumanApproval, Expired)
          | (_, ExecutingAction, Settled) => true,
            (_, _, Failed) => true,
            _ => false,
        }
    }
}

pub struct RunContext {
    pub run_id: Uuid,
    pub mode: ArbitrageMode,
    pub state: AgentState,
    pub allocation_id: Option<Uuid>,   // wajib untuk PreDispatch
    pub shipment_id: Option<Uuid>,     // wajib untuk InTransitRescue; diisi setelah kunci pada PreDispatch
    pub plan: Vec<SubTask>,
    pub evidence: Evidence,
}
```
**Aturan keras:**
1. `ExecutingAction` hanya dicapai dari handler approval yang mengubah `approvals.status` `PENDING→APPROVED` dalam satu transaksi (§9.2).
2. Tool `requires_approval=true` hanya dapat dijalankan di `ExecutingAction`.
3. Mode ditetapkan saat pembuatan run dan **tidak berubah**; satu shipment hasil Mode 1 memulai run baru bermode `InTransitRescue` bila perlu.
4. Mode 1 tidak boleh memanggil tool cuaca; Mode 2 tidak boleh memanggil `fetch_regional_commodity_prices` kecuali opsi `SPOT_SALE` memerlukan harga pembanding (read-only).

### 4.4 Orkestrator (sketsa)
```rust
pub async fn drive(ctx: &mut RunContext, deps: &Deps) -> Result<(), AgentError> {
    loop {
        match (ctx.mode, ctx.state) {
            (ArbitrageMode::InTransitRescue, AgentState::Monitoring) => step_monitor_weather(ctx, deps).await?,
            (_, AgentState::Decomposing)  => step_decompose(ctx, deps).await?,   // LLM → plan JSON (divalidasi serde)
            (ArbitrageMode::PreDispatch,     AgentState::ToolCalling) => step_tools_allocation(ctx, deps).await?,
            (ArbitrageMode::InTransitRescue, AgentState::ToolCalling) => step_tools_rescue(ctx, deps).await?,
            (_, AgentState::PolicyCheck)  => step_policy(ctx, deps).await?,
            (_, AgentState::AwaitingHumanApproval) => { persist_and_notify(ctx, deps).await?; return Ok(()); } // PAUSE
            (ArbitrageMode::PreDispatch,     AgentState::ExecutingAction) => step_lock_shipment(ctx, deps).await?,
            (ArbitrageMode::InTransitRescue, AgentState::ExecutingAction) => step_reroute_recontract(ctx, deps).await?,
            (_, AgentState::Settled | AgentState::Rejected | AgentState::Expired | AgentState::Failed | AgentState::Idle) => return Ok(()),
            _ => return Err(AgentError::InvalidStateForMode),
        }
    }
}
```
Run dilanjutkan setelah approval oleh worker (`enqueue(run_id)`), bukan oleh request HTTP.

### 4.5 Model Deterministik (Rust, tanpa LLM; `rust_decimal`, bukan `f64`)

**Notasi:** `Q` = volume berangkat (kg), `c0` = biaya pokok/kg (input admin), `P_h` = harga hari ini di kota *h* (per kg), `d` = durasi tempuh total (jam).

**1) Susut bobot (shrinkage):**
```
qty_arrive = Q × (1 − shrink_rate_per_h × d)       // shrink_rate_per_h dari tabel commodities (laju linear, dibatasi ≥ 0)
shrinkage_kg = Q − qty_arrive
```

**2) Peluruhan shelf-life (Q10 disederhanakan):**
```
remaining_h = shelf_life_ref_h − Σ_i Δt_i × Q10^((T_i − T_ref)/10)
quality_factor = clamp((remaining_h) / q_full_h, 0, 1)    // q_full_h: ambang mutu penuh per komoditas
```
`T_i` = suhu muatan di segmen *i* (reefer → `target_temp_c`; non-reefer → suhu ambient rata-rata).

**3) Biaya transport:**
```
transport_cost = Σ_legs ( land_km × vehicle.cost_per_km  +  sea_nm × sea_rate_per_kg_nm × Q  +  port_fee )
```
OSRM hanya merutekan **darat**; segmen antar-pulau memakai tabel `sea_lanes` (jarak/durasi/tarif sintetis berbasis jarak lingkaran-besar × 1,25 dan kecepatan kapal rata-rata). Rute gabungan: `LAND → SEA → LAND` per kandidat (diberi label `leg_kind`).

**4) Pencocokan pembeli (per kota):** greedy alokasi `qty_arrive` ke pembeli terurut skor `match_score` (§5, tool `rank_wholesale_buyers`) sampai kapasitas habis; `sellable_kg = Σ alloc_i`.

**5) Net margin per kota (Mode 1):**
```
revenue      = Σ_i alloc_i × P_h × buyer_i.price_factor × quality_factor
cogs         = Q × c0
handling     = Q × handling_per_kg + port/unloading fee
escrow_fee   = revenue × escrow_fee_rate
net_margin   = revenue − cogs − transport_cost − handling − escrow_fee
margin_pct   = net_margin / cogs
shrinkage_cost_idr (informatif, tidak dikurangi lagi) = shrinkage_kg × P_h × avg_price_factor
```
Catatan: susut **sudah tercermin** pada `qty_arrive` (mengurangi `revenue`), sehingga `shrinkage_cost_idr` hanya ditampilkan sebagai komponen penjelas agar tidak terjadi *double counting*. Volume yang tak terserap pembeli (`unsold_kg`) tidak dihitung pendapatan dan ditampilkan sebagai peringatan.

**6) Mode 2 — kerugian vs salvage:**
```
expected_revenue_original = contract_v_current.revenue_idr
value_if_idle     = expected_revenue_original × quality_factor(remaining_on_original_eta)   // 0 bila ≤ 0
loss_if_idle      = expected_revenue_original − value_if_idle                                // "Total Kerugian Jika Dibiarkan Busuk"
salvage_value     = spot_revenue − reroute_cost − handling − escrow_fee                      // "Harga Jual Cepat − Biaya Reroute"
salvage_gain      = salvage_value − value_if_idle
loss_after_salvage= expected_revenue_original − salvage_value
```
Opsi direkomendasikan = `salvage_gain` terbesar yang lulus policy. Seluruh fungsi murni + *golden tests* (`#[cfg(test)]`).

---

## 5. AI Agent Tool Calling Specifications

### 5.1 Konvensi
- Setiap tool: nama, JSON Schema input/output, struct Rust (`Serialize/Deserialize/TS`), timeout, kebijakan cache, flag `requires_approval`, dan mode yang diizinkan.
- Dispatcher memvalidasi argumen dari LLM (serde + rentang) sebelum eksekusi; tidak valid → error terstruktur ke LLM (maks 2 retry) lalu `Failed`.
- Setiap panggilan dicatat di `tool_calls` dan dipancarkan sebagai event SSE (`tool.started`/`tool.finished`).

### 5.2 Daftar Tool

| # | Tool | Mode | Sumber | requires_approval | Timeout | Cache TTL (fresh / stale) |
|---|---|---|---|---|---|---|
| T1 | `fetch_regional_commodity_prices` **(baru)** | 1 (read-only di 2) | Bapanas/PIHPS + snapshot | tidak | 5 s | 6 jam / 72 jam |
| T2 | `get_distance_matrix` | 1 | OSRM `/table` + `sea_lanes` | tidak | 6 s | 6 jam / 48 jam |
| T3 | `calculate_net_arbitrage_margin` **(baru)** | 1 | Rust | tidak | — | — |
| T4 | `rank_wholesale_buyers` **(baru)** | 1 | PostgreSQL + Rust | tidak | — | — |
| T5 | `get_marine_weather` | 2 | Open-Meteo Marine/Weather | tidak | 4 s | 10 mnt / 6 jam |
| T6 | `get_bmkg_warning` | 2 | BMKG Open Data | tidak | 4 s | 15 mnt / 6 jam |
| T7 | `compute_shelf_life` | 2 (dan 1 internal) | Rust | tidak | — | — |
| T8 | `get_alternative_route` | 2 | OSRM `/route` | tidak | 5 s | 30 mnt / 24 jam |
| T9 | `find_spot_buyers` | 2 | PostgreSQL + Rust | tidak | — | — |
| T10 | `simulate_options` (salvage) | 2 | Rust | tidak | — | — |
| T11 | `draft_contract` | 1 & 2 | Template Rust (+narasi LLM) | tidak | 8 s | — |
| T12 | `create_payment_link` | 1 & 2 | Midtrans Sandbox | **ya** | 6 s | — |
| T13 | `lock_shipment` | 1 | DB | **ya** | — | — |
| T14 | `update_route_and_recontract` | 2 | DB + Midtrans | **ya** | — | — |
| T15 | `send_whatsapp_summary` | 1 & 2 | WhatsApp Cloud/mock | tidak* | 5 s | — |

\* Notifikasi permintaan persetujuan bukan aksi finansial. Notifikasi *pasca*-aksi (ke pembeli baru) dikirim di dalam `ExecutingAction`.

### 5.3 Skema & Struct — Tool Baru (Mode 1)

**T1 `fetch_regional_commodity_prices`**
```json
{
  "name": "fetch_regional_commodity_prices",
  "description": "Ambil harga komoditas hari ini di kota-kota simpul logistik (Rp/kg).",
  "input_schema": {
    "type": "object",
    "properties": {
      "commodity_id": { "type": "integer", "minimum": 1 },
      "hub_codes": { "type": "array", "minItems": 1, "maxItems": 12,
                     "items": { "type": "string", "maxLength": 8 } },
      "price_date": { "type": "string", "format": "date" }
    },
    "required": ["commodity_id", "hub_codes"]
  }
}
```
```rust
#[derive(Deserialize, TS)] pub struct FetchPricesArgs {
    pub commodity_id: i16, pub hub_codes: Vec<String>, pub price_date: Option<NaiveDate> }

#[derive(Serialize, TS)] pub enum PriceSource { Live, Cache, Snapshot, SyntheticRef, Override }

#[derive(Serialize, TS)] pub struct HubPrice {
    pub hub_code: String,
    #[ts(type = "string")] pub price_per_kg: Decimal,
    pub price_date: NaiveDate,
    pub source: PriceSource,
    pub age_seconds: i64,           // umur data
    pub is_anomaly: bool }          // di luar band ±40% dari harga acuan

#[derive(Serialize, TS)] pub struct FetchPricesResult { pub prices: Vec<HubPrice>, pub fetched_at: DateTime<Utc> }
```
*Implementasi:* trait `PriceProvider` dengan adapter berurutan: (1) `PihpsProvider`/`BapanasProvider` (format respons endpoint diverifikasi di Minggu 1 dan dibungkus *anti-corruption layer*), (2) `SnapshotProvider` (CSV harga harian hasil *pre-warm* disimpan di `regional_market_prices`), (3) `SyntheticRefProvider` (harga acuan komoditas × faktor kota seeded; dipakai untuk komoditas yang tidak tercakup API, mis. cakalang; selalu berlabel `SYNTHETIC_REF`). Pemetaan nama komoditas/kota API → internal ada di `commodity_price_mapping`. Override injector (`demo:override:price:*`) berprioritas tertinggi.
*Guardrail:* data lebih tua dari 72 jam → ditolak (diganti `SyntheticRef` + penanda keyakinan rendah); `is_anomaly=true` tidak dibuang tetapi ditandai dan memicu aturan policy P6 (§5.5).

**T2 `get_distance_matrix`**
```json
{
  "name": "get_distance_matrix",
  "input_schema": {
    "type": "object",
    "properties": {
      "origin_hub_code": { "type": "string" },
      "dest_hub_codes": { "type": "array", "minItems": 1, "maxItems": 12, "items": { "type": "string" } },
      "vehicle": { "type": "string", "enum": ["reefer_truck", "pickup_box", "reefer_ship"] }
    },
    "required": ["origin_hub_code", "dest_hub_codes", "vehicle"]
  }
}
```
```rust
#[derive(Serialize, TS)] pub enum LegKind { Land, Sea, LandSeaLand }
#[derive(Serialize, TS)] pub struct MatrixEntry {
    pub dest_hub_code: String, pub leg_kind: LegKind,
    #[ts(type = "string")] pub distance_km: Decimal,
    #[ts(type = "string")] pub duration_h: Decimal,
    #[ts(type = "string")] pub transport_cost_idr_per_kg: Decimal,
    pub feasible: bool, pub infeasible_reason: Option<String> }
#[derive(Serialize, TS)] pub struct DistanceMatrixResult { pub entries: Vec<MatrixEntry>, pub source: DataSource }
```
*Guardrail:* OSRM `NoRoute` pada segmen darat → entri `feasible=false` (tidak dikarang); `duration_h` > batas komoditas (`max_transit_h`) → `feasible=false`.

**T3 `calculate_net_arbitrage_margin`** (deterministik)
```json
{
  "name": "calculate_net_arbitrage_margin",
  "input_schema": {
    "type": "object",
    "properties": {
      "allocation_id": { "type": "string", "format": "uuid" },
      "candidates": { "type": "array", "minItems": 1, "maxItems": 12,
        "items": { "type": "object",
          "properties": { "hub_code": {"type":"string"} }, "required": ["hub_code"] } }
    },
    "required": ["allocation_id", "candidates"]
  }
}
```
```rust
#[derive(Serialize, TS)] pub struct CandidateMargin {
    pub hub_code: String,
    #[ts(type = "string")] pub price_per_kg: Decimal,
    #[ts(type = "string")] pub qty_arrive_kg: Decimal,
    #[ts(type = "string")] pub shrinkage_kg: Decimal,
    #[ts(type = "string")] pub shrinkage_cost_idr: Decimal,     // informatif
    #[ts(type = "string")] pub remaining_hours_on_arrival: Decimal,
    #[ts(type = "string")] pub quality_factor: Decimal,
    #[ts(type = "string")] pub revenue_idr: Decimal,
    #[ts(type = "string")] pub cogs_idr: Decimal,
    #[ts(type = "string")] pub transport_cost_idr: Decimal,
    #[ts(type = "string")] pub handling_cost_idr: Decimal,
    #[ts(type = "string")] pub escrow_fee_idr: Decimal,
    #[ts(type = "string")] pub net_margin_idr: Decimal,
    #[ts(type = "string")] pub margin_pct: Decimal,
    #[ts(type = "string")] pub unsold_kg: Decimal,
    pub rank: Option<u8>, pub policy_passed: bool, pub policy_notes: Vec<String> }
```
Tool membaca harga & matriks dari `evidence` run (bukan dari argumen LLM) sehingga LLM tidak dapat menyuntikkan angka.

**T4 `rank_wholesale_buyers`**
```json
{
  "name": "rank_wholesale_buyers",
  "input_schema": {
    "type": "object",
    "properties": {
      "allocation_id": { "type": "string", "format": "uuid" },
      "hub_codes": { "type": "array", "minItems": 1, "maxItems": 12, "items": { "type": "string" } },
      "per_hub_limit": { "type": "integer", "minimum": 1, "maximum": 8 }
    },
    "required": ["allocation_id", "hub_codes"]
  }
}
```
```rust
#[derive(Serialize, TS)] pub struct RankedBuyer {
    pub buyer_id: Uuid, pub name: String, pub hub_code: String,
    #[ts(type = "string")] pub max_qty_kg: Decimal,
    #[ts(type = "string")] pub price_factor: Decimal,
    #[ts(type = "string")] pub reliability_score: Decimal,
    pub has_cold_storage: bool, pub payment_terms_days: i16,
    #[ts(type = "string")] pub match_score: Decimal }   // 0.000–1.000
```
`match_score = 0,40·kapasitas_fit + 0,25·price_factor_norm + 0,20·reliability + 0,10·cold_storage_fit + 0,05·terms_fit`; `kapasitas_fit = min(1, max_qty / qty_arrive)`. Bobot di konfigurasi, diuji unit. Filter keras: `accepts_classes ∋ class`, `has_cold_storage` bila komoditas wajib dingin, `is_active`, `min_qty ≤ qty`.

### 5.4 Skema & Struct — Tool Mode 2 dan Aksi (ringkas, dipertahankan dari v1.0)

**T5 `get_marine_weather`** — input `points[1..12]` (`lat ∈ [-11.5,6.5]`, `lon ∈ [94.5,141.5]`), `hours_ahead ∈ [1,72]`; output `MarineWeatherPoint { lat, lon, wave_height_m_max, wind_speed_kn_max, source }`. Koordinat di luar bounding box Indonesia ditolak; `source=Override` berlabel SIMULASI.
**T6 `get_bmkg_warning`** — input `lat, lon, region_code?`; output `BmkgWarning { level: None|Waspada|Siaga|Awas, headline, valid_until }`.
**T7 `compute_shelf_life`** — input `shipment_id`, `additional_delay_hours ∈ [0,240]`, `ambient_temp_c`; output `ShelfLifeResult { remaining_hours_now, remaining_hours_on_eta, quality_factor_on_eta, is_critical }` (`is_critical` ditentukan Rust dari `critical_threshold_h`).
**T8 `get_alternative_route`** — input `from`, `to`, `vehicle`; output `RouteResult { distance_km, duration_h, est_cost_idr, geometry }`; `NoRoute` ⇒ opsi tak layak.
**T9 `find_spot_buyers`** — input `shipment_id`, `max_distance_km ∈ [10,800]`, `limit ∈ [1,10]`; output `BuyerCandidate`; filter komoditas, cold storage, kapasitas.
**T10 `simulate_options`** — fungsi murni; keluaran `OptionSim { option_id, kind: KeepCourse|ReroutePort|ReroadLand|SpotSale, qty_kg, revenue_idr, transport_cost_idr, handling_cost_idr, escrow_fee_idr, salvage_value_idr, value_if_idle_idr, salvage_gain_idr, remaining_hours_on_arrival, quality_factor, risk_label }` (2–5 opsi, urut `salvage_gain_idr desc`).
**T11 `draft_contract`** — input `{ subject: { allocation_candidate_id | option_id }, version }`; output `contract_md` dari template tetap; angka disisipkan dari struct, bukan teks LLM.
**T12 `create_payment_link`** (**requires_approval**) — input `{ approval_id, subject_id, amount_idr (DP), buyer_id, supersedes_order_id? }`; output `{ order_id, redirect_url, expires_at }`. *Guardrail:* `amount_idr` harus sama dengan `dp_amount` pada opsi/kandidat yang disetujui; `order_id` idempoten `ACO-{run_id}-{subject_id}-v{version}`.
**T13 `lock_shipment`** (**requires_approval, Mode 1**)
```rust
#[derive(Deserialize)] pub struct LockShipmentArgs { pub approval_id: Uuid, pub candidate_id: Uuid }
#[derive(Serialize, TS)] pub struct LockShipmentResult { pub shipment_id: Uuid, pub ref_code: String,
    pub route_geojson: serde_json::Value, #[ts(type="string")] pub eta: DateTime<Utc> }
```
Dalam satu transaksi: buat `shipments` (status `IN_TRANSIT`/`PLANNED`), isi `shipments.allocation_id`, ubah `allocations.status='LOCKED'`, buat `contracts` v1, daftarkan ke `watch:due`.
**T14 `update_route_and_recontract`** (**requires_approval, Mode 2**) — mengubah `shipments.current_route_id`, membuat `contracts` v(n+1) (`supersedes_id`), membatalkan order Midtrans lama yang belum dibayar atau membuat order penyesuaian bila DP lama sudah `SETTLEMENT` (selisih = DP baru − DP terbayar; refund dicatat sebagai `transactions.kind='ADJUSTMENT'` pada sandbox), lalu notifikasi pembeli baru.
**T15 `send_whatsapp_summary`** — input `{ approval_id, to_msisdn, summary_id }`; pesan ≤ 600 karakter + tautan `https://{host}/a/{signed_token}` (token sekali pakai, TTL = `approvals.expires_at`).

### 5.5 Guardrail Deterministik Global (POLICY_CHECK)
| ID | Aturan | Nilai default | Aksi bila gagal |
|---|---|---|---|
| P1 | Sisa umur simpan saat tiba | ≥ `min_arrival_shelf_h` komoditas | Kandidat/opsi dibuang |
| P2 | Kapasitas pembeli | `sellable_kg ≥ 60%` volume (Mode 1) | Dibuang atau ditandai "sebagian" bila ≥ 30% |
| P3 | Opsi lebih baik dari diam | `salvage_gain > 0` (Mode 2) | Dibuang |
| P4 | Batas nilai transaksi tanpa eskalasi | ≤ Rp 250.000.000 | Tandai "butuh persetujuan senior" |
| P5 | Rute layak | `feasible=true` (OSRM/`sea_lanes`) | Dibuang |
| P6 | Anomali harga | harga di luar ±40% harga acuan | Ditandai "harga tidak lazim"; wajib konfirmasi tambahan di UI; tidak boleh jadi satu-satunya dasar rekomendasi #1 tanpa konfirmasi |
| P7 | Umur data harga | ≤ 6 jam (fresh), ≤ 72 jam (stale) | Stale ⇒ keyakinan rendah; >72 jam ⇒ SyntheticRef |
| P8 | Konsentrasi | ≤ 80% volume ke satu pembeli | Pecah alokasi |
| P9 | Hub aktif | tidak berstatus `HUB_CLOSED` | Dibuang |
| P10 | Batas iterasi | ≤ 25 tool call, ≤ 3 replan | `Failed` + alert |
| P11 | Argumen LLM di luar skema | tolak | Retry ≤ 2 |

---

## 6. Database Schema (PostgreSQL DDL) & Redis Key Design

### 6.1 DDL
```sql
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

-- Simpul logistik & titik asal
CREATE TABLE hubs (
  id        SMALLSERIAL PRIMARY KEY,
  code      VARCHAR(8) NOT NULL UNIQUE,
  name      TEXT NOT NULL,
  city      TEXT NOT NULL,
  kind      TEXT NOT NULL CHECK (kind IN ('PELABUHAN','PASAR_INDUK','BANDARA_KARGO','SENTRA_PRODUKSI')),
  is_market BOOLEAN NOT NULL DEFAULT TRUE,          -- kandidat kota tujuan Mode 1 (8–10 hub)
  is_active BOOLEAN NOT NULL DEFAULT TRUE,          -- FALSE = ditutup (HUB_CLOSED)
  lat DOUBLE PRECISION NOT NULL CHECK (lat BETWEEN -11.5 AND 6.5),
  lon DOUBLE PRECISION NOT NULL CHECK (lon BETWEEN 94.5 AND 141.5),
  osm_ref   TEXT
);

-- Komoditas: harga acuan + laju susut/peluruhan
CREATE TABLE commodities (
  id                    SMALLSERIAL PRIMARY KEY,
  name                  TEXT NOT NULL UNIQUE,
  class                 commodity_class NOT NULL,
  requires_cold_chain   BOOLEAN NOT NULL,
  target_temp_c         NUMERIC(4,1) NOT NULL,
  ref_temp_c            NUMERIC(4,1) NOT NULL,
  shelf_life_ref_h      NUMERIC(7,2) NOT NULL,
  q10                   NUMERIC(4,2) NOT NULL,
  q_full_h              NUMERIC(7,2) NOT NULL,       -- ambang mutu penuh
  critical_threshold_h  NUMERIC(6,2) NOT NULL,
  min_arrival_shelf_h   NUMERIC(6,2) NOT NULL,
  max_transit_h         NUMERIC(6,2) NOT NULL,
  shrink_rate_per_h     NUMERIC(8,6) NOT NULL CHECK (shrink_rate_per_h >= 0),  -- fraksi bobot hilang / jam
  reference_price_per_kg NUMERIC(15,2) NOT NULL,     -- harga acuan nasional
  handling_per_kg       NUMERIC(15,2) NOT NULL DEFAULT 0
);

CREATE TABLE commodity_price_mapping (               -- pemetaan nama API ↔ internal
  commodity_id SMALLINT NOT NULL REFERENCES commodities(id),
  provider     TEXT NOT NULL,                        -- 'PIHPS','BAPANAS'
  provider_commodity_code TEXT NOT NULL,
  PRIMARY KEY (commodity_id, provider)
);
CREATE TABLE hub_price_mapping (
  hub_id SMALLINT NOT NULL REFERENCES hubs(id),
  provider TEXT NOT NULL, provider_region_code TEXT NOT NULL,
  PRIMARY KEY (hub_id, provider)
);

-- Snapshot harga harian lintas kota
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

-- Jalur laut (OSRM hanya darat)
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
  is_wholesale      BOOLEAN NOT NULL DEFAULT FALSE,   -- ikut Mode 1
  is_spot_buyer     BOOLEAN NOT NULL DEFAULT FALSE,   -- ikut Mode 2
  is_active         BOOLEAN NOT NULL DEFAULT TRUE,
  wa_msisdn         TEXT,
  is_synthetic      BOOLEAN NOT NULL DEFAULT TRUE
);
CREATE INDEX idx_buyers_hub ON buyers(hub_id);
CREATE INDEX idx_buyers_geo ON buyers USING gist (ll_to_earth(lat, lon));

-- Profil kapasitas/kebutuhan grosir per komoditas
CREATE TABLE buyer_commodity_profiles (
  buyer_id     UUID NOT NULL REFERENCES buyers(id) ON DELETE CASCADE,
  commodity_id SMALLINT NOT NULL REFERENCES commodities(id),
  min_qty_kg   NUMERIC(12,2) NOT NULL DEFAULT 0,
  max_qty_kg   NUMERIC(12,2) NOT NULL,
  price_factor NUMERIC(4,3) NOT NULL CHECK (price_factor BETWEEN 0.300 AND 1.500),
  payment_terms_days SMALLINT NOT NULL DEFAULT 0,
  PRIMARY KEY (buyer_id, commodity_id)
);

-- MODE 1: entitas alokasi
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

CREATE TABLE allocation_candidates (                 -- hasil analisis per kota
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

CREATE TABLE candidate_buyer_allocations (           -- pembagian volume ke pembeli grosir
  candidate_id UUID NOT NULL REFERENCES allocation_candidates(id) ON DELETE CASCADE,
  buyer_id     UUID NOT NULL REFERENCES buyers(id),
  alloc_kg     NUMERIC(12,2) NOT NULL,
  unit_price   NUMERIC(15,2) NOT NULL,
  match_score  NUMERIC(4,3) NOT NULL,
  PRIMARY KEY (candidate_id, buyer_id)
);

-- Shipment: hasil kunci Mode 1, objek pengawasan Mode 2
CREATE TABLE shipments (
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  ref_code        TEXT NOT NULL UNIQUE,
  allocation_id   UUID REFERENCES allocations(id),            -- NULL untuk shipment seed/manual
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
  correlation_id UUID,                                -- allocation_id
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

-- MODE 2: opsi salvage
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
  candidate_id UUID REFERENCES allocation_candidates(id),   -- kind=ALLOCATION
  option_id    UUID REFERENCES options(id),                 -- kind=RESCUE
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

CREATE TABLE contracts (                                   -- berversi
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
```
**Relasi kunci:** `allocations 1—n allocation_candidates`; `allocation_candidates 1—0..1 shipments` (kandidat terpilih); `allocations 1—0..1 shipments`; `agent_runs n—1 allocations` (Mode 1) / `n—1 shipments` (Mode 2); `approvals 1—1 agent_runs`; `shipments 1—n contracts` (versi); `buyers n—n commodities` via `buyer_commodity_profiles`; `regional_market_prices` ↔ `commodities`/`hubs`.

### 6.2 Strategi Seeding (data sintetis)
- **Hub:** 10 kota pasar (Makassar, Surabaya, Jakarta, Semarang, Denpasar, Banjarmasin, Balikpapan, Manado/Bitung, Medan, Ambon) + titik asal `SENTRA_PRODUKSI` (Brebes, Batu/Malang; Bitung dipakai ulang). Koordinat dari OpenStreetMap di `seeds/hubs.json` (+`osm_ref`).
- **Komoditas (8):** cabai rawit merah, bawang merah, sayur dataran tinggi, ikan cakalang, tuna segar, udang vaname, daging sapi segar, susu segar — lengkap dengan parameter susut/peluruhan.
- **Pembeli sintetis (45):** `gen_buyers.rs` dengan `ChaCha8Rng::seed_from_u64(2026)`; 3–6 per hub; ±70% bertanda `is_wholesale`, ±40% `is_spot_buyer`; profil kapasitas per komoditas di `buyer_commodity_profiles`. `is_synthetic=TRUE`.
- **Harga:** *pre-warm* mengambil harga nyata (bila tersedia) ke `regional_market_prices`; seed cadangan `SYNTHETIC_REF` = `reference_price_per_kg × faktor_kota` (faktor seeded 0,85–1,25) untuk 14 hari terakhir.
- **`sea_lanes`:** matriks sintetis antar-hub berbasis jarak lingkaran-besar × 1,25.
- **Armada & shipment seed (6)** tersebar, sebagian sudah aktif untuk demo Mode 2 langsung.
- Seeding idempotent (`ON CONFLICT DO NOTHING`), dijalankan `cargo run --bin seed` dan *Reset Demo State*. Footer UI: "Data pengiriman, armada, dan pembeli adalah data sintetis untuk kompetisi."

### 6.3 Redis Key Design
| Key | Tipe | TTL | Fungsi |
|---|---|---|---|
| `cache:price:{commodity_id}:{date}:{hub_code}` | String (JSON) | **6 jam** | Harga segar per kota |
| `cache:price:{commodity_id}:{date}:{hub_code}:stale` | String | **72 jam** | Salinan cadangan harga |
| `price:snap:{date}:{commodity_id}` | Hash (hub→price JSON) | 72 jam | Snapshot harian lintas kota (satu `HGETALL`) |
| `price:lastgood:{commodity_id}:{hub_code}` | String | 14 hari | Harga terakhir valid (pegangan terakhir) |
| `lock:price-refresh:{commodity_id}` | String | 30 dtk | Cegah *thundering herd* saat refresh |
| `cache:osrm:matrix:{hash(origin,dests,vehicle)}` | String | 6 jam (+`:stale` 48 jam) | Distance matrix |
| `cache:osrm:route:{hash(from,to,vehicle)}` | String | 30 mnt (+`:stale` 24 jam) | Rute alternatif |
| `cache:weather:{hash(lat,lon,hours)}` | String | 10 mnt (+`:stale` 6 jam) | Open-Meteo |
| `cache:bmkg:{region_or_hash}` | String | 15 mnt (+`:stale` 6 jam) | BMKG |
| `watch:due` | ZSET (skor=epoch scan berikut) | — | Antrean Watchdog |
| `lock:agent:shipment:{id}` / `lock:agent:allocation:{id}` | String | 120 dtk, heartbeat | Satu run aktif per entitas |
| `lock:approval:{approval_id}` | String | 15 dtk | Cegah double-click approve |
| `run_queue` | List | — | Antrean run tahan-restart |
| `agent:events:{run_id}` / `agent:events:all` | Pub/Sub | — | Fan-out SSE |
| `agent:seq:{run_id}` | Counter | 24 jam | Nomor urut event |
| `demo:override:price:{commodity_id}:{hub_code}` | Hash {mode, value} | 2 jam | Injector harga (SPIKE/CRASH) |
| `demo:override:weather:{shipment_id}` | Hash | 2 jam | Injector cuaca/delay |
| `demo:hub_closed:{hub_code}` | String | 2 jam | `HUB_CLOSED` |
| `demo:latency:{service}` | String (ms) | 2 jam | `API_LATENCY` |
| `demo:offline_mode` | String | 2 jam | Paksa fallback cache |
| `wa:token:{jti}` | String | = `expires_at` | Token persetujuan sekali pakai |
| `ratelimit:{ip}:{route}` | Counter | 60 dtk | Rate limiting |

**Pola ketahanan harga:** (1) *pre-warm* saat startup dan terjadwal 05:30 WIB, memanaskan seluruh matriks komoditas × hub; (2) baca *read-through* berlapis: `fresh` → panggil live (timeout 5 s, 1 retry, circuit breaker) → `stale` → `price:snap` → `regional_market_prices` DB → `price:lastgood` → `SYNTHETIC_REF`; (3) setiap hasil membawa `source` dan `age_seconds`; (4) `lock:price-refresh` mencegah banyak worker menyerang API pemerintah secara bersamaan.

---

## 7. API Endpoints & SSE Event Specification

### 7.1 Konvensi
Base path **`/api`** (tanpa versi, mengikuti kontrak lomba). JSON `snake_case`; uang sebagai **string desimal**; waktu ISO-8601 UTC. Error:
```json
{ "error": { "code": "APPROVAL_ALREADY_DECIDED", "message": "…", "details": {} } }
```
Autentikasi demo: cookie sesi `HttpOnly` (satu akun admin sintetis) + token bertanda tangan untuk tautan WhatsApp.

### 7.2 Endpoint REST
| Method | Path | Deskripsi |
|---|---|---|
| GET | `/api/hubs` | Daftar hub (filter `is_market`) |
| GET | `/api/commodities` | Daftar komoditas + parameter |
| GET | `/api/prices?commodity_id=&date=` | Harga regional (dengan `source`, `age_seconds`) |
| POST | `/api/prices/refresh` | Paksa refresh harga (rate-limited) |
| **POST** | **`/api/allocations/analyze`** | **Buat alokasi + jalankan Mode 1** |
| GET | `/api/allocations/{id}` | Detail alokasi + kandidat + status run |
| GET | `/api/allocations` | Riwayat alokasi |
| **POST** | **`/api/allocations/{id}/approve`** | **Approve & Kunci Pengiriman** (setara `/approvals/{id}/approve` untuk `ALLOCATION`) |
| POST | `/api/allocations/{id}/adjust` | Ubah volume/biaya/kota → hitung ulang |
| POST | `/api/allocations/{id}/reject` | Tolak alokasi |
| GET | `/api/shipments` | Daftar shipment aktif + risiko |
| GET | `/api/shipments/{id}` | Detail + rute + shelf-life + versi kontrak |
| **POST** | **`/api/shipments/{id}/scan`** | **Pindai gangguan rute (Mode 2) untuk satu shipment** |
| POST | `/api/agent/scan` | **Trigger Agent Scan Now** (semua/sebagian shipment) |
| GET | `/api/agent/runs`, `/api/agent/runs/{id}` | Daftar & detail run (events, tool_calls, kandidat/opsi) |
| GET | `/api/agent/runs/{id}/stream` | **SSE** per run |
| GET | `/api/agent/stream` | **SSE** global |
| GET | `/api/approvals/{id}` | Perbandingan skenario (kind `ALLOCATION` atau `RESCUE`) |
| POST | `/api/approvals/{id}/approve` | `{ "candidate_id" \| "option_id": "…" }` |
| POST | `/api/approvals/{id}/adjust` | `{ "adjustments": {…} }` |
| POST | `/api/approvals/{id}/reject` | `{ "reason": "…" }` |
| GET | `/api/buyers` | Daftar pembeli (filter hub/komoditas/peran) |
| POST | `/api/demo/inject` | Stress-Test Injector (§3.5) |
| POST | `/api/demo/offline-mode` | `{ "enabled": true }` |
| POST | `/api/demo/preset/{id}` | Muat preset skenario |
| POST | `/api/demo/reset` | Reset Demo State |
| POST | `/api/webhooks/midtrans` | Notifikasi pembayaran |
| GET/POST | `/api/webhooks/whatsapp` (+`/mock`) | Verifikasi & pesan masuk |
| GET | `/a/{token}` | Landing persetujuan dari WhatsApp |
| GET | `/healthz`, `/readyz` | Health check |

### 7.3 Kontrak Payload Utama

**POST `/api/allocations/analyze`** → `202 Accepted`
```json
// request
{ "commodity_id": 1, "origin_hub_code": "BRB", "qty_kg": "2000.00", "cost_per_kg": "38000.00",
  "vehicle_kind": "reefer_truck", "ready_at": "2026-12-09T03:00:00Z",
  "candidate_hub_codes": ["SUB","JKT","SMG","DPS","BDJ","BPN","MKS","MDN"] }
// response
{ "allocation_id": "uuid", "run_id": "uuid", "status": "ANALYZING",
  "stream_url": "/api/agent/runs/{run_id}/stream" }
```
`candidate_hub_codes` opsional (default semua `is_market` aktif). Validasi: `qty_kg` ∈ (0, kapasitas armada], `ready_at` ≥ sekarang − 1 jam.

**GET `/api/approvals/{id}` — kind `ALLOCATION`**
```json
{ "approval_id": "uuid", "kind": "ALLOCATION", "status": "PENDING", "expires_at": "…Z",
  "allocation": { "ref_code": "ALC-0012", "commodity": "Cabai rawit merah", "origin": "Brebes",
                  "qty_kg": "2000.00", "cost_per_kg": "38000.00" },
  "baseline": { "label": "Jual di pasar tradisional terdekat", "net_margin_idr": "9800000.00" },
  "candidates": [
    { "candidate_id": "uuid", "rank": 1, "hub": { "code": "JKT", "city": "Jakarta" },
      "price_per_kg": "61500.00", "price_source": "LIVE", "price_age_s": 840,
      "distance_km": "262.4", "duration_h": "5.8",
      "qty_arrive_kg": "1976.40", "shrinkage_kg": "23.60", "shrinkage_cost_idr": "1451400.00",
      "quality_factor": "0.980", "revenue_idr": "119100000.00", "cogs_idr": "76000000.00",
      "transport_cost_idr": "7400000.00", "handling_cost_idr": "2000000.00", "escrow_fee_idr": "596000.00",
      "net_margin_idr": "33104000.00", "margin_pct": "0.4356", "dp_amount": "23820000.00",
      "unsold_kg": "0.00", "buyers": [{ "name": "…", "alloc_kg": "1200.00" }],
      "policy_passed": true, "policy_notes": [], "route_geojson": { "type": "LineString", "coordinates": [] } }
  ],
  "all_cities": [ { "hub_code": "SUB", "net_margin_idr": "…", "rank": 4 } ],
  "ai_rationale": "Ringkasan alasan (teks LLM, tanpa angka baru).",
  "data_sources": [ { "tool": "fetch_regional_commodity_prices", "source": "LIVE|CACHE|SNAPSHOT|SYNTHETIC_REF|OVERRIDE", "age_seconds": 840 } ] }
```
`candidates` memuat hingga 3 teratas; `all_cities` untuk visualisasi busur margin seluruh kota.

**GET `/api/approvals/{id}` — kind `RESCUE`** — sama dengan v1.0 dengan penambahan field: `expected_revenue_original`, `value_if_idle`, `loss_if_idle`, dan per opsi `salvage_value_idr`, `salvage_gain_idr`, `loss_after_salvage`.

**POST `/api/allocations/{id}/approve`** (Approve & Kunci Pengiriman)
```json
// request
{ "candidate_id": "uuid", "confirm_anomaly": false }
// 200
{ "status": "APPROVED", "run_state": "EXECUTING_ACTION", "shipment_id": null }  // shipment_id terisi via event action.executed
```
Respons konflik: `409 APPROVAL_ALREADY_DECIDED`, `410 APPROVAL_EXPIRED`, `422 PRICE_STALE_REFRESH_REQUIRED`, `422 ANOMALY_CONFIRMATION_REQUIRED`.

**POST `/api/shipments/{id}/scan`** → `202 { "run_id": "uuid|null", "skipped": "LOCKED|NO_RISK|null" }`

**POST `/api/demo/inject`**
```json
{ "scenario": "PRICE_SPIKE",
  "commodity_id": 1, "hub_code": "BDJ", "delta_pct": 45,
  "auto_scan": true }
// STORM:   { "scenario":"STORM","shipment_id":"uuid","wave_height_m":4.5,"wind_speed_kn":32,"auto_scan":true }
// DELAY:   { "scenario":"DELAY","shipment_id":"uuid","extra_delay_h":18,"auto_scan":true }
// HUB_CLOSED: { "scenario":"HUB_CLOSED","hub_code":"MKS" }
// API_LATENCY: { "scenario":"API_LATENCY","service":"PRICES|OSRM|WEATHER","latency_ms":15000 }
```
→ `200 { "override_id": "…", "affected_run_id": "uuid|null" }`

### 7.4 Format Event SSE
Header `text/event-stream`; `id:` = `agent_events.id`; `event:` = tipe; keep-alive 15 dtk; resume via `Last-Event-ID`. Envelope:
```json
{ "run_id": "uuid", "mode": "PRE_DISPATCH", "correlation_id": "allocation_id", "shipment_id": null,
  "seq": 12, "ts": "2026-…Z", "data": { } }
```
| `event` | `data` |
|---|---|
| `run.started` | `{ "trigger": "USER_INPUT\|MANUAL\|SCHEDULED\|INJECTOR" }` |
| `state.changed` | `{ "from": "DECOMPOSING", "to": "TOOL_CALLING" }` |
| `reasoning.summary` | `{ "text": "…" }` |
| `plan.created` | `{ "sub_tasks": [{ "id": 1, "goal": "…", "tool": "fetch_regional_commodity_prices" }] }` |
| `tool.started` / `tool.finished` | `{ "tool": "…", "status": "OK\|CACHE_HIT\|SNAPSHOT\|OVERRIDE\|ERROR", "duration_ms": 412, "result_preview": {…} }` |
| `prices.loaded` **(Mode 1)** | `{ "commodity_id": 1, "hubs": 9, "source_mix": { "LIVE": 6, "CACHE": 2, "SYNTHETIC_REF": 1 }, "oldest_age_s": 5400 }` |
| `matrix.ready` **(Mode 1)** | `{ "entries": 9, "infeasible": ["AMQ"] }` |
| `candidates.ranked` **(Mode 1)** | `{ "top3": [{ "hub_code": "JKT", "net_margin_idr": "…", "rank": 1 }], "all": [{ "hub_code": "…", "net_margin_idr": "…" }] }` — dipakai untuk menggambar busur margin |
| `risk.detected` **(Mode 2)** | `{ "risk_score": "82.0", "wave_height_m": 4.5, "eta_delay_h": 18, "remaining_on_eta_h": "3.2" }` |
| `options.ready` | `{ "approval_id": "uuid", "kind": "ALLOCATION\|RESCUE", "count": 3, "recommended_id": "uuid" }` |
| `approval.required` | `{ "approval_id": "uuid", "kind": "…", "expires_at": "…" }` |
| `approval.decided` | `{ "decision": "APPROVED", "channel": "WEB\|WHATSAPP" }` |
| `shipment.created` **(Mode 1→2)** | `{ "shipment_id": "uuid", "ref_code": "…", "route_geojson": {…}, "eta": "…" }` |
| `route.updated` **(Mode 2)** | `{ "shipment_id": "uuid", "old_route": {…}, "new_route": {…} }` |
| `action.executed` | `{ "kind": "PAYMENT_LINK\|SHIPMENT_LOCKED\|RECONTRACT", "order_id": "…", "redirect_url": "…", "contract_version": 2 }` |
| `run.settled` / `run.failed` | `{ "outcome": "…" }` |
| `demo.override` / `demo.reset` | `{ "scenario": "PRICE_SPIKE", "detail": {…} }` / `{}` |

### 7.5 Tipe Selaras Rust ↔ TypeScript
Struct Rust adalah sumber kebenaran; **`ts-rs`** menghasilkan `frontend/src/types/generated/*.ts` saat `cargo test` (`#[derive(TS)] #[ts(export)]`). `Decimal` → `string` (`#[ts(type="string")]`, `rust_decimal` fitur `serde-str`). Enum (`ArbitrageMode`, `AgentState`, `PriceSource`, `LegKind`) diekspor sebagai union literal. CI gagal bila `git diff --exit-code` pada folder generated tidak bersih. Sisi klien: `ApprovalView = AllocationApprovalView | RescueApprovalView` dibedakan oleh `kind` (discriminated union).

### 7.6 Webhook
- **Midtrans** (`POST /api/webhooks/midtrans`): verifikasi `signature_key = SHA512(order_id + status_code + gross_amount + ServerKey)`; update `transactions` idempoten berdasar `order_id`; bila `settlement` untuk DP kontrak → emit `run.settled` (Mode 1: shipment aktif tetap berjalan ke Watchdog; Mode 2: re-kontrak final).
- **WhatsApp** (`GET` verifikasi `hub.verify_token`; `POST` verifikasi `X-Hub-Signature-256`): tombol Setuju/Tolak dipetakan ke approve/reject dengan token persetujuan. Mock: `POST /api/webhooks/whatsapp/mock` + UI WhatsApp Simulator.

---

## 8. Project Directory Structure & Key Crates/Packages

### 8.1 Monorepo
```
agri-coldchain-orchestrator/
├── README.md  PRD.md  docker-compose.yml  .env.example  .gitignore
├── .github/workflows/ci.yml
├── backend/
│   ├── Cargo.toml
│   ├── migrations/                 # DDL §6
│   ├── seeds/                      # hubs.json, commodities.json, sea_lanes.json, gen_buyers.rs, price_snapshot.csv
│   ├── .sqlx/                      # query cache (cargo sqlx prepare)
│   └── src/
│       ├── main.rs  config.rs  error.rs  state.rs
│       ├── routes/                 # allocations.rs shipments.rs approvals.rs agent.rs prices.rs demo.rs webhooks.rs sse.rs
│       ├── agent/
│       │   ├── state_machine.rs    # AgentState, ArbitrageMode, can_transition
│       │   ├── orchestrator.rs     # drive()
│       │   ├── planner.rs          # prompt + parsing plan LLM (per mode)
│       │   ├── policy.rs           # P1–P11
│       │   ├── events.rs
│       │   └── tools/
│       │       ├── prices.rs (T1)  matrix.rs (T2)  arbitrage.rs (T3)  buyers_rank.rs (T4)
│       │       ├── weather.rs bmkg.rs shelf_life.rs osrm_route.rs spot_buyers.rs sim_options.rs
│       │       └── contract.rs midtrans.rs lock_shipment.rs recontract.rs whatsapp.rs
│       ├── domain/                 # shrinkage.rs shelf_life.rs margin.rs salvage.rs money.rs
│       ├── providers/              # price/ (pihps.rs bapanas.rs snapshot.rs synthetic.rs), osrm.rs, openmeteo.rs, bmkg.rs
│       ├── infra/                  # llm.rs cache.rs redis.rs lock.rs circuit_breaker.rs
│       ├── worker.rs  watchdog.rs
│       └── bin/seed.rs  bin/prewarm.rs
├── frontend/
│   ├── package.json  vite.config.ts  tailwind.config.ts  tsconfig.json
│   └── src/
│       ├── main.tsx  App.tsx
│       ├── api/                    # client.ts, queries.ts (TanStack Query), sse.ts
│       ├── stores/                 # useMapStore.ts useAgentTraceStore.ts useDemoStore.ts useAllocationStore.ts (Zustand)
│       ├── components/
│       │   ├── map/                # IndonesiaMap.tsx, layers/{PriceCircles,MarginArcs,Fleet,WeatherZones,Routes}.tsx
│       │   ├── allocation/         # AllocationForm.tsx, CandidateCards.tsx, MarginTable.tsx
│       │   ├── fleet/              # FleetList.tsx, CrisisCard.tsx, ScenarioComparison.tsx
│       │   ├── approval/           # ApprovalButtons.tsx
│       │   ├── trace/              # AgentTracePanel.tsx
│       │   └── demo/               # StressInjector.tsx, DemoControls.tsx, WhatsAppSimulator.tsx
│       ├── pages/                  # Dashboard.tsx (tab Alokasi | Pantauan), ApprovalPage.tsx
│       └── types/generated/        # hasil ts-rs
```

### 8.2 Crate Utama (`backend/Cargo.toml`)
| Crate | Fungsi | Lisensi |
|---|---|---|
| `tokio` | Runtime async | MIT |
| `axum` | Web framework + SSE | MIT |
| `tower`, `tower-http` | Middleware | MIT |
| `sqlx` (postgres, uuid, chrono, rust_decimal, json, migrate) | Driver PostgreSQL compile-time checked | MIT/Apache-2.0 |
| `reqwest` (json, rustls-tls) | HTTP client | MIT/Apache-2.0 |
| `serde`, `serde_json` | Serialisasi | MIT/Apache-2.0 |
| `fred` | Redis (pub/sub, lock, ZSET) | MIT |
| `rust_decimal` | Uang/presisi | MIT |
| `uuid`, `chrono` | ID & waktu | Apache-2.0/MIT |
| `tokio-stream`, `futures` | Stream SSE | MIT |
| `ts-rs` | Generate tipe TS | MIT |
| `tracing`, `tracing-subscriber` | Observabilitas | MIT |
| `thiserror`, `anyhow` | Error | MIT/Apache-2.0 |
| `hmac`, `sha2`, `jsonwebtoken` | Signature & token | MIT/Apache-2.0 |
| `secrecy` | Bungkus rahasia | Apache-2.0/MIT |
| `tower_governor` | Rate limiting | MIT |
| `csv` | Snapshot harga | MIT/Unlicense |
| `rand`, `rand_chacha` | Seeding deterministik | MIT/Apache-2.0 |
| `wiremock` (dev), `testcontainers` (dev) | Mock API & integrasi | MIT/Apache-2.0 |
| `dotenvy` | `.env` lokal | MIT |

### 8.3 Package Frontend
| Package | Fungsi | Lisensi |
|---|---|---|
| `react`, `react-dom` | UI | MIT |
| `vite`, `@vitejs/plugin-react` | Build | MIT |
| `typescript` | Bahasa | Apache-2.0 |
| `tailwindcss` | Styling | MIT |
| `@tanstack/react-query` | Server state | MIT |
| `zustand` | Client state | MIT |
| `maplibre-gl` | Peta | BSD-3-Clause |
| `@turf/turf` (modul `great-circle`, `along`) | Busur margin & animasi rute | MIT |
| `react-router-dom` | Routing | MIT |
| `@microsoft/fetch-event-source` | SSE + resume | MIT |
| `recharts` | Sparkline harga | MIT |
| `clsx`, `lucide-react` | Utilitas/ikon | MIT / ISC |
| `vitest`, `@testing-library/react`, `@playwright/test` (dev) | Test | MIT/Apache-2.0 |

*Atribusi:* "© OpenStreetMap contributors © CARTO"; Open-Meteo (CC BY 4.0, non-komersial); data BMKG & Bapanas/PIHPS mengikuti syarat penggunaan data terbuka masing-masing.

---

## 9. Edge Cases, Fallback Mechanisms & Security Guardrails

### 9.1 API Timeout / Gagal (Fallback Berlapis)
```
call(tool):
  if demo:latency:{svc} → sleep(latency)                      // simulasi
  if demo:offline_mode or demo:override:* → pakai override/stale (source=OVERRIDE/CACHE)
  else try live (timeout per tool, 1 retry jitter, circuit breaker per host)
        sukses → SET cache:* (fresh) + :stale → source=LIVE
        gagal  → fresh → :stale → price:snap / DB snapshot → price:lastgood → SYNTHETIC_REF (harga saja)
                 tidak ada sama sekali → ToolError::Unavailable
```
- **Harga pangan (Mode 1):** urutan di atas menjamin run *selalu* selesai; umur/sumber tampil di UI. Bila mayoritas kota memakai `SYNTHETIC_REF`, keputusan ditandai "keyakinan rendah" dan butuh konfirmasi eksplisit.
- **OSRM matrix gagal:** fallback hitung jarak lingkaran-besar × 1,3 dan kecepatan rata-rata, ditandai estimasi; `NoRoute` ⇒ tak layak.
- **Cuaca gagal (Mode 2):** pakai prakiraan terakhir di cache; tanpa data ⇒ run berakhir dengan "data cuaca tidak tersedia, pantau manual", tanpa aksi otomatis.
- **Midtrans gagal:** aksi ditunda (`EXECUTING_ACTION` + retry terjadwal), tidak pernah ulang tanpa idempotency key.
- **LLM gagal/keluaran tidak valid:** retry ≤ 2, lalu *rule-based planner* per mode (Mode 1: harga → matriks → margin → pembeli → policy; Mode 2: cuaca → shelf-life → rute → pembeli → simulasi), demo tetap berjalan.

### 9.2 Pencegahan Race Condition (HITL)
1. **Redis lock** `lock:approval:{id}` (`SET NX PX 15000`); gagal → `409 APPROVAL_IN_PROGRESS`.
2. **Transaksi DB** (kondisional):
```sql
BEGIN;
UPDATE approvals
   SET status='APPROVED', candidate_id=$2, option_id=$3, decided_by=$4, channel=$5, decided_at=now()
 WHERE id=$1 AND status='PENDING' AND expires_at > now()
RETURNING run_id, kind;
-- 0 baris ⇒ ROLLBACK → 409/410
UPDATE agent_runs SET state='EXECUTING_ACTION' WHERE id=$run_id AND state='AWAITING_HUMAN_APPROVAL';
-- Mode 1: kunci alokasi agar tidak ada approve ganda dari kandidat lain
UPDATE allocations SET status='LOCKED' WHERE id=$allocation_id AND status='AWAITING_APPROVAL';
COMMIT;
```
3. Aksi eksternal (Midtrans, WhatsApp) **hanya setelah COMMIT** via worker. Idempotensi: `transactions.order_id UNIQUE` (`ACO-{run}-{subject}-v{n}`).
4. **Mode 1 → Mode 2 handoff aman:** pembuatan `shipments` + `contracts` v1 + pendaftaran `watch:due` terjadi dalam **satu transaksi**; registrasi Redis dilakukan setelah COMMIT dengan *outbox* (`agent_events` bertipe `shipment.created`) agar tidak ada shipment tanpa pengawasan walau proses mati di tengah (Watchdog juga menyapu `shipments` aktif tanpa entri ZSET saat start).
5. `uq_active_run_*` menjamin satu run aktif per alokasi/shipment; `shipments.version` (optimistic lock) mencegah dua perubahan rute bersamaan.
6. Approve via web dan WhatsApp bersamaan → pemenang ditentukan UPDATE kondisional; pihak kalah menerima `409`, UI menampilkan hasil final via `approval.decided`.
7. **Kondisi berubah saat menunggu approval:** harga/cuaca bergeser signifikan (> 10% selisih margin kandidat #1 atau risiko naik) → event `approval.superseded`, proposal lama `EXPIRED`, proposal baru dibuat.

### 9.3 Keamanan
- **`.env` & repositori publik:** `.env*` di `.gitignore` (kecuali `.env.example` tanpa nilai); kunci (LLM, Midtrans ServerKey, WhatsApp token, `APP_SECRET`) hanya via environment/secret manager; pre-commit `gitleaks` dan CI `gitleaks detect`; bila pernah ter-commit → rotasi kunci.
- Config bertipe; kunci dibungkus `secrecy::SecretString`, tidak tercetak di log.
- **Token persetujuan:** HMAC/JWT berisi `jti`, TTL = `expires_at`, sekali pakai (`wa:token:{jti}`); DB hanya menyimpan `token_hash`.
- **Webhook:** verifikasi signature Midtrans (SHA512) dan WhatsApp (HMAC-SHA256, constant-time).
- **Validasi input** serde + rentang; SQL hanya via SQLx terparameter; `POST /api/allocations/analyze` dibatasi nilai/volume maksimum dan rate limit.
- **CORS** hanya origin SPA; cookie `HttpOnly; SameSite=Lax; Secure`; `/api/demo/*` aktif hanya bila `DEMO_MODE=true`.
- **Prompt-injection:** teks dari sumber eksternal (nama pembeli, headline BMKG, respons API) diperlakukan sebagai data; LLM hanya memanggil tool dalam allowlist per mode dan tidak dapat menyetel nominal, harga, atau ranking — semua berasal dari struct Rust.
- **Integritas data harga:** harga dari API divalidasi (tipe, rentang, tanggal) sebelum disimpan; anomali ditandai P6, bukan diterima diam-diam.
- **Privasi:** hanya data sintetis; nomor WhatsApp pembeli sintetis/placeholder; log tanpa PII.

### 9.4 Edge Cases Lain
| Kasus | Penanganan |
|---|---|
| Semua kota gagal policy (Mode 1) | Hasil "Tidak ada tujuan layak" + alasan per kota; tidak ada tombol kunci |
| Volume melebihi kapasitas pembeli satu kota | Pecah alokasi ke beberapa pembeli; sisa `unsold_kg` ditampilkan dan dapat diusulkan kota kedua (split shipment) sebagai *Adjust* |
| Kota tujuan favorit tiba-tiba `HUB_CLOSED` saat approval pending | Kandidat dibuang, rekomendasi dihitung ulang (`approval.superseded`) |
| Harga satu kota melonjak karena data salah | P6 menandai; butuh `confirm_anomaly=true` |
| Gangguan terdeteksi saat approval Mode 2 pending | Run baru diblokir (`LOCKED`); bila kondisi memburuk → proposal diganti |
| Opsi salvage gagal semua | "Tidak ada opsi layak" + saran manual; shipment `AT_RISK`, tanpa aksi otomatis |
| SSE terputus | Reconnect `Last-Event-ID`; replay dari `agent_events` |
| Worker crash di tengah run | Saat start, run non-terminal dengan lock kedaluwarsa dilanjutkan dari state tersimpan |
| Midtrans notifikasi ganda/terlambat | Update idempoten berdasar `order_id` |
| DP lama sudah dibayar saat re-kontrak | Order `ADJUSTMENT` (selisih) atau catatan `REFUND` di sandbox |
| Zona waktu | UTC di backend; tampilan WIB/WITA/WIT di frontend |

---

## 10. 4-Week Implementation Roadmap

### Minggu 1 — Fondasi, Data, Mode 1 Dasar
- Monorepo, `docker-compose` (Postgres, Redis), CI (fmt, clippy, test, lint, gitleaks).
- Migrasi §6, seeding hub/komoditas/pembeli/sea_lanes/harga; **verifikasi format endpoint Bapanas/PIHPS** dan bangun `PriceProvider` + snapshot + pre-warm.
- Axum skeleton; `domain/` (shrinkage, shelf-life, margin, salvage) + *golden tests*.
- Vite + Tailwind + peta Indonesia (`maxBounds`), layer hub/harga.
- **M1:** peta menampilkan harga regional (LIVE/SNAPSHOT) dan data sintetis; tes domain hijau.

### Minggu 2 — Agen Mode 1 end-to-end
- State machine (+`arbitrage_mode`), orkestrator, event persist, worker queue.
- Tool T1–T4 + `draft_contract`; policy P1–P9; LLM planner + fallback rule-based.
- SSE (Redis Pub/Sub → Axum) + `AgentTracePanel`; tab **Alokasi Kiriman Baru**, busur margin, kartu 3 kandidat.
- `POST /api/allocations/analyze`.
- **M2:** input stok → 3 rekomendasi + margin + trace live sampai `AWAITING_HUMAN_APPROVAL`.

### Minggu 3 — HITL, Pembayaran, Mode 2, Handoff
- Approvals (web + token), transaksi anti-race, **Approve & Kunci Pengiriman** (`lock_shipment`, kontrak v1, Midtrans DP, WhatsApp/simulator).
- Watchdog + `watch:due`; tool Mode 2 (cuaca, BMKG, shelf-life, rute, spot buyers, simulate_options); kartu krisis; `update_route_and_recontract` (kontrak v2).
- Stress-Test Injector lengkap (`PRICE_SPIKE/CRASH`, `STORM`, `DELAY`, `HUB_CLOSED`, `API_LATENCY`), mode offline-cache, Reset Demo State, 4 preset.
- `ts-rs` + CI check.
- **M3:** alur penuh Mode 1 → shipment aktif → Mode 2 → re-kontrak → `SETTLED`.

### Minggu 4 — Hardening, Deploy, Video Demo
- Tes: unit domain; integrasi (testcontainers); uji race (dua approve bersamaan; handoff gagal di tengah); uji fallback (matikan API harga/cuaca/OSRM); E2E Playwright untuk 4 preset.
- Keamanan: rate limit, audit `.env`, rotasi kunci, atribusi data.
- Deploy (backend VPS/Fly.io/Railway; Postgres & Redis terkelola; SPA di Cloudflare Pages/Netlify), HTTPS, seed.
- README (setup 5 menit, arsitektur, panduan demo); latihan; **rekaman video *one-take***.
- **M4:** deployment stabil + video final.

### Skrip Demo One-Take (±6 menit)
1. (0:00) Peta Indonesia; jelaskan dua masalah: *jual ke mana?* dan *bagaimana kalau di jalan bermasalah?*
2. (0:30) Tab **Alokasi Kiriman Baru**: preset *Cabai rawit 2 ton, Brebes* → "Analisis Alokasi"; trace live: harga 9 kota (badge LIVE/CACHE) → matriks jarak → margin → pembeli → policy.
3. (1:30) Busur margin di peta, top-3 kota; bandingkan dengan baseline pasar terdekat.
4. (2:00) **Stress-Test Injector → `PRICE_SPIKE`** di Banjarmasin (+45%) → peringkat berubah real-time; tunjukkan kasus anomali yang butuh konfirmasi.
5. (2:40) **Approve & Kunci Pengiriman** (via WhatsApp Simulator): shipment muncul di peta, DP Midtrans sandbox dibuat, kontrak v1.
6. (3:30) Tab **Pantauan Armada & Krisis**: Injector → `STORM` 4,5 m pada rute; kartu krisis: *Kerugian jika dibiarkan* vs opsi salvage.
7. (4:30) **Approve Reroute & Re-Contract**: rute di peta berganti, kontrak v2, order escrow baru, notifikasi pembeli baru; Midtrans `settlement` → `SETTLED`; tampilkan audit trail.
8. (5:30) Matikan API (mode offline-cache / `API_LATENCY`) → scan ulang tetap jalan; tutup dengan **Reset Demo State**.

---

*Dokumen ini adalah sumber kebenaran spesifikasi (single source of truth). Perubahan kontrak tipe dilakukan di struct Rust lalu diregenerasi ke TypeScript.*
