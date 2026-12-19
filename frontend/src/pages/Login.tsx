import { useState } from "react";
import type { FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { ArrowRight, Check, Eye, EyeOff, Lock, Mail } from "lucide-react";
import { loginRequest } from "../api/client";
import LintasAuthLayout from "../components/dashboard/LintasAuthLayout";
import { useAuthStore } from "../stores/useAuthStore";

export default function Login() {
  const navigate = useNavigate();
  const setSession = useAuthStore((s) => s.setSession);
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [rememberMe, setRememberMe] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [helperNotice, setHelperNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!email.trim() || !password) {
      setError("Masukkan email kerja dan kata sandi.");
      return;
    }
    setBusy(true);
    setError(null);
    setHelperNotice(null);
    try {
      const session = await loginRequest(email.trim(), password, rememberMe);
      setSession(session.token, session.user, rememberMe);
      navigate("/dashboard", { replace: true });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal masuk. Periksa kembali kredensial Anda.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <LintasAuthLayout mode="login">
      <form onSubmit={submit} className="flex w-full flex-col gap-5">
        <div className="flex flex-col items-start gap-2">
          <div className="flex items-center gap-2 text-xs">
            <span className="font-mono-num text-white/45">01</span>
            <span className="text-white/30">·</span>
            <span className="font-medium uppercase tracking-[0.12em] text-[var(--accent)]">
              Akses Operator
            </span>
          </div>
          <h2 className="text-2xl font-semibold tracking-[-0.025em] text-[#f5f5f7] sm:text-3xl">
            Masuk ke akun
          </h2>
          <p className="text-sm leading-relaxed text-[var(--text-secondary)]">
            Gunakan akun kerja untuk membuka dasbor pengiriman dan kendali muatan.
          </p>
        </div>

        <label className="flex w-full flex-col gap-2">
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

        <label className="flex w-full flex-col gap-2">
          <span className="text-xs font-medium text-white/80">Kata sandi</span>
          <div className="flex w-full items-center gap-2.5 rounded-full border border-white/10 bg-white/5 px-4 py-2.5 transition-colors focus-within:border-white/40">
            <Lock className="h-4 w-4 shrink-0 text-white/45" aria-hidden="true" />
            <input
              type={showPassword ? "text" : "password"}
              autoComplete="current-password"
              required
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Masukkan kata sandi"
              className="min-w-0 flex-1 bg-transparent text-sm text-white outline-none placeholder:text-white/40"
            />
            <button
              type="button"
              onClick={() => setShowPassword((v) => !v)}
              aria-label={showPassword ? "Sembunyikan kata sandi" : "Tampilkan kata sandi"}
              className="shrink-0 text-white/55 transition-colors hover:text-white"
            >
              {showPassword ? (
                <EyeOff className="h-4 w-4" aria-hidden="true" />
              ) : (
                <Eye className="h-4 w-4" aria-hidden="true" />
              )}
            </button>
          </div>
        </label>

        <div className="flex w-full items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => setRememberMe((v) => !v)}
            className="flex items-center gap-2"
            aria-pressed={rememberMe}
          >
            <span
              className={`flex h-[18px] w-[18px] items-center justify-center rounded-md border transition-colors ${
                rememberMe
                  ? "border-[var(--accent)] bg-[var(--accent)]/20 text-[var(--accent)]"
                  : "border-white/20 bg-white/5 text-transparent"
              }`}
            >
              <Check className="h-3 w-3" aria-hidden="true" />
            </span>
            <span className="text-xs font-medium text-[var(--text-secondary)]">Ingat saya</span>
          </button>

          <button
            type="button"
            onClick={() =>
              setHelperNotice("Hubungi admin operasional untuk reset kata sandi akun kerja Anda.")
            }
            className="text-xs font-medium text-[var(--accent)] hover:underline"
          >
            Lupa kata sandi?
          </button>
        </div>

        {error && (
          <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2.5 text-xs font-medium text-[var(--status-error)]">
            {error}
          </p>
        )}

        {helperNotice && !error && (
          <p className="glass-inset border-[var(--accent)]/30 px-3.5 py-2.5 text-xs font-medium text-[var(--accent)]">
            {helperNotice}
          </p>
        )}

        <button
          type="submit"
          disabled={busy}
          className="flex w-full items-center justify-center gap-2 rounded-full bg-white px-6 py-3 text-sm font-semibold text-black transition-colors hover:bg-white/90 disabled:opacity-60"
        >
          <span>{busy ? "Memproses…" : "Masuk"}</span>
          <ArrowRight className="h-4 w-4" aria-hidden="true" />
        </button>

        <div className="flex w-full items-center justify-center gap-1.5 border-t border-white/[0.08] pt-4 text-xs">
          <span className="text-[var(--text-secondary)]">Belum punya akun?</span>
          <Link to="/register" className="font-semibold text-[var(--accent)] hover:underline">
            Daftar operator
          </Link>
        </div>
      </form>
    </LintasAuthLayout>
  );
}
