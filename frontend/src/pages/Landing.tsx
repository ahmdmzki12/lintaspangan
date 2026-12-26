import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";
import {
  ArrowRight,
  ArrowUpRight,
  Anchor,
  CheckCircle2,
  HelpCircle,
  Layers,
  ShieldCheck,
  ThermometerSnowflake,
  TrendingUp,
  Users,
  Wind,
} from "lucide-react";
import BrandIcon from "../components/BrandIcon";
import HeroDashboardShowcase, { type ShowcaseMode } from "../components/landing/HeroDashboardShowcase";
import { BentoBand, BentoCell, BentoGrid } from "../components/spatial/BentoGrid";
import { useSpatialChrome } from "../components/spatial/SpatialChrome";
import { useAuthStore } from "../stores/useAuthStore";

const SECTIONS = [
  { id: "ringkasan", num: "01", label: "Ringkasan" },
  { id: "alur", num: "02", label: "Alur Kerja" },
  { id: "arsitektur", num: "03", label: "Kendali" },
  { id: "akses", num: "04", label: "Akses" },
] as const;

type PreviewMode = ShowcaseMode;

const METRIC_STRIP = [
  {
    value: "38 Provinsi",
    label: "42 hub pelabuhan & pasar induk aktif",
  },
  {
    value: "2 Mode",
    label: "Pre-Dispatch & In-Transit Rescue",
  },
  {
    value: "33 Komoditas",
    label: "Bapanas + PIHPS BI dalam 7 kategori",
  },
  {
    value: "BMKG Live",
    label: "Prakiraan gelombang & cuaca 72 jam",
  },
  {
    value: "HITL Escrow",
    label: "Persetujuan operator & faktur bertahap",
  },
] as const;

const WORKFLOW_STEPS = [
  {
    step: "01",
    title: "Input & Pindai Manifest",
    desc: "Pilih komoditas, tonase, suhu reefer, atau unggah foto dokumen jalan untuk ekstraksi muatan.",
  },
  {
    step: "02",
    title: "Optimasi Deterministik",
    desc: "Mesin solver Rust menghitung margin bersih per rute dengan faktor penyusutan Q10 dan tarif tol laut.",
  },
  {
    step: "03",
    title: "Persetujuan & Kontrak v1",
    desc: "Operator meninjau rekomendasi rute lalu menerbitkan kontrak muatan v1 dan faktur uang muka secara atomik.",
  },
  {
    step: "04",
    title: "Escrow & Pantau Cuaca",
    desc: "Pantau badai koridor laut via BMKG, picu mode penyelamatan in-transit, dan selesaikan pelunasan escrow.",
  },
] as const;

export default function Landing() {
  const token = useAuthStore((s) => s.token);
  const { openHelp, presenter } = useSpatialChrome();
  const [activeId, setActiveId] = useState<string>("ringkasan");
  const [previewMode, setPreviewMode] = useState<PreviewMode>("pre_dispatch");

  const scrollToSection = useCallback((id: string) => {
    const el = document.getElementById(id);
    if (!el) return;
    el.scrollIntoView({ behavior: "smooth", block: "start" });
    if (window.location.hash !== `#${id}`) {
      window.history.replaceState(null, "", `#${id}`);
    }
  }, []);

  useEffect(() => {
    const observer = new IntersectionObserver(
      (entries) => {
        const visible = entries
          .filter((entry) => entry.isIntersecting)
          .sort((a, b) => b.intersectionRatio - a.intersectionRatio);
        if (visible[0]?.target?.id) {
          const next = visible[0].target.id;
          setActiveId(next);
          if (window.location.hash !== `#${next}`) {
            window.history.replaceState(null, "", `#${next}`);
          }
        }
      },
      { rootMargin: "-24% 0px -48% 0px", threshold: [0.15, 0.4, 0.7] }
    );

    SECTIONS.forEach(({ id }) => {
      const el = document.getElementById(id);
      if (el) observer.observe(el);
    });

    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

      const idx = SECTIONS.findIndex((s) => s.id === activeId);
      if (e.key === "ArrowDown" || e.key === "PageDown") {
        e.preventDefault();
        scrollToSection(SECTIONS[Math.min(SECTIONS.length - 1, idx + 1)].id);
      } else if (e.key === "ArrowUp" || e.key === "PageUp") {
        e.preventDefault();
        scrollToSection(SECTIONS[Math.max(0, idx - 1)].id);
      } else if (e.key === "Home") {
        e.preventDefault();
        scrollToSection(SECTIONS[0].id);
      } else if (e.key === "End") {
        e.preventDefault();
        scrollToSection(SECTIONS[SECTIONS.length - 1].id);
      } else if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        setPreviewMode((m) => (m === "pre_dispatch" ? "in_transit" : "pre_dispatch"));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeId, scrollToSection]);

  return (
    <div className="relative min-h-screen text-[var(--fg)]">
      {/* Top Floating Navbar */}
      {!presenter && (
        <header className="fixed inset-x-0 top-3 z-40 px-4 md:px-8">
          <div className="mx-auto flex h-12 max-w-7xl items-center justify-between rounded-xl border border-white/[0.09] bg-[#0d0f14]/90 px-4 backdrop-blur-md">
            <Link
              to="/"
              className="flex items-center gap-2.5 text-sm font-semibold tracking-tight text-white"
            >
              <BrandIcon size={22} />
              <span>Lintas Pangan</span>
            </Link>

            <nav
              aria-label="Navigasi landing"
              className="hidden items-center gap-1 md:flex"
            >
              {SECTIONS.map((sec) => {
                const isActive = activeId === sec.id;
                return (
                  <button
                    key={sec.id}
                    type="button"
                    onClick={() => scrollToSection(sec.id)}
                    className={`rounded-lg px-2.5 py-1 text-xs font-medium transition-colors ${
                      isActive
                        ? "bg-white/[0.08] text-white"
                        : "text-[var(--fg-muted)] hover:text-white"
                    }`}
                  >
                    <span className="font-mono-num mr-1.5 text-[10px] text-[var(--accent)]">
                      {sec.num}
                    </span>
                    {sec.label}
                  </button>
                );
              })}
            </nav>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={openHelp}
                aria-label="Pintasan keyboard"
                className="hidden h-8 w-8 items-center justify-center rounded-lg border border-white/[0.08] text-[var(--fg-muted)] transition-colors hover:border-white/20 hover:text-white sm:inline-flex"
              >
                <HelpCircle className="h-3.5 w-3.5" />
              </button>

              {token ? (
                <Link
                  to="/dashboard"
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 text-xs font-semibold text-[#06131c] transition-opacity hover:opacity-90"
                >
                  Workspace
                  <ArrowUpRight className="h-3.5 w-3.5" />
                </Link>
              ) : (
                <>
                  <Link
                    to="/login"
                    className="inline-flex h-8 items-center rounded-lg border border-white/[0.1] px-3 text-xs font-medium text-white/90 transition-colors hover:border-white/25 hover:bg-white/[0.04]"
                  >
                    Masuk
                  </Link>
                  <Link
                    to="/register"
                    className="inline-flex h-8 items-center gap-1 rounded-lg bg-[var(--accent)] px-3 text-xs font-semibold text-[#06131c] transition-opacity hover:opacity-90"
                  >
                    Daftar
                    <ArrowRight className="h-3.5 w-3.5" />
                  </Link>
                </>
              )}
            </div>
          </div>
        </header>
      )}

      {/* Right Progress Rail */}
      {!presenter && (
        <aside
          aria-label="Indikator seksi"
          className="fixed right-3 top-1/2 z-30 hidden -translate-y-1/2 flex-col items-end gap-2 xl:flex"
        >
          {SECTIONS.map((sec) => {
            const isActive = activeId === sec.id;
            return (
              <button
                key={sec.id}
                type="button"
                onClick={() => scrollToSection(sec.id)}
                className="group flex items-center gap-2 py-0.5 text-right"
              >
                <span
                  className={`font-mono-num text-[10px] tracking-wider transition-opacity ${
                    isActive
                      ? "text-white opacity-100"
                      : "text-[var(--fg-muted)] opacity-0 group-hover:opacity-80"
                  }`}
                >
                  {sec.num}
                </span>
                <span
                  className={`block rounded-[1px] transition-all ${
                    isActive
                      ? "h-4 w-1.5 bg-[var(--accent)]"
                      : "h-1.5 w-1.5 border border-white/25 bg-transparent group-hover:border-white/60"
                  }`}
                />
              </button>
            );
          })}
        </aside>
      )}

      <main className="pt-20">
        {/* SECTION 01: HERO BENTO + DASHBOARD SHOWCASE */}
        <BentoBand id="ringkasan">
          <BentoGrid className="grid-cols-1">
            {/* Hero Intro Cell */}
            <BentoCell className="flex flex-col justify-between gap-6 p-6 sm:p-8 lg:flex-row lg:items-end lg:p-10">
              <div className="max-w-3xl">
                <div className="inline-flex items-center gap-2 rounded-md border border-white/[0.1] bg-white/[0.03] px-2.5 py-1 text-[11px] font-medium tracking-wide text-[var(--fg-muted)]">
                  <span className="h-1.5 w-1.5 rounded-full bg-[var(--accent)]" />
                  <span className="font-mono-num text-white/80">01</span>
                  <span>ORCHESTRATOR MUATAN PANGAN NUSANTARA</span>
                </div>

                <h1 className="mt-5 text-3xl font-semibold leading-[1.1] tracking-tight text-white sm:text-[2.75rem] lg:text-[3.1rem]">
                  Arahkan pangan segar ke pelabuhan paling menguntungkan.
                </h1>

                <p className="mt-4 max-w-2xl text-sm leading-relaxed text-[var(--fg-muted)] sm:text-[15px]">
                  Lintas Pangan memadukan prakiraan cuaca maritim BMKG, indeks
                  harga pangan antar-pulau (Bapanas + PIHPS BI), dan model susut
                  rantai dingin Q10 dalam satu command center.
                </p>
              </div>

              <div className="flex shrink-0 flex-wrap items-center gap-3">
                {token ? (
                  <Link
                    to="/dashboard"
                    className="inline-flex h-10 items-center gap-2 rounded-lg bg-[var(--accent)] px-4 text-sm font-semibold text-[#06131c] transition-opacity hover:opacity-90"
                  >
                    Buka Command Center
                    <ArrowRight className="h-4 w-4" />
                  </Link>
                ) : (
                  <>
                    <Link
                      to="/login"
                      className="inline-flex h-10 items-center gap-2 rounded-lg bg-[var(--accent)] px-4 text-sm font-semibold text-[#06131c] transition-opacity hover:opacity-90"
                    >
                      Masuk ke Portal
                      <ArrowRight className="h-4 w-4" />
                    </Link>
                    <Link
                      to="/register"
                      className="inline-flex h-10 items-center gap-2 rounded-lg border border-white/[0.12] bg-white/[0.02] px-4 text-sm font-medium text-white transition-colors hover:border-white/25 hover:bg-white/[0.05]"
                    >
                      Buat Akun Tenant
                    </Link>
                  </>
                )}

                <button
                  type="button"
                  onClick={() => scrollToSection("alur")}
                  className="inline-flex h-10 items-center gap-1.5 px-2 text-xs font-medium text-[var(--fg-muted)] transition-colors hover:text-white"
                >
                  Lihat alur kerja
                  <ArrowUpRight className="h-3.5 w-3.5" />
                </button>
              </div>
            </BentoCell>

            {/* Hero Full-Width Dashboard Showcase */}
            <BentoCell elevated className="p-3 sm:p-5 lg:p-6">
              <HeroDashboardShowcase mode={previewMode} onChangeMode={setPreviewMode} />
            </BentoCell>
          </BentoGrid>
        </BentoBand>

        {/* ARCHITECTURAL SPACER SHOWING VERTICAL RAILS */}
        <div className="mx-auto h-10 max-w-7xl px-4 md:px-8">
          <div className="h-full border-x border-white/[0.08]" />
        </div>

        {/* 5-COLUMN METRIC BENTO STRIP (Matched to clean reference layout) */}
        <BentoBand>
          <BentoGrid className="grid-cols-2 sm:grid-cols-3 lg:grid-cols-5">
            {METRIC_STRIP.map((item, idx) => (
              <BentoCell
                key={item.value}
                className={`flex flex-col justify-center px-6 py-7 sm:py-9 ${
                  idx === METRIC_STRIP.length - 1
                    ? "col-span-2 sm:col-span-2 lg:col-span-1"
                    : ""
                }`}
              >
                <div className="text-xl font-semibold tracking-tight text-white sm:text-2xl">
                  {item.value}
                </div>
                <p className="mt-1.5 text-xs leading-snug text-[var(--fg-muted)]">
                  {item.label}
                </p>
              </BentoCell>
            ))}
          </BentoGrid>
        </BentoBand>

        <div className="mx-auto h-12 max-w-7xl px-4 md:px-8">
          <div className="h-full border-x border-white/[0.08]" />
        </div>

        {/* SECTION 02: ALUR KERJA BENTO */}
        <BentoBand id="alur">
          {/* Header Row */}
          <div className="flex flex-col justify-between gap-4 border-b border-white/[0.08] bg-[var(--bg)] px-6 py-6 sm:flex-row sm:items-end sm:px-8">
            <div>
              <span className="font-mono-num text-[11px] uppercase tracking-wider text-[var(--accent)]">
                02 · ALUR OPERASIONAL TERPADU
              </span>
              <h2 className="mt-1.5 text-2xl font-semibold tracking-tight text-white">
                Dari pemindaian manifest hingga pelunasan escrow.
              </h2>
            </div>
            <p className="max-w-md text-xs leading-relaxed text-[var(--fg-muted)]">
              Satu sistem yang menyambungkan alokasi komoditas, penerbitan
              kontrak versi, faktur DP, hingga penyesuaian rute saat pelayaran.
            </p>
          </div>

          {/* 2-Column Mode Bento */}
          <BentoGrid className="grid-cols-1 lg:grid-cols-12">
            <BentoCell className="p-6 sm:p-8 lg:col-span-6">
              <div className="flex items-center justify-between">
                <span className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--accent)]">
                  <Anchor className="h-3.5 w-3.5" />
                  Mode 1 · Pre-Dispatch
                </span>
                <span className="font-mono-num text-[11px] text-[var(--fg-muted)]">
                  SEBELUM BERLAYAR
                </span>
              </div>
              <h3 className="mt-3 text-lg font-semibold text-white">
                Alokasi Pasar & Kontrak Muatan
              </h3>
              <p className="mt-2 text-xs leading-relaxed text-[var(--fg-muted)]">
                Simulasikan selisih harga antar-pulau, biaya kapal reefer, dan
                susut biologis sebelum barang meninggalkan gudang asal.
                Persetujuan operator otomatis menerbitkan Kontrak v1 dan tagihan
                DP.
              </p>
            </BentoCell>

            <BentoCell elevated className="p-6 sm:p-8 lg:col-span-6">
              <div className="flex items-center justify-between">
                <span className="inline-flex items-center gap-1.5 text-xs font-medium text-white">
                  <Wind className="h-3.5 w-3.5 text-[var(--accent)]" />
                  Mode 2 · In-Transit Rescue
                </span>
                <span className="font-mono-num text-[11px] text-[var(--fg-muted)]">
                  SAAT PELAYARAN
                </span>
              </div>
              <h3 className="mt-3 text-lg font-semibold text-white">
                Penyelamatan Muatan Akibat Cuaca Ekstrem
              </h3>
              <p className="mt-2 text-xs leading-relaxed text-[var(--fg-muted)]">
                Ketika gelombang tinggi menunda kapal dan mengancam masa simpan,
                agen menghitung ulang pengalihan ke pelabuhan terdekat, merevisi
                kontrak ke versi berikutnya, dan menjaga margin koperasi.
              </p>
            </BentoCell>
          </BentoGrid>

          {/* 4-Step Hairline Subgrid */}
          <BentoGrid className="grid-cols-1 border-t border-white/[0.08] sm:grid-cols-2 lg:grid-cols-4">
            {WORKFLOW_STEPS.map((item) => (
              <BentoCell key={item.step} className="p-6">
                <span className="font-mono-num text-xs font-semibold text-[var(--accent)]">
                  {item.step}
                </span>
                <h4 className="mt-2.5 text-sm font-semibold text-white">
                  {item.title}
                </h4>
                <p className="mt-1.5 text-xs leading-relaxed text-[var(--fg-muted)]">
                  {item.desc}
                </p>
              </BentoCell>
            ))}
          </BentoGrid>
        </BentoBand>

        <div className="mx-auto h-12 max-w-7xl px-4 md:px-8">
          <div className="h-full border-x border-white/[0.08]" />
        </div>

        {/* SECTION 03: KENDALI & ARSITEKTUR */}
        <BentoBand id="arsitektur">
          <div className="border-b border-white/[0.08] bg-[var(--bg)] px-6 py-6 sm:px-8">
            <span className="font-mono-num text-[11px] uppercase tracking-wider text-[var(--accent)]">
              03 · KENDALI & AKUNTABILITAS
            </span>
            <h2 className="mt-1.5 text-2xl font-semibold tracking-tight text-white">
              Dirancang untuk keputusan logistik nyata, bukan kotak hitam.
            </h2>
          </div>

          <BentoGrid className="grid-cols-1 md:grid-cols-3">
            <BentoCell className="p-6 sm:p-8">
              <TrendingUp className="h-4 w-4 text-[var(--accent)]" />
              <h3 className="mt-4 text-base font-semibold text-white">
                Solver Deterministik
              </h3>
              <p className="mt-2 text-xs leading-relaxed text-[var(--fg-muted)]">
                Angka margin bersih, tarif angkut, dan persentase susut
                dihitung eksplisit di backend Rust dengan kurva Q10 — dapat
                diaudit per baris manifest.
              </p>
            </BentoCell>

            <BentoCell elevated className="p-6 sm:p-8">
              <Users className="h-4 w-4 text-[var(--accent)]" />
              <h3 className="mt-4 text-base font-semibold text-white">
                Shared Tenant (Maks. 3 Akun)
              </h3>
              <p className="mt-2 text-xs leading-relaxed text-[var(--fg-muted)]">
                Satu entitas koperasi atau eksportir dapat berbagi 1 workspace
                operasional hingga 3 akun operator sekaligus — semua kontrak,
                rute, dan faktur tersinkron.
              </p>
            </BentoCell>

            <BentoCell className="p-6 sm:p-8">
              <ShieldCheck className="h-4 w-4 text-[var(--accent)]" />
              <h3 className="mt-4 text-base font-semibold text-white">
                Human-in-the-Loop & Ledger
              </h3>
              <p className="mt-2 text-xs leading-relaxed text-[var(--fg-muted)]">
                Tidak ada alih rute atau pencairan dana tanpa konfirmasi manusia.
                Setiap pembayaran DP maupun pelunasan tercatat jelas dalam buku
                besar escrow.
              </p>
            </BentoCell>
          </BentoGrid>
        </BentoBand>

        <div className="mx-auto h-12 max-w-7xl px-4 md:px-8">
          <div className="h-full border-x border-white/[0.08]" />
        </div>

        {/* SECTION 04: AKSES & SHARED TENANT CTA */}
        <BentoBand id="akses">
          <BentoGrid className="grid-cols-1 lg:grid-cols-12">
            <BentoCell className="p-6 sm:p-8 lg:col-span-7 lg:p-10">
              <span className="font-mono-num text-[11px] uppercase tracking-wider text-[var(--accent)]">
                04 · MULAI OPERASIONAL
              </span>
              <h2 className="mt-2 text-2xl font-semibold tracking-tight text-white sm:text-3xl">
                Siapkan workspace koperasi Anda dalam hitungan menit.
              </h2>
              <p className="mt-3 max-w-xl text-xs leading-relaxed text-[var(--fg-muted)] sm:text-sm">
                Masuk dengan akun demo untuk mencoba alur lengkap, atau daftar
                menggunakan kode tenant <code className="font-mono-num text-white">LP-DEFAULT</code>{" "}
                (maupun buat tenant baru untuk organisasi Anda sendiri).
              </p>

              <div className="mt-6 flex flex-wrap items-center gap-3">
                <Link
                  to={token ? "/dashboard" : "/login"}
                  className="inline-flex h-10 items-center gap-2 rounded-lg bg-[var(--accent)] px-4 text-sm font-semibold text-[#06131c] transition-opacity hover:opacity-90"
                >
                  {token ? "Buka Workspace" : "Masuk Sekarang"}
                  <ArrowRight className="h-4 w-4" />
                </Link>
                {!token && (
                  <Link
                    to="/register"
                    className="inline-flex h-10 items-center gap-2 rounded-lg border border-white/[0.12] px-4 text-sm font-medium text-white transition-colors hover:border-white/25 hover:bg-white/[0.04]"
                  >
                    Daftar Operator Baru
                  </Link>
                )}
              </div>
            </BentoCell>

            <BentoCell elevated className="flex flex-col justify-between p-6 sm:p-8 lg:col-span-5">
              <div>
                <div className="flex items-center justify-between border-b border-white/[0.08] pb-3">
                  <span className="text-xs font-medium text-white">
                    Ringkasan Akses Demo
                  </span>
                  <CheckCircle2 className="h-4 w-4 text-[var(--accent)]" />
                </div>

                <dl className="mt-4 space-y-3 text-xs">
                  <div className="flex items-center justify-between gap-4 border-b border-white/[0.06] pb-2.5">
                    <dt className="text-[var(--fg-muted)]">Email Demo</dt>
                    <dd className="font-mono-num text-white">
                      admin@untungsampai.id
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-4 border-b border-white/[0.06] pb-2.5">
                    <dt className="text-[var(--fg-muted)]">Kata Sandi</dt>
                    <dd className="font-mono-num text-white">demo123</dd>
                  </div>
                  <div className="flex items-center justify-between gap-4 border-b border-white/[0.06] pb-2.5">
                    <dt className="text-[var(--fg-muted)]">Kuota Tenant</dt>
                    <dd className="font-mono-num text-white">
                      Maks. 3 akun / tenant
                    </dd>
                  </div>
                </dl>
              </div>

              <div className="mt-5 flex items-center gap-2 text-[11px] text-[var(--fg-muted)]">
                <ThermometerSnowflake className="h-3.5 w-3.5 text-[var(--accent)]" />
                <span>Tekan</span>
                <kbd className="font-mono-num rounded border border-white/15 bg-white/[0.04] px-1.5 py-0.5 text-[10px] text-white">
                  ?
                </kbd>
                <span>untuk melihat seluruh pintasan keyboard</span>
              </div>
            </BentoCell>
          </BentoGrid>
        </BentoBand>

        {/* ARCHITECTURAL FOOTER */}
        <footer className="mx-auto max-w-7xl px-4 pb-10 md:px-8">
          <div className="flex flex-col justify-between gap-3 border-x border-b border-white/[0.08] px-6 py-5 text-xs text-[var(--fg-muted)] sm:flex-row sm:items-center">
            <div className="flex items-center gap-2">
              <BrandIcon size={16} />
              <span className="font-medium text-white/90">Lintas Pangan</span>
              <span className="text-white/25">·</span>
              <span>Data maritim BMKG & harga pangan nasional</span>
            </div>
            <div className="flex items-center gap-4">
              <Layers className="h-3.5 w-3.5 text-[var(--accent)]" />
              <span className="font-mono-num text-[11px]">
                v1.0 · Spatial Bento UI
              </span>
            </div>
          </div>
        </footer>
      </main>
    </div>
  );
}
