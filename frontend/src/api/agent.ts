import { useEffect, useState } from "react";
import { authToken } from "../stores/useAuthStore";

export interface AnalyzeResponse {
  allocation_id: string;
  run_id: string;
  ref_code: string;
  queued: boolean;
}

export interface AgentEvent {
  seq: number;
  type: string;
  payload: Record<string, unknown>;
  run_id?: string;
}

const EVENT_TYPES = [
  "allocation.created",
  "plan.ready",
  "tool.started",
  "tool.finished",
  "run.state",
  "approval.requested",
  "run.failed",
];

/** Subscribe to the persisted agent trace. Reconnects use Last-Event-ID via
 * EventSource automatically; events are appended in sequence order. */
export function useAgentRunStream(runId: string | null) {
  const [events, setEvents] = useState<AgentEvent[]>([]);
  const [state, setState] = useState<string | null>(null);
  const [connected, setConnected] = useState(false);

  useEffect(() => {
    setEvents([]);
    setState(null);
    setConnected(false);
    if (!runId) return;

    const token = authToken();
    const url = `/api/agent/runs/${runId}/stream${
      token ? `?token=${encodeURIComponent(token)}` : ""
    }`;
    const source = new EventSource(url);
    source.onopen = () => setConnected(true);
    source.onerror = () => setConnected(false);

    const handler = (message: MessageEvent) => {
      let payload: Record<string, unknown> = {};
      try {
        payload = JSON.parse(message.data);
      } catch {
        payload = { raw: message.data };
      }
      const seq = Number(message.lastEventId) || 0;
      setEvents((prev) => {
        if (prev.some((e) => e.seq === seq)) return prev;
        return [...prev, { seq, type: message.type, payload }].slice(-40);
      });
      if (message.type === "run.state" && typeof payload.state === "string") {
        setState(payload.state);
      }
      if (message.type === "run.failed") setState("FAILED");
    };

    for (const type of EVENT_TYPES) source.addEventListener(type, handler as EventListener);
    return () => source.close();
  }, [runId]);

  return { events, state, connected };
}
