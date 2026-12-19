import { useState } from "react";
import { Link } from "react-router-dom";
import { Check, ExternalLink, Plus, ShoppingCart } from "lucide-react";
import ReceiptRpIcon from "./ReceiptRpIcon";
import { postJson } from "../../api/client";
import type { ShipmentPayment } from "../../api/w3";
import { useCartStore } from "../../stores/useCartStore";

interface Props {
  payments: ShipmentPayment[];
  isEn: boolean;
  routeLabel?: string;
  shipmentId?: string;
  onChanged?: () => Promise<void> | void;
  onCreateInvoice?: () => Promise<void> | void;
  creatingInvoice?: boolean;
  emptyHint?: string;
}

function fmtRp(val: string | number | undefined): string {
  const num = Number(val);
  if (!Number.isFinite(num) || num <= 0) return "—";
  return `Rp ${Math.round(num).toLocaleString("id-ID")}`;
}

function invoiceKindLabel(kind: string, isEn: boolean): string {
  switch (kind) {
    case "FINAL":
      return isEn ? "Final Arrival Settlement" : "Invoice Pelunasan Tiba";
    case "ADJUSTMENT":
      return isEn ? "Reroute / Adjustment" : "Invoice Reroute / Penyesuaian";
    case "REFUND":
      return "Refund";
    default:
      return isEn ? "Allocation Down Payment (DP)" : "Invoice DP Pengiriman";
  }
}

function paymentStatusBadge(status: string, isEn: boolean) {
  switch (status) {
    case "SETTLEMENT":
      return {
        label: isEn ? "PAID" : "LUNAS",
        dot: "bg-emerald-400",
      };
    case "DENY":
    case "CANCEL":
    case "EXPIRE":
      return {
        label: status,
        dot: "bg-rose-400",
      };
    default:
      return {
        label: isEn ? "AWAITING PAYMENT" : "MENUNGGU BAYAR",
        dot: "bg-amber-400",
      };
  }
}

export default function InvoicePanel({
  payments,
  isEn,
  routeLabel,
  shipmentId,
  onChanged,
  onCreateInvoice,
  creatingInvoice = false,
  emptyHint,
}: Props) {
  const [settlingOrder, setSettlingOrder] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const { items: cartItems, toggleItem } = useCartStore();

  const settleSimulated = async (orderId: string) => {
    setSettlingOrder(orderId);
    setErrorMsg(null);
    try {
      await postJson(`/api/payments/${encodeURIComponent(orderId)}/simulate`);
      await onChanged?.();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Gagal menandai invoice lunas.");
    } finally {
      setSettlingOrder(null);
    }
  };

  return (
    <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2.5">
          <ReceiptRpIcon className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
          <div>
            <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
              {isEn ? "Invoices & Payment" : "Invoice & Pembayaran"}
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              {isEn
                ? "Down payment, reroute adjustments, and final arrival settlement."
                : "Tagihan DP, penyesuaian reroute, dan pelunasan saat muatan tiba."}
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {onCreateInvoice && payments.length === 0 && (
            <button
              type="button"
              disabled={creatingInvoice}
              onClick={onCreateInvoice}
              className="rounded-full bg-white px-3.5 py-1.5 text-xs font-semibold text-black transition-colors hover:bg-white/90 disabled:opacity-50"
            >
              {creatingInvoice
                ? isEn
                  ? "Issuing…"
                  : "Menerbitkan…"
                : isEn
                  ? "Issue invoice"
                  : "Terbitkan invoice"}
            </button>
          )}
          <Link
            to="/invoice"
            className="glass-pill glass-interactive inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium text-white"
          >
            <ShoppingCart className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{isEn ? "Open Cart" : "Keranjang & Bayar"}</span>
          </Link>
        </div>
      </div>

      {errorMsg && (
        <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2 text-xs font-medium text-[var(--status-error)]">
          {errorMsg}
        </p>
      )}

      {payments.length === 0 ? (
        <p className="glass-inset px-4 py-3 text-xs text-[var(--text-secondary)]">
          {emptyHint ??
            (isEn
              ? "No invoice issued yet for this shipment."
              : "Belum ada invoice untuk pengiriman ini.")}
        </p>
      ) : (
        <div className="flex flex-col gap-2.5">
          {payments.map((inv) => {
            const badge = paymentStatusBadge(inv.status, isEn);
            const isExternalSnap = Boolean(
              inv.redirect_url && /^https?:\/\//i.test(inv.redirect_url)
            );
            const isPending = inv.status === "PENDING" || inv.status === "CREATED";
            const inCart = cartItems.some((c) => c.orderId === inv.order_id);

            return (
              <div
                key={inv.order_id}
                className="glass-inset flex flex-col justify-between gap-3 p-3.5 sm:flex-row sm:items-center"
              >
                <div className="flex min-w-0 flex-col gap-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-semibold text-[#f5f5f7]">
                      {invoiceKindLabel(inv.kind, isEn)}
                    </span>
                    <span className="inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 py-0.5 text-[11px] text-white/80">
                      <span className={`h-1.5 w-1.5 rounded-full ${badge.dot}`} />
                      <span>{badge.label}</span>
                    </span>
                    <span className="font-mono-num rounded-full bg-white/[0.06] px-2 py-0.5 text-[10px] text-white/60">
                      {isExternalSnap ? "PEMBAYARAN ONLINE" : "ESCROW"}
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-[var(--text-secondary)]">
                    <span className="font-mono-num text-white/75">{inv.order_id}</span>
                    {inv.amount_idr && (
                      <span className="font-mono-num font-bold text-[#f5f5f7]">
                        {fmtRp(inv.amount_idr)}
                      </span>
                    )}
                    {inv.settled_at && (
                      <span>
                        {isEn ? "Paid" : "Lunas"}{" "}
                        {new Date(inv.settled_at).toLocaleString("id-ID", {
                          day: "2-digit",
                          month: "short",
                          hour: "2-digit",
                          minute: "2-digit",
                        })}
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex shrink-0 flex-wrap items-center gap-2">
                  {isPending && (
                    <button
                      type="button"
                      onClick={() =>
                        toggleItem({
                          orderId: inv.order_id,
                          kind: inv.kind,
                          title: `${invoiceKindLabel(inv.kind, isEn)}${routeLabel ? ` · ${routeLabel}` : ""}`,
                          subtitle: inv.order_id,
                          amountIdr: Math.max(1, Math.round(Number(inv.amount_idr) || 0)),
                          redirectUrl: inv.redirect_url,
                          shipmentId,
                        })
                      }
                      className={
                        inCart
                          ? "inline-flex items-center gap-1 rounded-full border border-[var(--accent)]/60 bg-[var(--accent)]/15 px-3 py-1.5 text-xs font-semibold text-[var(--accent)]"
                          : "inline-flex items-center gap-1 rounded-full bg-white px-3 py-1.5 text-xs font-semibold text-black hover:bg-white/90"
                      }
                    >
                      {inCart ? (
                        <>
                          <Check className="h-3.5 w-3.5" aria-hidden="true" />
                          <span>{isEn ? "In cart" : "Di keranjang"}</span>
                        </>
                      ) : (
                        <>
                          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                          <span>{isEn ? "Add to cart" : "Keranjang"}</span>
                        </>
                      )}
                    </button>
                  )}
                  {isExternalSnap && inv.redirect_url && (
                    <a
                      href={inv.redirect_url}
                      target="_blank"
                      rel="noreferrer"
                      className="glass-pill glass-interactive inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-white"
                    >
                      <span>{isEn ? "Pay online" : "Bayar online"}</span>
                      <ExternalLink className="h-3 w-3" aria-hidden="true" />
                    </a>
                  )}
                  {isPending && (
                    <button
                      type="button"
                      disabled={settlingOrder === inv.order_id}
                      onClick={() => settleSimulated(inv.order_id)}
                      className="glass-pill glass-interactive px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
                    >
                      {settlingOrder === inv.order_id
                        ? isEn
                          ? "Processing…"
                          : "Memproses…"
                        : isEn
                          ? "Mark as paid"
                          : "Tandai lunas"}
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
