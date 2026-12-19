import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { ArrowLeft, HelpCircle, ShieldCheck, Users } from "lucide-react";
import BrandIcon from "../BrandIcon";
import { BentoBand, BentoCell, BentoGrid } from "../spatial/BentoGrid";
import { useSpatialChrome } from "../spatial/SpatialChrome";

interface LintasAuthLayoutProps {
  mode: "login" | "register";
  children: ReactNode;
}

export default function LintasAuthLayout({
  mode,
  children,
}: LintasAuthLayoutProps) {
  const { openHelp } = useSpatialChrome();
  const isLogin = mode === "login";

  return (
    <div className="relative min-h-screen text-[var(--fg)]">
      {/* Top Floating Navbar */}
      <header className="fixed inset-x-0 top-3 z-40 px-4 md:px-8">
        <div className="mx-auto flex h-12 max-w-7xl items-center justify-between rounded-xl border border-white/[0.09] bg-[#0d0f14]/90 px-4 backdrop-blur-md">
          <div className="flex items-center gap-3">
            <Link
              to="/"
              className="flex items-center gap-2.5 text-sm font-semibold tracking-tight text-white"
            >
              <BrandIcon size={22} />
              <span>Lintas Pangan</span>
            </Link>
            <span className="hidden text-white/20 sm:inline">/</span>
            <span className="hidden text-xs text-[var(--fg-muted)] sm:inline">
              {isLogin ? "Masuk Operator" : "Registrasi Tenant"}
            </span>
          </div>

          <div className="flex items-center gap-2">
            <Link
              to="/"
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-white/[0.08] px-2.5 text-xs font-medium text-[var(--fg-muted)] transition-colors hover:border-white/20 hover:text-white"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              Beranda
            </Link>

            <button
              type="button"
              onClick={openHelp}
              aria-label="Pintasan keyboard"
              className="hidden h-8 w-8 items-center justify-center rounded-lg border border-white/[0.08] text-[var(--fg-muted)] transition-colors hover:border-white/20 hover:text-white sm:inline-flex"
            >
              <HelpCircle className="h-3.5 w-3.5" />
            </button>

            <Link
              to={isLogin ? "/register" : "/login"}
              className="inline-flex h-8 items-center rounded-lg bg-white/[0.08] px-3 text-xs font-medium text-white transition-colors hover:bg-white/[0.14]"
            >
              {isLogin ? "Daftar" : "Masuk"}
            </Link>
          </div>
        </div>
      </header>

      {/* Main Centered Bento Auth Frame */}
      <main className="flex min-h-screen flex-col justify-center pb-10 pt-20">
        <BentoBand>
          <BentoGrid className="grid-cols-1 lg:grid-cols-12">
            {/* Left Editorial & Telemetry Bento Cell */}
            <BentoCell className="hidden flex-col justify-between p-8 lg:col-span-6 lg:flex xl:p-10">
              <div>
                <div className="inline-flex items-center gap-2 rounded-md border border-white/[0.1] bg-white/[0.03] px-2.5 py-1 text-[11px] font-medium tracking-wide text-[var(--fg-muted)]">
                  <span className="h-1.5 w-1.5 rounded-full bg-[var(--accent)]" />
                  <span>WORKSPACE TENANT TERPADU</span>
                </div>

                <h1 className="mt-5 text-2xl font-semibold leading-snug tracking-tight text-white xl:text-3xl">
                  {isLogin
                    ? "Kendalikan alokasi rute, kontrak, dan escrow dalam satu layar."
                    : "Buka ruang kerja koperasi untuk hingga 3 operator aktif."}
                </h1>

                <p className="mt-3 max-w-md text-xs leading-relaxed text-[var(--fg-muted)] xl:text-sm">
                  {isLogin
                    ? "Setiap perubahan manifest, analisis cuaca BMKG, dan persetujuan pengiriman langsung tersinkronisasi untuk seluruh akun di tenant yang sama."
                    : "Buat kode tenant baru untuk organisasi Anda, atau masukkan kode tenant yang sudah ada agar tim dapat berbagi database operasional."}
                </p>
              </div>

              {/* Embedded Hairline Bento Spec Grid */}
              <div className="mt-8">
                <BentoGrid className="grid-cols-2 border border-white/[0.08]">
                  <BentoCell elevated className="p-4">
                    <div className="flex items-center gap-2 text-[11px] text-[var(--fg-muted)]">
                      <Users className="h-3.5 w-3.5 text-[var(--accent)]" />
                      <span>Model Shared Tenant</span>
                    </div>
                    <p className="font-mono-num mt-1.5 text-sm font-semibold text-white">
                      Maks. 3 Akun / Tenant
                    </p>
                  </BentoCell>

                  <BentoCell elevated className="p-4">
                    <div className="flex items-center gap-2 text-[11px] text-[var(--fg-muted)]">
                      <ShieldCheck className="h-3.5 w-3.5 text-[var(--accent)]" />
                      <span>Otorisasi Rute</span>
                    </div>
                    <p className="font-mono-num mt-1.5 text-sm font-semibold text-white">
                      HITL & Escrow Ledger
                    </p>
                  </BentoCell>
                </BentoGrid>

                <div className="mt-3 flex items-center justify-between text-[11px] text-[var(--fg-muted)]">
                  <span>Koridor utama: SURABAYA → MAKASSAR</span>
                  <span className="font-mono-num text-white/60">
                    Kode Default: LP-DEFAULT
                  </span>
                </div>
              </div>
            </BentoCell>

            {/* Right Auth Form Bento Cell */}
            <BentoCell
              elevated
              className="flex flex-col justify-center p-6 sm:p-8 lg:col-span-6 xl:p-10"
            >
              <div className="mx-auto w-full max-w-[440px]">
                <div className="mb-6 flex items-center gap-2.5 lg:hidden">
                  <BrandIcon size={20} />
                  <span className="text-sm font-semibold text-white">
                    Lintas Pangan
                  </span>
                </div>
                {children}
              </div>
            </BentoCell>
          </BentoGrid>
        </BentoBand>
      </main>
    </div>
  );
}
