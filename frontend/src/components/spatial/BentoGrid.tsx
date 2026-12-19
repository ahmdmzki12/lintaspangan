import type { ReactNode } from "react";

interface BentoBandProps {
  children: ReactNode;
  className?: string;
  innerClassName?: string;
  /** Overlap previous band's bottom border by 1px so stacked bands keep crisp single hairlines. */
  flushTop?: boolean;
  /** Render the 4 architectural square corner nodes (`□`) at rail intersections. */
  nodes?: boolean;
  id?: string;
}

/**
 * Full-bleed horizontal hairline band aligned to the central `max-w-7xl` vertical guide rails,
 * with small square corner intersection nodes (`□`) where rails meet.
 */
export function BentoBand({
  children,
  className = "",
  innerClassName = "",
  flushTop = false,
  nodes = true,
  id,
}: BentoBandProps) {
  return (
    <section
      id={id}
      className={`relative w-full border-y border-white/[0.08] ${
        flushTop ? "-mt-px" : ""
      } ${className}`}
    >
      <div className="mx-auto w-full max-w-7xl px-4 md:px-8">
        <div
          className={`relative border-x border-white/[0.08] ${innerClassName}`}
        >
          {nodes && (
            <>
              <span
                aria-hidden="true"
                className="pointer-events-none absolute -left-[4.5px] -top-[4.5px] z-20 h-2 w-2 rounded-[1.5px] border border-white/25 bg-[var(--bg)]"
              />
              <span
                aria-hidden="true"
                className="pointer-events-none absolute -right-[4.5px] -top-[4.5px] z-20 h-2 w-2 rounded-[1.5px] border border-white/25 bg-[var(--bg)]"
              />
              <span
                aria-hidden="true"
                className="pointer-events-none absolute -bottom-[4.5px] -left-[4.5px] z-20 h-2 w-2 rounded-[1.5px] border border-white/25 bg-[var(--bg)]"
              />
              <span
                aria-hidden="true"
                className="pointer-events-none absolute -bottom-[4.5px] -right-[4.5px] z-20 h-2 w-2 rounded-[1.5px] border border-white/25 bg-[var(--bg)]"
              />
            </>
          )}
          {children}
        </div>
      </div>
    </section>
  );
}

interface BentoGridProps {
  children: ReactNode;
  className?: string;
}

/**
 * 1px hairline Bento grid container using `gap-px` over a subtle hairline canvas.
 * Child cells must define an opaque background (`bg-[var(--bg)]` or `bg-[#0d0f14]`).
 */
export function BentoGrid({ children, className = "" }: BentoGridProps) {
  return (
    <div className={`grid gap-px bg-white/[0.08] ${className}`}>{children}</div>
  );
}

interface BentoCellProps {
  children: ReactNode;
  className?: string;
  elevated?: boolean;
}

export function BentoCell({
  children,
  className = "",
  elevated = false,
}: BentoCellProps) {
  return (
    <div
      className={`${
        elevated ? "bg-[#0e1015]" : "bg-[var(--bg)]"
      } ${className}`}
    >
      {children}
    </div>
  );
}
