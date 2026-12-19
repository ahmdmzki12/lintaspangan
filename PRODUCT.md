# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

React + Vite (TypeScript SPA) · MapLibre GL JS dengan citra satelit **Esri World Imagery** · Tailwind CSS · TanStack Query + Zustand · Rust (Axum + Tokio + SQLx) · PostgreSQL · Redis. Auth backend nyata: tabel `users` + `sessions`, password di-hash (SHA-256 + salt + iterasi), token sesi opaque. Uang selalu `rust_decimal` → string di JSON.

## Users

**Bu Ratna (42), Admin Operasional Koperasi** (Brebes/Makassar/Bitung). Mengelola stok dan pengiriman aktif setiap hari. Kebutuhan: tahu *dijual ke mana supaya untung paling besar*, *berapa untung bersihnya*, *apa yang terjadi di jalan*, dan *bagaimana membayar DP dengan jelas*.

## Product Purpose

Satu platform, satu siklus hidup muatan segar lintas pulau: agen otonom **memilih tujuan terbaik** (Mode 1 `PRE_DISPATCH`) lalu **mengawal sampai tiba** (Mode 2 `IN_TRANSIT_RESCUE`). Manusia meninjau dan menyetujui. Semua angka uang, susut, dan shelf-life dihitung fungsi Rust deterministik; LLM hanya merencanakan dan menarasikan.

## Positioning

Angka uang, susut bobot, shelf-life, dan margin adalah fungsi Rust deterministik (bukan LLM). Setiap keputusan finansial melewati persetujuan manusia dengan audit trail. Pembayaran DP memakai **Midtrans Sandbox** bila server key tersedia; bila tidak, pembayaran berlabel SIMULASI dan bisa ditandai lunas secara eksplisit.

## Operating Context

- **Alur halaman:** `/register` → `/login` → `/dashboard` → `/alokasi` → `/keberangkatan`.
- **Alokasi** memakai stepper 4 langkah: input muatan → analisis → rekomendasi → kunci & bayar.
- **Keberangkatan** menampilkan satu perjalanan pada satu waktu: rute, posisi, ETA, sisa umur simpan, risiko, cuaca, kontrak, pembayaran, dan opsi penyelamatan.
- **Peta** memakai citra satelit Esri dengan toggle **Provinsi** (ikhtisar wilayah) dan **Kota** (zoom sekitar kota asal).
- Bahasa antarmuka: **Indonesia lapangan** — "Untung Bersih", "Susut Bobot", "Sisa Umur Simpan", "Kunci Pengiriman".
- Data pengiriman, armada, dan pembeli adalah **data sintetis** (wajib dicantumkan di footer).

## Capabilities and Constraints

- Auth: register/login/logout, sesi 30 hari, route bisnis dilindungi Bearer token; SSE memakai `?token=`.
- Mode 1: input stok → harga regional → matriks jarak → net margin per kota → ranking pembeli → 3 kandidat → Kunci Pengiriman (shipment + kontrak v1 + DP Midtrans).
- Mode 2: pemindaian risiko shipment → cuaca/shelf-life → opsi salvage → setujui rute/pembeli baru → kontrak v(n+1).
- Fallback harga berlapis: LIVE → CACHE → SNAPSHOT → SYNTHETIC_REF; setiap angka membawa sumber + umur data.
- Peta: citra Esri; `maxBounds` Indonesia; atribusi "Esri, Maxar, Earthstar Geographics".
- Non-goals: integrasi ERP nyata, pembayaran produksi, GPS perangkat keras, multi-tenant, mobile native.

## Brand Commitments

- Nama produk di UI: **UntungSampai**.
- Design system: **Antigravity** — permukaan gelap, glow biru–indigo, panel rounded, angka monospace. Lihat `DESIGN.md`.
- Atribusi wajib: "Esri, Maxar, Earthstar Geographics" untuk citra satelit; Open-Meteo (CC BY 4.0); BMKG & Bapanas/PIHPS sesuai syarat data terbuka.
- Tidak ada fitur demo (stress-test injector, preset skenario, simulator WhatsApp) di alur utama.

## Evidence on Hand

- `PRD.md` v2.0 — spesifikasi domain dan angka.
- `IMPLEMENTATION_PLAN.md` — checklist task.
- Tidak ada data harga nyata selain snapshot publik; semua data demo sintetis. Jangan mengarang testimoni, pelanggan, atau benchmark di luar dokumen.

## Product Principles

1. **Angka adalah fakta, narasi adalah bingkai** — semua nominal dari fungsi Rust murni.
2. **Manusia memegang uang** — tidak ada aksi finansial tanpa persetujuan eksplisit.
3. **Jujur soal data** — sumber dan umur data ditampilkan; simulasi selalu berlabel.
4. **Alur harus jelas** — input, output, keputusan, dan pelacakan tidak disembunyikan.
5. **Bahasa Bu Ratna** — istilah lapangan, tabel sederhana, peta yang bisa dibaca sekilas.
