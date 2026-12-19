import { useState } from "react";
import { Activity, ChevronDown, ChevronUp } from "lucide-react";
import type { AgentEvent } from "../../api/agent";

interface Props {
  title: string;
  state: string | null;
  connected: boolean;
  events: AgentEvent[];
  modeLabel?: string;
}

function formatEventSummary(ev: AgentEvent): string {
  const p = ev.payload ?? {};
  switch (ev.type) {
    case "allocation.created":
      return `Alokasi dibuat (${String(p.origin_hub_code ?? "")} · ${String(p.qty_kg ?? "")} kg)`;
    case "plan.ready":
      return String(p.rationale ?? "Rencana eksekusi agen siap");
    case "tool.started":
      return `Menjalankan ${String(p.tool ?? "tool")}…`;
    case "tool.finished":
      return `Selesai ${String(p.tool ?? "tool")} (${String(p.status ?? "OK")})`;
    case "run.state":
      return `Status berubah → ${String(p.state ?? "")}`;
    case "approval.requested":
      return "Menunggu persetujuan manusia (HITL)";
    case "run.failed":
      return `Gagal: ${String(p.error ?? "kesalahan sistem")}`;
    default:
      return ev.type;
  }
}

export default function AgentTracePanel({
  title,
  state,
  connected,
  events,
  modeLabel = "SSE TRACE",
}: Props) {
  const [expanded, setExpanded] = useState(false);

  return (
    <div className="glass-inset flex w-full flex-col gap-2 p-3.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Activity
            className={`h-4 w-4 ${connected ? "text-emerald-400" : "text-[var(--accent)]"}`}
            aria-hidden="true"
          />
          <span className="text-xs font-semibold text-[#f5f5f7]">{title}</span>
          <span className="font-mono-num rounded-full bg-white/[0.08] px-2 py-0.5 text-[10px] text-[var(--accent)]">
            {state ?? "IDLE"}
          </span>
          <span className="font-mono-num text-[10px] text-[var(--text-muted)]">
            {modeLabel} · {events.length} event
          </span>
        </div>

        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium text-white/75 hover:bg-white/10 hover:text-white"
        >
          <span>{expanded ? "Ringkas" : "Rincian"}</span>
          {expanded ? (
            <ChevronUp className="h-3.5 w-3.5" aria-hidden="true" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5" aria-hidden="true" />
          )}
        </button>
      </div>

      {expanded && (
        <div className="mt-1 flex max-h-[200px] flex-col gap-1.5 overflow-y-auto border-t border-white/[0.08] pt-2">
          {events.length === 0 ? (
            <p className="text-[11px] text-[var(--text-muted)]">
              Menunggu aliran event dari worker agen…
            </p>
          ) : (
            events.map((ev) => (
              <div
                key={`${ev.seq}-${ev.type}`}
                className="flex items-baseline justify-between gap-2 text-[11px]"
              >
                <span className="text-[var(--text-secondary)]">
                  <span className="font-mono-num mr-2 text-white/40">
                    #{String(ev.seq).padStart(2, "0")}
                  </span>
                  {formatEventSummary(ev)}
                </span>
                <span className="font-mono-num shrink-0 text-[10px] text-white/45">{ev.type}</span>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}
