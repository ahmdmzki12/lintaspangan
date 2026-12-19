import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { X } from "lucide-react";

interface SpatialChromeContextValue {
  presenter: boolean;
  togglePresenter: () => void;
  fullscreen: boolean;
  toggleFullscreen: () => void;
  helpOpen: boolean;
  openHelp: () => void;
  closeHelp: () => void;
}

const SpatialChromeContext = createContext<SpatialChromeContextValue>({
  presenter: false,
  togglePresenter: () => undefined,
  fullscreen: false,
  toggleFullscreen: () => undefined,
  helpOpen: false,
  openHelp: () => undefined,
  closeHelp: () => undefined,
});

export function useSpatialChrome() {
  return useContext(SpatialChromeContext);
}

function isEditableElement(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
  return target.isContentEditable;
}

export function SpatialChromeProvider({ children }: { children: React.ReactNode }) {
  const [presenter, setPresenter] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const returnFocusRef = useRef<HTMLElement | null>(null);
  const modalRef = useRef<HTMLDivElement | null>(null);

  const togglePresenter = useCallback(() => {
    setPresenter((prev) => !prev);
  }, []);

  const toggleFullscreen = useCallback(() => {
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.().catch(() => undefined);
    } else {
      document.exitFullscreen?.().catch(() => undefined);
    }
  }, []);

  const openHelp = useCallback(() => {
    returnFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setHelpOpen(true);
  }, []);

  const closeHelp = useCallback(() => {
    setHelpOpen(false);
    window.setTimeout(() => {
      returnFocusRef.current?.focus();
    }, 0);
  }, []);

  useEffect(() => {
    document.documentElement.classList.toggle("presenter", presenter);
  }, [presenter]);

  useEffect(() => {
    const onFullscreenChange = () => {
      setFullscreen(Boolean(document.fullscreenElement));
    };
    document.addEventListener("fullscreenchange", onFullscreenChange);
    return () => document.removeEventListener("fullscreenchange", onFullscreenChange);
  }, []);

  // Global 1-listener specular highlight tracking for .glass-spec cards
  useEffect(() => {
    const onPointerMove = (e: PointerEvent) => {
      if (!(e.target instanceof Element)) return;
      const specEl = e.target.closest<HTMLElement>(".glass-spec");
      if (!specEl) return;
      const rect = specEl.getBoundingClientRect();
      specEl.style.setProperty("--mx", `${e.clientX - rect.left}px`);
      specEl.style.setProperty("--my", `${e.clientY - rect.top}px`);
    };
    window.addEventListener("pointermove", onPointerMove, { passive: true });
    return () => window.removeEventListener("pointermove", onPointerMove);
  }, []);

  // Global keyboard shortcuts (F, ?, Esc)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && helpOpen) {
        e.preventDefault();
        closeHelp();
        return;
      }
      if (isEditableElement(e.target)) return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;

      if (e.key === "?") {
        e.preventDefault();
        if (helpOpen) closeHelp();
        else openHelp();
      } else if (e.key.toLowerCase() === "f") {
        e.preventDefault();
        toggleFullscreen();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [helpOpen, closeHelp, openHelp, toggleFullscreen]);

  // Focus trap inside ShortcutHelpModal
  useEffect(() => {
    if (!helpOpen || !modalRef.current) return;
    const container = modalRef.current;
    const focusables = Array.from(
      container.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])'
      )
    );
    focusables[0]?.focus();

    const trap = (e: KeyboardEvent) => {
      if (e.key !== "Tab" || focusables.length === 0) return;
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    container.addEventListener("keydown", trap);
    return () => container.removeEventListener("keydown", trap);
  }, [helpOpen]);

  return (
    <SpatialChromeContext.Provider
      value={{
        presenter,
        togglePresenter,
        fullscreen,
        toggleFullscreen,
        helpOpen,
        openHelp,
        closeHelp,
      }}
    >
      {children}

      {helpOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="shortcut-help-title"
          onClick={(e) => {
            if (e.target === e.currentTarget) closeHelp();
          }}
          className="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-black/50 p-4 pt-20"
        >
          <div ref={modalRef} className="glass-strong w-full max-w-md rounded-[28px] p-6">
            <div className="flex items-center justify-between gap-3">
              <div>
                <p className="font-mono-num text-xs text-white/45">NAVIGASI KEYBOARD</p>
                <h2
                  id="shortcut-help-title"
                  className="mt-1 text-xl font-semibold tracking-[-0.02em] text-[#f5f5f7]"
                >
                  Pintasan Layar &amp; Presenter
                </h2>
              </div>
              <button
                type="button"
                onClick={closeHelp}
                aria-label="Tutup dialog pintasan"
                className="glass-interactive flex h-8 w-8 items-center justify-center rounded-full border border-white/12 bg-white/5 text-white/80"
              >
                <X className="h-4 w-4" aria-hidden="true" />
              </button>
            </div>

            <div className="mt-5 flex flex-col gap-2.5">
              {[
                { keys: "↑ / ↓", desc: "Berpindah antar bagian pada halaman utama" },
                { keys: "← / →", desc: "Mengganti mode pada pratinjau interaktif" },
                { keys: "Home / End", desc: "Lompat ke bagian awal atau akhir" },
                { keys: "F", desc: "Aktifkan atau keluar dari layar penuh" },
                { keys: "?", desc: "Buka atau tutup panduan pintasan ini" },
                { keys: "Esc", desc: "Tutup dialog atau menu aktif" },
              ].map((row) => (
                <div
                  key={row.keys}
                  className="glass-inset flex items-center justify-between gap-4 px-3.5 py-2.5"
                >
                  <span className="text-sm text-[var(--text-secondary)]">{row.desc}</span>
                  <kbd className="font-mono-num shrink-0 rounded-full bg-white/[0.08] px-2.5 py-1 text-xs font-semibold text-[#f5f5f7]">
                    {row.keys}
                  </kbd>
                </div>
              ))}
            </div>

            <div className="mt-5 flex items-center justify-between gap-3 border-t border-white/[0.08] pt-4">
              <span className="text-xs text-[var(--text-muted)]">
                Mode Presenter: {presenter ? "Aktif (115%)" : "Normal"}
              </span>
              <button
                type="button"
                onClick={togglePresenter}
                className="glass-pill glass-interactive px-3.5 py-1.5 text-xs font-semibold text-white"
              >
                {presenter ? "Matikan Presenter" : "Aktifkan Presenter"}
              </button>
            </div>
          </div>
        </div>
      )}
    </SpatialChromeContext.Provider>
  );
}
