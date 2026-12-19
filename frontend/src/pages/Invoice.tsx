import { useEffect, useMemo, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { Check, Plus, Search, ShoppingCart, Truck } from "lucide-react";
import ReceiptRpIcon from "../components/dashboard/ReceiptRpIcon";
import { postJson } from "../api/client";
import { usePayments, useShipments } from "../api/queries";
import type { FleetShipment, PaymentRecord } from "../api/w3";
import { COPY, type LangCode } from "../components/dashboard/dashboardData";
import LintasTopNav from "../components/dashboard/LintasTopNav";
import PaymentCheckoutCard from "../components/dashboard/PaymentCheckoutCard";
import { type CartInvoiceItem, useCartStore } from "../stores/useCartStore";

type FilterTab = "all" | "pending" | "paid";

function fmtRp(val: string | number | undefined): string {
  const num = Number(val);
  if (!Number.isFinite(num) || num <= 0) return "Rp 0";
  return `Rp ${Math.round(num).toLocaleString("id-ID")}`;
}

function invoiceKindTitle(kind: string, isEn: boolean): string {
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

function toCartItem(inv: PaymentRecord, isEn: boolean): CartInvoiceItem {
  const route =
    inv.origin_city && inv.dest_city
      ? `${inv.origin_city} → ${inv.dest_city}`
      : inv.ref_code ?? inv.order_id;
  return {
    orderId: inv.order_id,
    kind: inv.kind,
    title: `${invoiceKindTitle(inv.kind, isEn)} · ${route}`,
    subtitle: [inv.ref_code, inv.commodity].filter(Boolean).join(" · ") || inv.order_id,
    amountIdr: Math.max(1, Math.round(Number(inv.amount_idr) || 0)),
    redirectUrl: inv.redirect_url,
    shipmentId: inv.shipment_id,
  };
}

export default function Invoice() {
  const queryClient = useQueryClient();
  const [lang, setLang] = useState<LangCode>("ID");
  const [filter, setFilter] = useState<FilterTab>("all");
  const [query, setQuery] = useState("");
  const [busyShipmentId, setBusyShipmentId] = useState<string | null>(null);
  const [actionBanner, setActionBanner] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const paymentsQuery = usePayments();
  const shipmentsQuery = useShipments();
  const { items: cartItems, addItem, toggleItem, reconcileOrders } = useCartStore();

  const isEn = lang === "EN";
  const labels = COPY[lang];
  const payments = paymentsQuery.data ?? [];
  const shipments = shipmentsQuery.data ?? [];

  const pendingPayments = useMemo(
    () => payments.filter((p) => p.status === "PENDING" || p.status === "CREATED"),
    [payments]
  );

  useEffect(() => {
    if (!paymentsQuery.isSuccess) return;
    const validPendingIds = new Set(pendingPayments.map((p) => p.order_id));
    reconcileOrders(validPendingIds);
  }, [paymentsQuery.isSuccess, pendingPayments, reconcileOrders]);
  const paidPayments = useMemo(
    () => payments.filter((p) => p.status === "SETTLEMENT"),
    [payments]
  );

  const pendingTotal = useMemo(
    () => pendingPayments.reduce((s, p) => s + (Number(p.amount_idr) || 0), 0),
    [pendingPayments]
  );
  const paidTotal = useMemo(
    () => paidPayments.reduce((s, p) => s + (Number(p.amount_idr) || 0), 0),
    [paidPayments]
  );
  const cartTotal = useMemo(
    () => cartItems.reduce((s, i) => s + i.amountIdr, 0),
    [cartItems]
  );

  const filteredPayments = useMemo(() => {
    const q = query.trim().toLowerCase();
    return payments.filter((p) => {
      if (filter === "pending" && p.status !== "PENDING" && p.status !== "CREATED") return false;
      if (filter === "paid" && p.status !== "SETTLEMENT") return false;
      if (!q) return true;
      return (
        p.order_id.toLowerCase().includes(q) ||
        (p.ref_code ?? "").toLowerCase().includes(q) ||
        (p.origin_city ?? "").toLowerCase().includes(q) ||
        (p.dest_city ?? "").toLowerCase().includes(q) ||
        (p.commodity ?? "").toLowerCase().includes(q)
      );
    });
  }, [payments, filter, query]);

  const billableShipments = useMemo(() => {
    const invoicedShipmentIds = new Set(payments.map((p) => p.shipment_id).filter(Boolean));
    return shipments.filter(
      (s) =>
        !["SALVAGED", "LOST"].includes(s.status) &&
        (s.status !== "DELIVERED" || !invoicedShipmentIds.has(s.id))
    );
  }, [shipments, payments]);

  const refreshAll = async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ["payments"] }),
      queryClient.invalidateQueries({ queryKey: ["shipments"] }),
    ]);
  };

  const addAllPendingToCart = () => {
    for (const p of pendingPayments) {
      addItem(toCartItem(p, isEn));
    }
  };

  const createAndCart = async (sh: FleetShipment, mode: "dp" | "arrive") => {
    setBusyShipmentId(sh.id);
    setActionError(null);
    setActionBanner(null);
    try {
      const endpoint =
        mode === "arrive" ? `/api/shipments/${sh.id}/arrive` : `/api/shipments/${sh.id}/invoice`;
      const res = await postJson<{
        shipment_id: string;
        status: string;
        invoice?: {
          order_id: string;
          kind: string;
          status: string;
          amount_idr: string;
          redirect_url: string | null;
        };
      }>(endpoint);

      if (res.invoice) {
        addItem({
          orderId: res.invoice.order_id,
          kind: res.invoice.kind,
          title: `${invoiceKindTitle(res.invoice.kind, isEn)} · ${sh.origin_city} → ${sh.dest_city}`,
          subtitle: `${sh.ref_code} · ${sh.commodity}`,
          amountIdr: Math.max(1, Math.round(Number(res.invoice.amount_idr) || 0)),
          redirectUrl: res.invoice.redirect_url,
          shipmentId: sh.id,
        });
        setActionBanner(
          isEn
            ? `Invoice ${res.invoice.order_id} created and added to payment cart.`
            : `Invoice ${res.invoice.order_id} diterbitkan dan dimasukkan ke keranjang.`
        );
      }
      await refreshAll();
    } catch (err) {
      setActionError(
        err instanceof Error ? err.message : "Gagal membuat tagihan untuk pengiriman."
      );
    } finally {
      setBusyShipmentId(null);
    }
  };

  return (
    <div className="min-h-screen w-full text-[#f5f5f7]">
      <LintasTopNav activeTab="invoice" lang={lang} onChangeLang={setLang} />

      <main className="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 pb-10 pt-24 md:px-8">
        <section className="flex flex-col justify-between gap-4 lg:flex-row lg:items-end">
          <div className="flex flex-col items-start gap-2">
            <div className="flex items-center gap-2 text-xs">
              <span className="font-mono-num text-white/45">05</span>
              <span className="text-white/30">·</span>
              <span className="font-medium tracking-[0.08em] text-[var(--accent)]">
                {isEn ? "BILLING / ESCROW" : "TAGIHAN / PEMBAYARAN"}
              </span>
            </div>
            <h1 className="text-3xl font-semibold leading-[1.08] tracking-[-0.03em] text-[#f5f5f7] sm:text-4xl lg:text-5xl">
              {isEn ? "Invoices & checkout." : "Invoice & pembayaran."}
            </h1>
            <p className="max-w-2xl text-base leading-relaxed text-[var(--text-secondary)]">
              {isEn
                ? "Add pending invoices to your cart and pay instantly via QRIS, Virtual Account, or Bank Transfer."
                : "Masukkan tagihan ke keranjang lalu bayar langsung lewat QRIS, Virtual Account, atau Rekening Bank."}
            </p>
          </div>

          {pendingPayments.length > 0 && (
            <button
              type="button"
              onClick={addAllPendingToCart}
              className="inline-flex shrink-0 items-center gap-2 self-start rounded-full bg-white px-5 py-2.5 text-xs font-semibold text-black transition-colors hover:bg-white/90 lg:self-auto"
            >
              <ShoppingCart className="h-4 w-4" aria-hidden="true" />
              <span>
                {isEn
                  ? `Add all pending (${pendingPayments.length})`
                  : `Masukkan semua tagihan menunggu (${pendingPayments.length})`}
              </span>
            </button>
          )}
        </section>

        {/* 3 KPI cards */}
        <section className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <div className="glass glass-spec flex flex-col gap-1.5 p-5">
            <span className="font-mono-num text-[11px] uppercase tracking-[0.08em] text-[var(--text-muted)]">
              {isEn ? "PENDING INVOICES" : "MENUNGGU PEMBAYARAN"}
            </span>
            <p className="font-mono-num text-2xl font-bold text-[#f5f5f7]">
              {fmtRp(pendingTotal)}
            </p>
            <p className="text-xs text-amber-400">
              {pendingPayments.length} {isEn ? "unpaid invoice(s)" : "tagihan belum lunas"}
            </p>
          </div>

          <div className="glass glass-spec flex flex-col gap-1.5 p-5">
            <span className="font-mono-num text-[11px] uppercase tracking-[0.08em] text-[var(--text-muted)]">
              {isEn ? "SETTLED PAYMENTS" : "SUDAH LUNAS"}
            </span>
            <p className="font-mono-num text-2xl font-bold text-emerald-400">
              {fmtRp(paidTotal)}
            </p>
            <p className="text-xs text-[var(--text-secondary)]">
              {paidPayments.length} {isEn ? "completed invoice(s)" : "transaksi terkonfirmasi"}
            </p>
          </div>

          <div className="glass glass-spec flex flex-col gap-1.5 p-5">
            <span className="font-mono-num text-[11px] uppercase tracking-[0.08em] text-[var(--accent)]">
              {isEn ? "PAYMENT CART" : "KERANJANG PEMBAYARAN"}
            </span>
            <p className="font-mono-num text-2xl font-bold text-[var(--accent)]">
              {fmtRp(cartTotal)}
            </p>
            <p className="text-xs text-[var(--text-secondary)]">
              {cartItems.length} {isEn ? "item(s) ready to pay" : "item siap dibayar"}
            </p>
          </div>
        </section>

        {actionBanner && (
          <p className="glass-inset border-emerald-400/35 px-4 py-3 text-xs font-medium text-emerald-300">
            {actionBanner}
          </p>
        )}
        {actionError && (
          <p className="glass-inset border-[var(--status-error)]/40 px-4 py-3 text-xs font-medium text-[var(--status-error)]">
            {actionError}
          </p>
        )}

        <div className="flex w-full flex-col items-start gap-5 lg:flex-row">
          <div className="flex min-w-0 flex-1 flex-col gap-5">
            <section className="glass glass-spec flex w-full flex-col gap-4 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2.5">
                  <ReceiptRpIcon className="h-5 w-5 text-[var(--accent)]" aria-hidden="true" />
                  <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                    {isEn ? "All Invoices" : "Daftar Invoice"}
                  </h2>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <div className="glass-pill flex items-center gap-1 p-1" role="tablist">
                    {(
                      [
                        { id: "all", labelId: "Semua", labelEn: "All" },
                        { id: "pending", labelId: "Menunggu", labelEn: "Pending" },
                        { id: "paid", labelId: "Lunas", labelEn: "Paid" },
                      ] as const
                    ).map((t) => (
                      <button
                        key={t.id}
                        type="button"
                        role="tab"
                        aria-selected={filter === t.id}
                        onClick={() => setFilter(t.id)}
                        className={`rounded-full px-3 py-1 text-xs font-medium transition-colors ${
                          filter === t.id
                            ? "bg-white/15 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25)]"
                            : "text-white/60 hover:bg-white/5 hover:text-white"
                        }`}
                      >
                        {isEn ? t.labelEn : t.labelId}
                      </button>
                    ))}
                  </div>

                  <div className="flex items-center gap-2 rounded-full border border-white/10 bg-white/5 px-3.5 py-1.5 focus-within:border-white/40">
                    <Search className="h-3.5 w-3.5 text-white/45" aria-hidden="true" />
                    <input
                      type="text"
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                      placeholder={isEn ? "Search order or city…" : "Cari order / kota…"}
                      className="w-[150px] bg-transparent text-xs text-white outline-none placeholder:text-white/40"
                    />
                  </div>
                </div>
              </div>

              {filteredPayments.length === 0 ? (
                <div className="glass-inset px-4 py-6 text-center text-xs text-[var(--text-secondary)]">
                  {isEn
                    ? "No matching invoices found. Create one from an active shipment below."
                    : "Belum ada invoice yang cocok. Anda bisa menerbitkan tagihan dari pengiriman aktif di bawah."}
                </div>
              ) : (
                <div className="flex flex-col gap-2.5">
                  {filteredPayments.map((inv) => {
                    const isPaid = inv.status === "SETTLEMENT";
                    const isPending = inv.status === "PENDING" || inv.status === "CREATED";
                    const inCart = cartItems.some((c) => c.orderId === inv.order_id);
                    const routeLabel =
                      inv.origin_city && inv.dest_city
                        ? `${inv.origin_city} → ${inv.dest_city}`
                        : null;

                    return (
                      <div
                        key={inv.order_id}
                        className={`glass-inset flex flex-col justify-between gap-3 p-3.5 transition-colors sm:flex-row sm:items-center ${
                          inCart ? "border-[var(--accent)]/50 bg-white/[0.06]" : ""
                        }`}
                      >
                        <div className="flex min-w-0 flex-col gap-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-sm font-semibold text-[#f5f5f7]">
                              {invoiceKindTitle(inv.kind, isEn)}
                            </span>
                            {routeLabel && (
                              <span className="font-mono-num rounded-full bg-white/[0.08] px-2.5 py-0.5 text-[11px] text-[var(--accent)]">
                                {routeLabel}
                              </span>
                            )}
                            <span className="inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 py-0.5 text-[11px] text-white/80">
                              <span
                                className={`h-1.5 w-1.5 rounded-full ${
                                  isPaid
                                    ? "bg-emerald-400"
                                    : isPending
                                      ? "bg-amber-400"
                                      : "bg-rose-400"
                                }`}
                              />
                              <span>
                                {isPaid
                                  ? isEn
                                    ? "PAID"
                                    : "LUNAS"
                                  : isPending
                                    ? isEn
                                      ? "PENDING"
                                      : "MENUNGGU BAYAR"
                                    : inv.status}
                              </span>
                            </span>
                          </div>

                          <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-[var(--text-secondary)]">
                            <span className="font-mono-num text-white/75">{inv.order_id}</span>
                            {inv.ref_code && <span>{inv.ref_code}</span>}
                            {inv.commodity && <span>{inv.commodity}</span>}
                          </div>
                        </div>

                        <div className="flex shrink-0 flex-wrap items-center gap-3">
                          <span className="font-mono-num text-sm font-bold text-[#f5f5f7]">
                            {fmtRp(inv.amount_idr)}
                          </span>

                          {isPending && (
                            <button
                              type="button"
                              onClick={() => toggleItem(toCartItem(inv, isEn))}
                              className={
                                inCart
                                  ? "inline-flex items-center gap-1.5 rounded-full border border-[var(--accent)]/60 bg-[var(--accent)]/15 px-3.5 py-1.5 text-xs font-semibold text-[var(--accent)]"
                                  : "inline-flex items-center gap-1.5 rounded-full bg-white px-3.5 py-1.5 text-xs font-semibold text-black hover:bg-white/90"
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
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>

            {billableShipments.length > 0 && (
              <section className="glass glass-spec flex w-full flex-col gap-3 p-5">
                <div className="flex items-center gap-2.5">
                  <Truck className="h-5 w-5 text-emerald-400" aria-hidden="true" />
                  <div>
                    <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
                      {isEn
                        ? "Active Shipments — Generate Invoice"
                        : "Pengiriman Aktif — Terbitkan Tagihan"}
                    </h2>
                    <p className="text-xs text-[var(--text-secondary)]">
                      {isEn
                        ? "Issue a down payment or arrival settlement invoice and send it straight to your cart."
                        : "Buat invoice DP atau pelunasan tiba dan langsung masukkan ke keranjang pembayaran."}
                    </p>
                  </div>
                </div>

                <div className="flex flex-col gap-2">
                  {billableShipments.slice(0, 6).map((sh) => {
                    const busy = busyShipmentId === sh.id;
                    return (
                      <div
                        key={sh.id}
                        className="glass-inset flex flex-col justify-between gap-2.5 p-3.5 sm:flex-row sm:items-center"
                      >
                        <div className="min-w-0">
                          <p className="text-sm font-semibold text-[#f5f5f7]">
                            {sh.origin_city} → {sh.dest_city}{" "}
                            <span className="font-mono-num text-xs text-[var(--text-secondary)]">
                              ({sh.ref_code})
                            </span>
                          </p>
                          <p className="text-xs text-[var(--text-secondary)]">
                            {sh.commodity} ·{" "}
                            <span className="font-mono-num">
                              {Math.round(Number(sh.qty_kg) || 0).toLocaleString("id-ID")} kg
                            </span>{" "}
                            · Status: <strong className="text-[#f5f5f7]">{sh.status}</strong>
                          </p>
                        </div>

                        <div className="flex shrink-0 flex-wrap items-center gap-2">
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => createAndCart(sh, "dp")}
                            className="glass-pill glass-interactive px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
                          >
                            {isEn ? "+ DP Invoice" : "+ Invoice DP"}
                          </button>
                          {sh.status !== "DELIVERED" && (
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => createAndCart(sh, "arrive")}
                              className="rounded-full bg-white px-3.5 py-1.5 text-xs font-semibold text-black hover:bg-white/90 disabled:opacity-50"
                            >
                              {isEn ? "Arrived → Cart" : "Sampai → Keranjang"}
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </section>
            )}
          </div>

          <aside className="w-full shrink-0 lg:sticky lg:top-24 lg:w-[420px]">
            <PaymentCheckoutCard isEn={isEn} onPaid={refreshAll} />
          </aside>
        </div>

        <footer className="flex flex-wrap items-center justify-between gap-2 border-t border-white/[0.08] pt-5 text-xs text-[var(--text-muted)]">
          <p className="font-medium">{labels.footerBrand}</p>
          <p>{labels.footerSource}</p>
        </footer>
      </main>
    </div>
  );
}
