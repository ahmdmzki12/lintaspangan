import { useState } from "react";
import type { FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { ArrowRight, Building2, KeyRound, Lock, Mail, User } from "lucide-react";
import { registerRequest } from "../api/client";
import LintasAuthLayout from "../components/dashboard/LintasAuthLayout";
import { useAuthStore } from "../stores/useAuthStore";

type WorkspaceMode = "join" | "create";

export default function Register() {
  const navigate = useNavigate();
  const setSession = useAuthStore((s) => s.setSession);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [workspaceMode, setWorkspaceMode] = useState<WorkspaceMode>("join");
  const [tenantCode, setTenantCode] = useState("LP-DEFAULT");
  const [tenantName, setTenantName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setError(null);
    if (password.length < 6) {
      setError("Kata sandi minimal 6 karakter.");
      return;
    }
    if (password !== confirm) {
      setError("Konfirmasi kata sandi tidak cocok.");
      return;
    }
    if (workspaceMode === "join" && !tenantCode.trim()) {
      setError("Masukkan kode ruang kerja koperasi (mis. LP-DEFAULT).");
      return;
    }
    setBusy(true);
    try {
      const session = await registerRequest(
        email.trim(),
        name.trim(),
        password,
        workspaceMode === "join" ? tenantCode.trim() : undefined,
        workspaceMode === "create" ? tenantName.trim() : undefined
      );
      setSession(session.token, session.user, true);
      navigate("/dashboard", { replace: true });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal mendaftar. Coba lagi.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <LintasAuthLayout mode="register">
      <form onSubmit={submit} className="flex w-full flex-col gap-4">
        <div className="flex flex-col items-start gap-2">
          <div className="flex items-center gap-2 text-xs">
            <span className="font-mono-num text-white/45">02</span>
            <span className="text-white/30">·</span>
            <span className="font-medium uppercase tracking-[0.12em] text-[var(--accent)]">
              Pendaftaran Operator
            </span>
          </div>
          <h2 className="text-2xl font-semibold tracking-[-0.025em] text-[#f5f5f7] sm:text-3xl">
            Buat akun baru
          </h2>
          <p className="text-sm leading-relaxed text-[var(--text-secondary)]">
            Satu ruang kerja koperasi dapat berbagi database hingga 3 akun operator.
          </p>
        </div>

        <label className="flex w-full flex-col gap-1.5">
          <span className="text-xs font-medium text-white/80">Nama lengkap</span>
          <div className="flex w-full items-center gap-2.5 rounded-full border border-white/10 bg-white/5 px-4 py-2.5 transition-colors focus-within:border-white/40">
            <User className="h-4 w-4 shrink-0 text-white/45" aria-hidden="true" />
            <input
              type="text"
              autoComplete="name"
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Nama operator / koperasi"
              className="min-w-0 flex-1 bg-transparent text-sm text-white outline-none placeholder:text-white/40"
            />
          </div>
        </label>

        <label className="flex w-full flex-col gap-1.5">
          <span className="text-xs font-medium text-white/80">Email kerja</span>
          <div className="flex w-full items-center gap-2.5 rounded-full border border-white/10 bg-white/5 px-4 py-2.5 transition-colors focus-within:border-white/40">
            <Mail className="h-4 w-4 shrink-0 text-white/45" aria-hidden="true" />
            <input
              type="email"
              autoComplete="email"
              required
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="nama@perusahaan.id"
              className="min-w-0 flex-1 bg-transparent text-sm text-white outline-none placeholder:text-white/40"
            />
          </div>
        </label>

        {/* Tenant Shared Workspace Mode (max 3 accounts per tenant) */}
        <div className="glass-inset flex flex-col gap-2.5 p-3.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-medium text-white/80">Ruang kerja bersama</span>
            <span className="font-mono-num text-[10px] text-[var(--accent)]">MAKS. 3 AKUN</span>
          </div>

          <div className="glass-pill grid grid-cols-2 gap-1 p-1" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={workspaceMode === "join"}
              onClick={() => setWorkspaceMode("join")}
              className={
                workspaceMode === "join"
                  ? "rounded-full bg-white/15 px-3 py-1 text-xs font-semibold text-white"
                  : "rounded-full px-3 py-1 text-xs font-medium text-white/60 hover:text-white"
              }
            >
              Gabung Kode
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={workspaceMode === "create"}
              onClick={() => setWorkspaceMode("create")}
              className={
                workspaceMode === "create"
                  ? "rounded-full bg-white/15 px-3 py-1 text-xs font-semibold text-white"
                  : "rounded-full px-3 py-1 text-xs font-medium text-white/60 hover:text-white"
              }
            >
              Buat Baru
            </button>
          </div>

          {workspaceMode === "join" ? (
            <div className="flex flex-col gap-1">
              <div className="flex w-full items-center gap-2 rounded-full border border-white/10 bg-white/5 px-3.5 py-2 focus-within:border-white/40">
                <KeyRound className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
                <input
                  type="text"
                  value={tenantCode}
                  onChange={(e) => setTenantCode(e.target.value.toUpperCase())}
                  placeholder="LP-DEFAULT"
                  aria-label="Kode ruang kerja koperasi"
                  className="font-mono-num min-w-0 flex-1 bg-transparent text-xs font-semibold uppercase text-white outline-none placeholder:text-white/40"
                />
              </div>
              <span className="text-[11px] text-[var(--text-muted)]">
                Gunakan <span className="font-mono-num text-white/75">LP-DEFAULT</span> untuk
                berbagi ruang kerja demo (hingga 3 akun).
              </span>
            </div>
          ) : (
            <div className="flex flex-col gap-1">
              <div className="flex w-full items-center gap-2 rounded-full border border-white/10 bg-white/5 px-3.5 py-2 focus-within:border-white/40">
                <Building2 className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
                <input
                  type="text"
                  value={tenantName}
                  onChange={(e) => setTenantName(e.target.value)}
                  placeholder="Nama koperasi (opsional)"
                  aria-label="Nama koperasi baru"
                  className="min-w-0 flex-1 bg-transparent text-xs text-white outline-none placeholder:text-white/40"
                />
              </div>
              <span className="text-[11px] text-[var(--text-muted)]">
                Kode koperasi baru akan dibuat otomatis untuk dibagikan ke 2 rekan lain.
              </span>
            </div>
          )}
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <label className="flex flex-col gap-1.5">
            <span className="text-xs font-medium text-white/80">Kata sandi</span>
            <div className="flex w-full items-center gap-2 rounded-full border border-white/10 bg-white/5 px-4 py-2.5 transition-colors focus-within:border-white/40">
              <Lock className="h-4 w-4 shrink-0 text-white/45" aria-hidden="true" />
              <input
                type="password"
                autoComplete="new-password"
                required
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="Min. 6 karakter"
                className="min-w-0 flex-1 bg-transparent text-sm text-white outline-none placeholder:text-white/40"
              />
            </div>
          </label>

          <label className="flex flex-col gap-1.5">
            <span className="text-xs font-medium text-white/80">Konfirmasi</span>
            <div className="flex w-full items-center gap-2 rounded-full border border-white/10 bg-white/5 px-4 py-2.5 transition-colors focus-within:border-white/40">
              <Lock className="h-4 w-4 shrink-0 text-white/45" aria-hidden="true" />
              <input
                type="password"
                autoComplete="new-password"
                required
                value={confirm}
                onChange={(e) => setConfirm(e.target.value)}
                placeholder="Ulangi sandi"
                className="min-w-0 flex-1 bg-transparent text-sm text-white outline-none placeholder:text-white/40"
              />
            </div>
          </label>
        </div>

        {error && (
          <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2.5 text-xs font-medium text-[var(--status-error)]">
            {error}
          </p>
        )}

        <button
          type="submit"
          disabled={busy}
          className="mt-1 flex w-full items-center justify-center gap-2 rounded-full bg-white px-6 py-3 text-sm font-semibold text-black transition-colors hover:bg-white/90 disabled:opacity-60"
        >
          <span>{busy ? "Memproses…" : "Daftar"}</span>
          <ArrowRight className="h-4 w-4" aria-hidden="true" />
        </button>

        <div className="flex w-full items-center justify-center gap-1.5 border-t border-white/[0.08] pt-4 text-xs">
          <span className="text-[var(--text-secondary)]">Sudah punya akun?</span>
          <Link to="/login" className="font-semibold text-[var(--accent)] hover:underline">
            Masuk
          </Link>
        </div>
      </form>
    </LintasAuthLayout>
  );
}
