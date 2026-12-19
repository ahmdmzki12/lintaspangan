import { type ComponentType, useEffect, useRef, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import {
  Check,
  ChevronDown,
  CloudRain,
  Copy,
  HelpCircle,
  LayoutDashboard,
  LogOut,
  Menu,
  Monitor,
  Navigation,
  PackageCheck,
  Users,
  X,
} from "lucide-react";
import ReceiptRpIcon from "./ReceiptRpIcon";
import { logoutRequest } from "../../api/client";
import { useTenantInfo } from "../../api/queries";
import { useAuthStore } from "../../stores/useAuthStore";
import { useCartStore } from "../../stores/useCartStore";
import { useRoutePlanStore } from "../../stores/useRoutePlanStore";
import BrandIcon from "../BrandIcon";
import { useSpatialChrome } from "../spatial/SpatialChrome";
import { COPY, type LangCode } from "./dashboardData";

export type LintasNavTab =
  | "dasbor"
  | "cuaca"
  | "alokasi"
  | "keberangkatan"
  | "invoice";

interface Props {
  activeTab: LintasNavTab;
  lang: LangCode;
  onChangeLang: (lang: LangCode) => void;
}

export default function LintasTopNav({ activeTab, lang, onChangeLang }: Props) {
  const navigate = useNavigate();
  const user = useAuthStore((s) => s.user);
  const clearAuth = useAuthStore((s) => s.clear);
  const clearCart = useCartStore((s) => s.clearItems);
  const setActiveShipmentId = useRoutePlanStore((s) => s.setActiveShipmentId);
  const tenantQuery = useTenantInfo(Boolean(user));
  const { presenter, togglePresenter, openHelp } = useSpatialChrome();
  const [tenantOpen, setTenantOpen] = useState(false);
  const [copiedCode, setCopiedCode] = useState(false);
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const tenantMenuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleOutside = (event: MouseEvent) => {
      if (
        tenantMenuRef.current &&
        !tenantMenuRef.current.contains(event.target as Node)
      ) {
        setTenantOpen(false);
      }
    };
    document.addEventListener("mousedown", handleOutside);
    return () => document.removeEventListener("mousedown", handleOutside);
  }, []);

  const labels = COPY[lang];
  const cartCount = useCartStore((s) => s.items.length);
  const tenant = tenantQuery.data;
  const tenantCode = tenant?.code ?? user?.tenant_code ?? "LP-DEFAULT";

  const navItems: {
    key: LintasNavTab;
    to: string;
    label: string;
    Icon: ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;
    badgeCount?: number;
  }[] = [
    {
      key: "dasbor",
      to: "/dashboard",
      label: labels.navDashboard,
      Icon: LayoutDashboard,
    },
    { key: "cuaca", to: "/cuaca", label: labels.navWeather, Icon: CloudRain },
    {
      key: "alokasi",
      to: "/alokasi",
      label: labels.navAllocation,
      Icon: PackageCheck,
    },
    {
      key: "keberangkatan",
      to: "/keberangkatan",
      label: labels.navDeparture,
      Icon: Navigation,
    },
    {
      key: "invoice",
      to: "/invoice",
      label: labels.navInvoice,
      Icon: ReceiptRpIcon,
      badgeCount: cartCount,
    },
  ];

  const handleLogout = async () => {
    await logoutRequest();
    clearAuth();
    clearCart();
    setActiveShipmentId(null);
    navigate("/", { replace: true });
  };

  const copyTenantCode = async () => {
    try {
      await navigator.clipboard.writeText(tenantCode);
      setCopiedCode(true);
      window.setTimeout(() => setCopiedCode(false), 1500);
    } catch {
      /* clipboard blocked */
    }
  };

  return (
    <header className="fixed inset-x-0 top-3 z-40 px-4 md:px-8">
      <div className="mx-auto flex h-12 max-w-7xl items-center justify-between gap-4 rounded-xl border border-white/[0.09] bg-[#0d0f14]/90 px-4 backdrop-blur-md">
        {/* Brand */}
        <Link
          to="/"
          className="flex shrink-0 items-center gap-2.5 whitespace-nowrap text-sm font-semibold tracking-tight text-white"
        >
          <BrandIcon size={22} />
          <span>Lintas Pangan</span>
        </Link>

        {/* Core 5 Navigation Tabs (single-line) */}
        <nav
          className="hidden items-center gap-1 lg:flex"
          aria-label="Navigasi utama"
        >
          {navItems.map(({ key, to, label, Icon, badgeCount }) => {
            const isActive = key === activeTab;
            return (
              <Link
                key={key}
                to={to}
                className={`inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg px-2.5 py-1.5 text-xs font-medium transition-colors ${
                  isActive
                    ? "bg-white/[0.09] text-white"
                    : "text-[var(--fg-muted)] hover:bg-white/[0.04] hover:text-white"
                }`}
              >
                <Icon
                  className={`h-3.5 w-3.5 shrink-0 ${
                    isActive ? "text-[var(--accent)]" : "text-white/50"
                  }`}
                  aria-hidden="true"
                />
                <span>{label}</span>
                {badgeCount !== undefined && badgeCount > 0 && (
                  <span className="font-mono-num rounded bg-[var(--accent)] px-1.5 py-0.5 text-[10px] font-bold leading-none text-[#06131c]">
                    {badgeCount}
                  </span>
                )}
              </Link>
            );
          })}
        </nav>

        {/* Essential Right Controls: Tenant Menu + Logout */}
        <div className="flex shrink-0 items-center gap-2">
          <div ref={tenantMenuRef} className="relative">
            <button
              type="button"
              onClick={() => setTenantOpen((v) => !v)}
              title="Workspace Tenant & Pengaturan"
              className="hidden h-8 items-center gap-1.5 whitespace-nowrap rounded-lg border border-white/[0.1] bg-white/[0.03] px-2.5 text-xs text-white/90 transition-colors hover:border-white/25 sm:inline-flex"
            >
              <Users
                className="h-3.5 w-3.5 text-[var(--accent)]"
                aria-hidden="true"
              />
              <span className="font-mono-num text-[11px] font-semibold">
                {tenantCode}
              </span>
              <ChevronDown
                className="h-3 w-3 text-white/50"
                aria-hidden="true"
              />
            </button>

            {tenantOpen && (
              <div className="absolute right-0 top-full z-30 mt-2 w-72 rounded-xl border border-white/[0.1] bg-[#0d0f14]/95 p-4 shadow-2xl backdrop-blur-md">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <p className="font-mono-num text-[10px] text-[var(--fg-muted)]">
                      TENANT BERSAMA
                    </p>
                    <p className="mt-0.5 text-sm font-semibold text-white">
                      {tenant?.name ??
                        user?.tenant_name ??
                        "Koperasi Lintas Pangan"}
                    </p>
                  </div>
                  <span className="font-mono-num rounded bg-white/[0.08] px-2 py-0.5 text-[10px] text-[var(--accent)]">
                    {tenant
                      ? `${tenant.member_count}/${tenant.max_members}`
                      : "1/3"}{" "}
                    akun
                  </span>
                </div>

                <div className="mt-3 flex items-center justify-between gap-2 rounded-lg border border-white/[0.08] bg-white/[0.03] px-3 py-2">
                  <div>
                    <span className="block text-[10px] text-[var(--fg-muted)]">
                      Kode Gabung
                    </span>
                    <span className="font-mono-num text-xs font-bold text-white">
                      {tenantCode}
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={copyTenantCode}
                    className="inline-flex items-center gap-1 rounded-md border border-white/[0.1] px-2 py-1 text-[11px] text-white/90 hover:border-white/25"
                  >
                    {copiedCode ? (
                      <>
                        <Check
                          className="h-3 w-3 text-emerald-400"
                          aria-hidden="true"
                        />
                        <span>Tersalin</span>
                      </>
                    ) : (
                      <>
                        <Copy className="h-3 w-3" aria-hidden="true" />
                        <span>Salin</span>
                      </>
                    )}
                  </button>
                </div>

                {tenant?.members && tenant.members.length > 0 && (
                  <div className="mt-3 flex flex-col gap-1.5">
                    <span className="font-mono-num text-[10px] text-[var(--fg-muted)]">
                      ANGGOTA TERHUBUNG
                    </span>
                    {tenant.members.map((m) => (
                      <div
                        key={m.id}
                        className="flex items-center justify-between gap-2 rounded-lg border border-white/[0.06] bg-white/[0.02] px-2.5 py-1.5 text-xs"
                      >
                        <div className="min-w-0">
                          <p className="truncate font-medium text-white">
                            {m.name}
                          </p>
                          <p className="truncate text-[10px] text-[var(--fg-muted)]">
                            {m.email}
                          </p>
                        </div>
                        <span className="font-mono-num shrink-0 rounded bg-white/[0.07] px-1.5 py-0.5 text-[9px] uppercase text-white/75">
                          {m.role}
                        </span>
                      </div>
                    ))}
                  </div>
                )}

                {/* Secondary Preferences tucked cleanly inside popover */}
                <div className="mt-3 flex items-center justify-between border-t border-white/[0.08] pt-3">
                  <div className="inline-flex rounded-md border border-white/[0.08] p-0.5">
                    {(["ID", "EN"] as LangCode[]).map((code) => (
                      <button
                        key={code}
                        type="button"
                        onClick={() => onChangeLang(code)}
                        className={`rounded px-2 py-0.5 text-[11px] font-medium transition-colors ${
                          lang === code
                            ? "bg-white/[0.12] text-white"
                            : "text-[var(--fg-muted)] hover:text-white"
                        }`}
                      >
                        {code}
                      </button>
                    ))}
                  </div>

                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => {
                        togglePresenter();
                        setTenantOpen(false);
                      }}
                      title="Mode Presenter"
                      className={`inline-flex h-7 w-7 items-center justify-center rounded-md border transition-colors ${
                        presenter
                          ? "border-[var(--accent)]/60 bg-white/[0.1] text-[var(--accent)]"
                          : "border-white/[0.08] text-white/70 hover:text-white"
                      }`}
                    >
                      <Monitor className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setTenantOpen(false);
                        openHelp();
                      }}
                      title="Pintasan (?)"
                      className="inline-flex h-7 w-7 items-center justify-center rounded-md border border-white/[0.08] text-white/70 hover:text-white"
                    >
                      <HelpCircle className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                  </div>
                </div>
              </div>
            )}
          </div>

          <button
            type="button"
            onClick={handleLogout}
            aria-label="Keluar akun"
            title="Keluar"
            className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-lg border border-white/[0.1] px-2.5 text-xs font-medium text-white/80 transition-colors hover:border-white/25 hover:bg-white/[0.04] hover:text-white"
          >
            <LogOut className="h-3.5 w-3.5" aria-hidden="true" />
            <span className="hidden sm:inline">Keluar</span>
          </button>

          <button
            type="button"
            onClick={() => setMobileMenuOpen((v) => !v)}
            aria-label="Toggle navigasi"
            className="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-white/[0.1] text-white/80 lg:hidden"
          >
            {mobileMenuOpen ? <X size={16} /> : <Menu size={16} />}
          </button>
        </div>
      </div>

      {mobileMenuOpen && (
        <nav className="mx-auto mt-2 flex max-w-7xl flex-col gap-1 rounded-xl border border-white/[0.1] bg-[#0d0f14]/95 p-2 backdrop-blur-md lg:hidden">
          {navItems.map(({ key, to, label, Icon, badgeCount }) => {
            const isActive = key === activeTab;
            return (
              <Link
                key={key}
                to={to}
                onClick={() => setMobileMenuOpen(false)}
                className={`flex items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium ${
                  isActive
                    ? "bg-white/[0.1] text-white"
                    : "text-[var(--fg-muted)] hover:bg-white/[0.04] hover:text-white"
                }`}
              >
                <Icon
                  className={`h-4 w-4 ${
                    isActive ? "text-[var(--accent)]" : "text-white/50"
                  }`}
                  aria-hidden="true"
                />
                <span>{label}</span>
                {badgeCount !== undefined && badgeCount > 0 && (
                  <span className="font-mono-num rounded bg-[var(--accent)] px-1.5 py-0.5 text-[10px] font-bold leading-none text-[#06131c]">
                    {badgeCount}
                  </span>
                )}
              </Link>
            );
          })}
        </nav>
      )}
    </header>
  );
}
