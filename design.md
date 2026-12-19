# Design System & Architecture Specification (`design.md`)

> Dokumen spesifikasi desain lengkap bergaya **Apple Liquid Glass (Dark Frosted Spatial UI)** yang bersih, bebas gradien dekoratif (*anti-slop*), dan siap dijadikan acuan langsung untuk membangun aplikasi web baru maupun mengarahkan AI coding agent.

---

## 1. Filosofi Visual & Prinsip Desain

1. **Liquid Glass di atas Konten Nyata**: Panel kaca (*frosted glass*) tidak boleh mengambang di atas latar polos kosong. Di balik kaca wajib ada **elemen struktural nyata + sumber cahaya lembut** (`BackdropScene`) agar efek `backdrop-filter: blur() saturate()` benar-benar membiaskan bentuk dan warna di belakangnya.
2. **Bebas *AI Slop***:
   - **Dilarang** memakai gradien dekoratif mencolok (`bg-gradient-to-r`, teks `bg-clip-text` pelangi, latar belakang radial neon).
   - **Dilarang** memakai kotak ikon berwarna-warni di setiap judul kartu, bayangan neon (`shadow-[0_0_...]`), atau animasi `animate-ping` / kilau dekoratif.
   - Satu-satunya gradien yang diizinkan pada permukaan UI adalah **sheen spekular tepi atas kaca** (opasitas maks `0.10`) dan **sorotan pointer** (opasitas maks `0.08`), selain skala warna fungsional pada visualisasi data (heatmap).
3. **Hierarki Minimalis & Keterbacaan Proyektor**:
   - Latar utama memakai grafit gelap netral (`#0a0b0e`), bukan biru-hitam pekat.
   - Hanya **satu aksen utama** (`--accent: #64d2ff`) yang dipakai khusus untuk status aktif, tautan, slider, dan fokus keyboard.
   - Kontras teks memenuhi **WCAG AA** dengan ukuran isi dasar minimal `18px`.

---

## 2. Design Tokens (`src/styles/tokens.css`)

```css
:root {
  /* Latar & Teks */
  --bg: #0a0b0e;
  --text-primary: #f5f5f7;
  --text-secondary: rgba(245, 245, 247, 0.68);
  --text-muted: rgba(245, 245, 247, 0.45);

  /* Aksen Tunggal (Status Aktif, Tautan, Fokus) */
  --accent: #64d2ff;

  /* Warna Semantik / Fungsional (Hanya untuk status atau kategori data) */
  --status-success: #34d399;   /* emerald-400 */
  --status-warning: #fbbf24;   /* amber-400 */
  --status-error: #fb7185;     /* rose-400 */
}
```

### Mode Presenter (Opsional untuk Layar Proyektor)
```css
html.presenter {
  font-size: 115%; /* Memperbesar seluruh skala rem secara proporsional */
}
html.presenter .custom-cursor {
  display: none !important;
}
```

---

## 3. Tipografi & Skala Teks

### Font Stack (`tailwind.config.ts` + `@fontsource`)
Bundel font secara lokal (tanpa CDN runtime) agar aplikasi tetap jalan offline:
- **Display & Body (`font-sans`, `font-display`)**: `"Inter Variable", system-ui, sans-serif` (`@fontsource-variable/inter`)
- **Angka, Kode, & Label Teknis (`font-mono-num`)**: `"JetBrains Mono", ui-monospace, monospace` (`@fontsource/jetbrains-mono` bobot `400` & `700`) dengan `font-variant-numeric: tabular-nums`.

### Skala Tipografi
| Elemen | Kelas / Ukuran | Weight | Tracking | Line Height |
|---|---|---|---|---|
| **Hero Title (`h1`)** | `text-4xl sm:text-5xl xl:text-6xl` (36px–60px) | `600` (`font-semibold`) | `-0.035em` | `1.06` |
| **Section Title (`h2`)** | `text-3xl md:text-5xl` (30px–48px) | `600` (`font-semibold`) | `-0.025em` | `1.12` |
| **Subsection / Modal Title (`h3`)** | `text-xl md:text-2xl` (20px–24px) | `600` (`font-semibold`) | `-0.02em` | `1.25` |
| **Card Title (`h4`)** | `text-lg` (18px) | `600` (`font-semibold`) | `-0.02em` | `1.35` |
| **Body Copy** | `18px` (`1rem`) / `text-base md:text-lg` | `400` | `0` | `1.6` |
| **Secondary / Helper** | `text-sm` (14px) · `rgba(245,245,247,0.68)` | `400`–`500` | `0` | `1.5` |
| **Micro / Badge / Mono Index** | `text-xs` (12px) · `rgba(245,245,247,0.45)` | `400`–`600` | `0` / `tabular-nums` | `1.2` |

Aturan kepadatan teks: maksimal ~40 kata per blok paragraf; pecah informasi panjang ke dalam kartu, daftar poin, tab, atau stepper.

---

## 4. Sistem Permukaan Liquid Glass (`src/styles/index.css`)

Seluruh permukaan kaca memakai prefix `-webkit-backdrop-filter` sekaligus `backdrop-filter`, dengan fallback solid untuk browser tanpa dukungan blur.

### 4.1 `.glass` (Kartu Utama & Kontainer Seksi)
```css
.glass {
  position: relative;
  isolation: isolate;
  background: rgba(255, 255, 255, 0.06);
  -webkit-backdrop-filter: blur(24px) saturate(170%);
  backdrop-filter: blur(24px) saturate(170%);
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 24px;
  box-shadow:
    inset 0 1px 0 rgba(255, 255, 255, 0.22),
    inset 0 -1px 0 rgba(255, 255, 255, 0.04),
    0 10px 40px rgba(0, 0, 0, 0.35);
}
/* Sheen spekular tipis di tepi atas kaca */
.glass::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  pointer-events: none;
  background: linear-gradient(180deg, rgba(255, 255, 255, 0.1), rgba(255, 255, 255, 0) 40%);
}
```

### 4.2 `.glass-strong` (Navbar Mengambang & Dialog Modal)
```css
.glass-strong {
  position: relative;
  isolation: isolate;
  background: rgba(22, 23, 28, 0.62);
  -webkit-backdrop-filter: blur(32px) saturate(170%);
  backdrop-filter: blur(32px) saturate(170%);
  border: 1px solid rgba(255, 255, 255, 0.14);
  box-shadow:
    inset 0 1px 0 rgba(255, 255, 255, 0.22),
    inset 0 -1px 0 rgba(255, 255, 255, 0.05),
    0 16px 48px rgba(0, 0, 0, 0.45);
}
```
- Radius dialog modal: `rounded-[28px]` (`28px`).
- Radius navbar mengambang: `rounded-full` (`9999px`).

### 4.3 `.glass-inset` (Sumur / Kotak Bersarang di Dalam Kartu Kaca)
**Penting:** Tidak memakai `backdrop-filter` agar tidak terjadi penumpukan blur (*double-blur*) yang berat di GPU.
```css
.glass-inset {
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid rgba(255, 255, 255, 0.07);
  border-radius: 16px;
}
```

### 4.4 `.glass-pill` (Tab Bar, Segmented Control, Progress Rail, Chip)
```css
.glass-pill {
  position: relative;
  isolation: isolate;
  background: rgba(255, 255, 255, 0.06);
  -webkit-backdrop-filter: blur(20px) saturate(170%);
  backdrop-filter: blur(20px) saturate(170%);
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 9999px;
  box-shadow:
    inset 0 1px 0 rgba(255, 255, 255, 0.2),
    inset 0 -1px 0 rgba(255, 255, 255, 0.04),
    0 8px 28px rgba(0, 0, 0, 0.28);
}
```

### 4.5 `.glass-interactive` & `.glass-spec` (Mikro-interaksi Pointer)
```css
.glass-interactive {
  transition: transform 180ms ease, background-color 180ms ease, border-color 180ms ease;
}
.glass-interactive:hover {
  background: rgba(255, 255, 255, 0.1);
  border-color: rgba(255, 255, 255, 0.2);
  transform: translateY(-1px);
}

/* Sorotan spekular dinamis mengikuti kursor (--mx, --my diset via 1 global pointermove listener) */
.glass-spec::after {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  pointer-events: none;
  background: radial-gradient(
    300px circle at var(--mx, 50%) var(--my, 50%),
    rgba(255, 255, 255, 0.08),
    transparent 60%
  );
  opacity: 0;
  transition: opacity 0.2s ease;
}
.glass-spec:hover::after {
  opacity: 1;
}
```

### 4.6 Fallback & Batasan Performa GPU
```css
@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))) {
  .glass, .glass-strong, .glass-pill {
    background: rgba(28, 29, 34, 0.92);
  }
}
```
- **Aturan Kinerja**: Terapkan `backdrop-filter` **hanya pada kontainer besar** (maksimal ~10–15 elemen kaca terlihat bersamaan di viewport). Sel kisi berjumlah banyak (misalnya 100+ item tabel/daftar/grid) wajib memakai warna solid transparan ringan (`.glass-inset` atau `rgba(...)` biasa) **tanpa** `backdrop-filter`.

---

## 5. Lapisan Latar Belakang (`BackdropScene`)

Dirender satu kali sebagai `fixed inset-0 -z-10 overflow-hidden pointer-events-none select-none bg-[var(--bg)]`:

1. **Tiga Sumber Cahaya Lembut (Ambient Light Spheres)**:
   - Lingkaran solid dengan `filter: blur(90px)` (bukan radial gradient CSS) agar transisi warna di balik kaca tampak organik:
     - Bola A (kiri atas `-top-24 -left-16`, ukuran `38vw`, min `280px`): `#64d2ff`, opasitas `0.34`, animasi drift `48s ease-in-out infinite` (`translate3d(6vw, 4vh, 0)`).
     - Bola B (kanan tengah `top-[28vh] right-[-10vw]`, ukuran `36vw`, min `260px`): `#4ade80`, opasitas `0.28`, animasi drift `54s ease-in-out infinite` (`translate3d(-5vw, 6vh, 0)`).
     - Bola C (bawah tengah `bottom-[-18vh] left-[24vw]`, ukuran `40vw`, min `280px`): `#e879f9`, opasitas `0.30`, animasi drift `44s ease-in-out infinite` (`translate3d(4vw, -5vh, 0)`).
   - Pada `prefers-reduced-motion: reduce` atau Mode Presenter, animasi drift dimatikan (`animation: none`).
2. **Pola Struktural Samar (Faint Architectural Layer)**:
   - Konten domain aplikasi (misal grid raksasa tipis, garis koordinat, atau ubin ikon berulang) diposisikan di tengah layar dengan `opacity-70`, rotasi tipis (`rotate(-8deg) scale(1.3)`), border sangat tipis (`rgba(..., 0.25)`), dan teks/simbol `text-white/15`. Lapisan ini memberi tekstur nyata saat dibiaskan oleh panel `.glass`.

---

## 6. Tata Letak, Grid, & Spasi

| Parameter | Nilai Spesifik |
|---|---|
| **Target Resolusi Utama** | Desktop `1920×1080` & Laptop `1366×768` (layar pertama Hero wajib muat di `1366×768` tanpa scroll) |
| **Max Container Width** | `max-w-7xl` (`1280px`) terpusat (`mx-auto`) |
| **Padding Horizontal Konten** | `px-4 md:px-8 sm:pr-16` (memberi ruang aman `64px` di kanan agar tidak bertabrakan dengan Progress Rail pada viewport `1366px`) |
| **Padding Vertikal Seksi** | `py-24 md:py-28` (`96px`–`112px`) dengan pemisah `border-t border-white/[0.08]` |
| **Hero Padding** | `min-h-screen flex items-center pt-20 pb-10` |
| **Gap Grid Standar** | `gap-5` (`20px`) atau `gap-6` (`24px`) untuk kartu utama; `gap-3` (`12px`) untuk daftar/item di dalam kartu |

---

## 7. Spesifikasi Komponen UI Inti

### 7.1 Floating Top Navbar (`Nav`)
- **Posisi & Ukuran**: `fixed top-4 inset-x-0 z-40 mx-auto w-[min(1120px,calc(100%-2rem))] glass-strong rounded-full h-14 px-3 md:px-4`
- **Isi Kiri**: Judul aplikasi polos (`font-semibold tracking-[-0.02em] text-sm md:text-base text-[#f5f5f7]`), tanpa kotak logo berwarna.
- **Isi Tengah (`hidden md:flex`)**: Tautan teks antar-bagian (`rounded-full px-2.5 lg:px-3 py-1.5 text-xs lg:text-sm`). Status aktif: `bg-white/12 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]`.
- **Isi Kanan**:
  - Kontrol stepper bagian (pill `border-white/10 bg-white/5`): tombol Prev/Next + indikator indeks `font-mono-num text-xs text-white/70`.
  - Tombol aksi bulat `w-8 h-8 rounded-full border border-white/12 bg-white/5 glass-interactive` (mis. Presenter Mode, Fullscreen, Bantuan Pintasan `?`).

### 7.2 Progress Rail Samping (`ProgressRail`)
- **Posisi**: `pointer-events-none fixed right-3 md:right-5 top-1/2 -translate-y-1/2 z-30 hidden sm:flex`
- **Wadah**: `pointer-events-auto glass-pill py-3 px-2 flex flex-col items-center gap-3`
- **Titik Indikator**:
  - Aktif: `w-2 h-2 rounded-full bg-white`
  - Nonaktif: `w-1.5 h-1.5 rounded-full bg-white/30 group-hover:bg-white/70`
- **Tooltip Hover**: Muncul ke kiri titik (`absolute right-8`), gaya `glass-strong rounded-full px-2.5 py-0.5 text-xs text-white`.

### 7.3 Section Header (`SectionHeader`)
- **Baris Kicker**: `<span className="font-mono-num text-sm text-white/45">01</span> <span className="text-white/30">·</span> <span className="text-sm font-medium text-white/55">Nama Bagian</span>`
- **Judul**: `text-3xl md:text-5xl font-semibold tracking-[-0.025em] text-[#f5f5f7] leading-[1.12]`, dengan animasi *reveal* per kata (`overflow-hidden` mask + `yPercent: 110` ke `0`).
- **Subjudul**: `mt-4 max-w-3xl text-white/70 text-base md:text-lg leading-relaxed`.

### 7.4 Tombol (`Button`)
Semua varian berbentuk kapsul (`rounded-full`) dengan atribut `data-cursor="hover"`:
- **`primary`**: `bg-white text-black hover:bg-white/90` (untuk CTA utama; bisa ditambah efek *magnetic* ringan `strength = 0.25` pada desktop).
- **`secondary` / `outline`**: `glass-pill glass-interactive text-white`
- **`ghost`**: `text-white/70 hover:text-white hover:bg-white/5`
- **Ukuran**: `sm` (`px-3.5 py-1.5 text-sm`), `md` (`px-4 py-2 text-sm md:text-base`), `lg` (`px-6 py-3 text-base md:text-lg`).

### 7.5 Tab & Segmented Control (`Tabs`)
- **Wadah**: `glass-pill inline-flex flex-wrap gap-1 p-1` (`role="tablist"`, mendukung navigasi keyboard `ArrowLeft`/`ArrowRight`).
- **Tab Aktif**: `bg-white/15 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25)] rounded-full`
- **Tab Nonaktif**: `text-white/60 hover:text-white hover:bg-white/5 rounded-full`

### 7.6 Kartu (`Card`) & `Accordion`
- **Card**: `<div className="glass glass-spec p-6 md:p-7">`
- **Accordion**: Wadah `.glass overflow-hidden`, tombol pemicu `hover:bg-white/5`, pemisah isi `border-t border-white/10`.

### 7.7 Input, Search, & Select (`Filters`)
- **Input / Search**: `rounded-full border border-white/10 bg-white/5 px-4 py-2 text-sm text-white placeholder:text-white/40 focus:border-white/40 focus:outline-none`
- **Select**: Sama seperti input, ditambah `[&>option]:bg-[#1c1d22] [&>option]:text-white` agar dropdown native tetap terbaca di Windows/Chrome.

### 7.8 Modal Dialog (`ElementModal` / `ShortcutHelp`)
- **Backdrop**: `fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 pt-20 overflow-y-auto` (**tanpa** `backdrop-blur` pada overlay agar modal itu sendiri yang melakukan blur terhadap konten di belakangnya).
- **Kontainer Dialog**: `glass-strong rounded-[28px] p-6`, transisi Framer Motion (`opacity: 0 -> 1`, `scale: 0.96 -> 1`, `y: 12 -> 0`, `duration: 0.18s`).
- **Aksesibilitas Modal**: Wajib *focus trap* (`Tab` / `Shift+Tab` berputar di dalam modal), fokus kembali ke elemen pemicu saat tutup, dan tertutup via `Esc` atau klik backdrop.

### 7.9 Status Badge, Level Indicator, & Progress Bar
- **Badge Level / Tag**: Netral `bg-white/[0.08] text-white/80 rounded-full px-2.5 py-1 text-xs` dengan titik indikator `w-1.5 h-1.5 rounded-full` (`bg-emerald-400` / `bg-amber-400` / `bg-rose-400`).
- **Progress Bar**: Track `h-1.5 rounded-full bg-white/10 overflow-hidden`, fill solid `h-full bg-white transition-all duration-300` (tanpa gradien).

---

## 8. Sistem Motion, Scroll, & Kursor

1. **Smooth Scroll (Lenis + GSAP ScrollTrigger)**:
   - Tanpa *scroll-jacking* dan tanpa *snap* paksa.
   - `Lenis` (`duration: 1.05`, `smoothWheel: true`) disinkronkan lewat `gsap.ticker` dan `lenis.on('scroll', ScrollTrigger.update)`.
   - Otomatis dimatikan ketika `prefers-reduced-motion: reduce` atau Mode Presenter aktif.
2. **Preloader Minimal**:
   - Latar solid `var(--bg)`, garis progres tipis `w-40 h-0.5 rounded-full bg-white/10` dengan isi `bg-white/80` dan persentase mono di bawahnya (durasi maks ~`0.9s`–`1.1s`, dilewati saat *reduced motion*).
3. **Custom Cursor (Desktop Non-Touch)**:
   - Titik pusat `w-1.5 h-1.5 rounded-full bg-white` + cincin pengikut `w-[30px] h-[30px] rounded-full border` (lerp `0.2` per frame).
   - Saat melayang di atas elemen interaktif (`a, button, [role="tab"], [data-cursor="hover"], input, select`), cincin membesar `scale(1.55)` dan border menjadi `rgba(255,255,255,0.92)`.
   - Nonaktif otomatis pada `(pointer: coarse)`, *reduced motion*, dan Mode Presenter.
4. **Hanya Animasi GPU-Composited**:
   - Hanya menganimasikan `transform` dan `opacity` untuk menjaga `60fps`.
   - Animasi canvas 2D/3D (mis. stage interaktif di Hero) wajib berhenti (`IntersectionObserver` + `visibilitychange`) saat keluar viewport atau tab tidak aktif.

---

## 9. Navigasi Keyboard & Aksesibilitas

- **Focus Ring Konsisten**: `:focus-visible` memakai `outline: 2px solid var(--accent); outline-offset: 3px; border-radius: 8px;`.
- **Pintasan Global** (diabaikan saat fokus berada di `INPUT`, `TEXTAREA`, `SELECT`, atau `contentEditable`):
  - `↑` / `↓` atau `PageUp` / `PageDown`: pindah antar-bagian utama.
  - `←` / `→`: pindah sub-slide / tab di bagian aktif (atau item di dalam modal yang terbuka).
  - `Home` / `End`: lompat ke bagian paling awal / paling akhir.
  - `F`: toggle layar penuh (`requestFullscreen` / `exitFullscreen`).
  - `?`: buka/tutup modal bantuan pintasan.
  - `Esc`: tutup modal aktif.
- **Deep Link URL**: Setiap perpindahan bagian menyinkronkan `window.location.hash` via `history.replaceState` dan otomatis menggulir ke hash saat halaman dimuat pertama kali.

---

## 10. Checklist Audit Desain (Sebelum Rilis)

- [ ] Tidak ada `bg-gradient-*`, `bg-clip-text`, atau `shadow-[0_0_...]` dekoratif di komponen UI.
- [ ] Seluruh kontainer kaca memakai `.glass` / `.glass-strong` / `.glass-pill`, dan elemen di dalamnya memakai `.glass-inset` (tanpa double `backdrop-filter`).
- [ ] Terdapat konten nyata + cahaya lembut di balik kaca (`BackdropScene`) sehingga efek pembiasan terlihat jelas.
- [ ] Layout Hero muat pada viewport `1366×768` tanpa scroll dan tanpa tumpang-tindih dengan floating navbar (`top-4`, `h-14`) maupun rail kanan (`sm:pr-16`).
- [ ] Seluruh elemen interaktif dapat diakses lewat keyboard, memiliki `aria-label` yang jelas, dan menghormati `prefers-reduced-motion`.
