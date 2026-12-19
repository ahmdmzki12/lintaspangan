import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, Search, X } from "lucide-react";

export interface LintasSelectOption {
  value: string;
  label: string;
  sublabel?: string;
  badge?: string;
  meta?: string;
  group?: string;
}

interface Props {
  value: string;
  onChange: (value: string) => void;
  options: LintasSelectOption[];
  placeholder?: string;
  ariaLabel?: string;
  iconSrc?: string;
  trailingText?: string;
  searchable?: boolean;
  searchPlaceholder?: string;
  align?: "left" | "right";
  compact?: boolean;
  className?: string;
  menuClassName?: string;
}

export default function LintasSelect({
  value,
  onChange,
  options,
  placeholder = "Pilih…",
  ariaLabel,
  trailingText,
  searchable,
  searchPlaceholder = "Cari…",
  align = "left",
  compact = false,
  className = "",
  menuClassName = "",
}: Props) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [activeGroup, setActiveGroup] = useState<string>("__ALL__");
  const [menuStyle, setMenuStyle] = useState<{
    top: number;
    left: number;
    minWidth: number;
    maxWidth: number;
  } | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);

  const selected = useMemo(
    () => options.find((o) => o.value === value) ?? options[0],
    [options, value]
  );

  const groups = useMemo(() => {
    const seen: string[] = [];
    for (const o of options) {
      if (o.group && !seen.includes(o.group)) seen.push(o.group);
    }
    return seen;
  }, [options]);

  const showSearch = searchable ?? options.length >= 7;

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return options.filter((o) => {
      if (activeGroup !== "__ALL__" && o.group !== activeGroup) return false;
      if (!q) return true;
      return (
        o.label.toLowerCase().includes(q) ||
        (o.sublabel && o.sublabel.toLowerCase().includes(q)) ||
        (o.badge && o.badge.toLowerCase().includes(q)) ||
        (o.group && o.group.toLowerCase().includes(q))
      );
    });
  }, [options, query, activeGroup]);

  const groupedSections = useMemo(() => {
    const hasGroups = groups.length > 1;
    if (!hasGroups) {
      return [{ title: null as string | null, items: filtered }];
    }
    const order: string[] = [];
    const map = new Map<string, LintasSelectOption[]>();
    for (const item of filtered) {
      const key = item.group ?? "Lainnya";
      if (!map.has(key)) {
        order.push(key);
        map.set(key, []);
      }
      map.get(key)!.push(item);
    }
    return order.map((key) => ({
      title: key,
      items: map.get(key) ?? [],
    }));
  }, [filtered, groups.length]);

  const updateMenuPosition = useCallback(() => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const widthMatch = menuClassName.match(/w-\[(\d+)px\]/);
    const desiredWidth = Math.max(
      rect.width,
      widthMatch ? Number(widthMatch[1]) : 280
    );
    const maxWidth = Math.min(vw - 16, Math.max(desiredWidth, rect.width));
    let left = align === "right" ? rect.right - maxWidth : rect.left;
    left = Math.max(8, Math.min(left, vw - maxWidth - 8));

    const estimatedHeight = 320;
    const spaceBelow = vh - rect.bottom - 12;
    const spaceAbove = rect.top - 12;
    const openUp = spaceBelow < 220 && spaceAbove > spaceBelow;
    const top = openUp
      ? Math.max(8, rect.top - Math.min(estimatedHeight, spaceAbove) - 8)
      : Math.min(vh - 120, rect.bottom + 8);

    setMenuStyle({
      top,
      left,
      minWidth: Math.min(desiredWidth, vw - 16),
      maxWidth,
    });
  }, [align, menuClassName]);

  useEffect(() => {
    if (!open) {
      setQuery("");
      setActiveGroup("__ALL__");
      setMenuStyle(null);
      return;
    }
    updateMenuPosition();
    window.addEventListener("scroll", updateMenuPosition, true);
    window.addEventListener("resize", updateMenuPosition);
    const focusTimer = showSearch
      ? window.setTimeout(() => searchRef.current?.focus(), 20)
      : undefined;
    return () => {
      window.removeEventListener("scroll", updateMenuPosition, true);
      window.removeEventListener("resize", updateMenuPosition);
      if (focusTimer !== undefined) window.clearTimeout(focusTimer);
    };
  }, [open, showSearch, updateMenuPosition]);

  useEffect(() => {
    if (!open) return;
    const onMouseDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        rootRef.current &&
        !rootRef.current.contains(target) &&
        (!menuRef.current || !menuRef.current.contains(target))
      ) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onMouseDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onMouseDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  return (
    <div ref={rootRef} className={`relative ${className}`}>
      <button
        ref={triggerRef}
        type="button"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className={`flex w-full items-center justify-between gap-2 rounded-full border bg-white/5 text-left text-[#f5f5f7] transition-colors ${
          compact ? "px-3.5 py-2 text-xs font-medium" : "px-4 py-2 text-sm font-medium"
        } ${open ? "border-white/40 bg-white/10" : "border-white/10 hover:border-white/25"}`}
      >
        <span className="flex min-w-0 flex-1 items-center gap-2">
          <span className="truncate">{selected ? selected.label : placeholder}</span>
          {selected?.badge && selected.badge !== selected.group && (
            <span className="font-mono-num shrink-0 rounded-full bg-white/[0.08] px-2 py-0.5 text-[10px] font-semibold text-white/75">
              {selected.badge}
            </span>
          )}
        </span>

        <span className="flex shrink-0 items-center gap-2">
          {(trailingText || selected?.meta) && (
            <span className="font-mono-num hidden text-[11px] text-white/60 sm:inline">
              {trailingText ?? selected?.meta}
            </span>
          )}
          <ChevronDown
            className={`h-3.5 w-3.5 shrink-0 text-white/55 transition-transform duration-150 ${
              open ? "rotate-180" : ""
            }`}
            aria-hidden="true"
          />
        </span>
      </button>

      {open &&
        menuStyle &&
        createPortal(
          <div
            ref={menuRef}
            data-lintas-select-portal="true"
            role="listbox"
            aria-label={ariaLabel}
            style={{
              position: "fixed",
              top: menuStyle.top,
              left: menuStyle.left,
              width: menuStyle.maxWidth,
              minWidth: menuStyle.minWidth,
              zIndex: 9999,
            }}
            className="overflow-hidden rounded-2xl border border-white/[0.14] bg-[#111319] p-2 shadow-[0_20px_50px_rgba(0,0,0,0.72)]"
          >
            {showSearch && (
              <div className="relative mb-2">
                <Search
                  className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-white/40"
                  aria-hidden="true"
                />
                <input
                  ref={searchRef}
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={searchPlaceholder}
                  className="w-full rounded-xl border border-white/[0.1] bg-white/[0.04] py-1.5 pl-8 pr-7 text-xs text-white outline-none placeholder:text-white/40 focus:border-white/30"
                />
                {query && (
                  <button
                    type="button"
                    aria-label="Hapus pencarian"
                    onClick={() => setQuery("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-white/45 hover:text-white"
                  >
                    <X className="h-3 w-3" />
                  </button>
                )}
              </div>
            )}

            {/* Single-row non-wrapping horizontal category tabs */}
            {groups.length > 1 && (
              <div className="mb-1.5 flex flex-nowrap items-center gap-1 overflow-x-auto border-b border-white/[0.07] pb-2 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
                <button
                  type="button"
                  onClick={() => setActiveGroup("__ALL__")}
                  className={`shrink-0 whitespace-nowrap rounded-lg px-2.5 py-1 text-[11px] font-medium transition-colors ${
                    activeGroup === "__ALL__"
                      ? "bg-[var(--accent)] text-[#06131c]"
                      : "bg-white/[0.04] text-white/70 hover:bg-white/[0.09] hover:text-white"
                  }`}
                >
                  Semua
                </button>
                {groups.map((grp) => (
                  <button
                    key={grp}
                    type="button"
                    onClick={() => setActiveGroup(grp)}
                    className={`shrink-0 whitespace-nowrap rounded-lg px-2.5 py-1 text-[11px] font-medium transition-colors ${
                      activeGroup === grp
                        ? "bg-[var(--accent)] text-[#06131c]"
                        : "bg-white/[0.04] text-white/70 hover:bg-white/[0.09] hover:text-white"
                    }`}
                  >
                    {grp}
                  </button>
                ))}
              </div>
            )}

            <div className="max-h-[268px] space-y-2 overflow-y-auto pr-0.5">
              {filtered.length === 0 ? (
                <p className="px-3 py-4 text-center text-xs text-[var(--text-muted)]">
                  Tidak ada pilihan yang cocok.
                </p>
              ) : (
                groupedSections.map((section) => (
                  <div key={section.title ?? "__flat"} className="space-y-0.5">
                    {section.title && activeGroup === "__ALL__" && (
                      <div className="sticky top-0 z-10 flex items-center justify-between bg-[#111319] px-2.5 py-1">
                        <span className="font-mono-num text-[10px] font-semibold uppercase tracking-wider text-[var(--accent)]">
                          {section.title}
                        </span>
                        <span className="font-mono-num text-[10px] text-white/35">
                          {section.items.length}
                        </span>
                      </div>
                    )}

                    {section.items.map((opt) => {
                      const isSelected = opt.value === selected?.value;
                      const showBadge = Boolean(opt.badge && opt.badge !== opt.group);
                      return (
                        <button
                          key={opt.value}
                          type="button"
                          role="option"
                          aria-selected={isSelected}
                          onClick={() => {
                            onChange(opt.value);
                            setOpen(false);
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left transition-colors ${
                            isSelected
                              ? "bg-white/[0.12] text-white"
                              : "text-white/85 hover:bg-white/[0.06] hover:text-white"
                          }`}
                        >
                          <span className="min-w-0 flex-1">
                            <span className="flex items-center gap-1.5">
                              <span
                                className={`truncate text-xs ${
                                  isSelected ? "font-semibold" : "font-medium"
                                }`}
                              >
                                {opt.label}
                              </span>
                              {showBadge && (
                                <span className="font-mono-num shrink-0 rounded-md bg-white/[0.08] px-1.5 py-0.5 text-[10px] font-semibold text-white/75">
                                  {opt.badge}
                                </span>
                              )}
                            </span>
                            {opt.sublabel && (
                              <span className="mt-0.5 block truncate text-[11px] text-[var(--text-secondary)]">
                                {opt.sublabel}
                              </span>
                            )}
                          </span>

                          <span className="flex shrink-0 items-center gap-2">
                            {opt.meta && (
                              <span className="font-mono-num text-[11px] text-white/60">
                                {opt.meta}
                              </span>
                            )}
                            {isSelected && (
                              <Check
                                className="h-3.5 w-3.5 text-[var(--accent)]"
                                aria-hidden="true"
                              />
                            )}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                ))
              )}
            </div>
          </div>,
          document.body
        )}
    </div>
  );
}
