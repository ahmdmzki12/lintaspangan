import { useMemo, useState } from "react";
import {
  Building2,
  Check,
  Copy,
  CreditCard,
  ExternalLink,
  QrCode,
  ShoppingCart,
  Trash2,
} from "lucide-react";
import { postJson } from "../../api/client";
import {
  type BankCode,
  type CheckoutPaymentMethod,
  useCartStore,
} from "../../stores/useCartStore";

interface Props {
  isEn: boolean;
  onPaid?: () => Promise<void> | void;
}

const BANK_DETAILS: Record<
  BankCode,
  { name: string; vaPrefix: string; accountNo: string; branch: string }
> = {
  BCA: {
    name: "Bank Central Asia (BCA)",
    vaPrefix: "88010",
    accountNo: "5240-8819-4102",
    branch: "KCU Jakarta Pusat",
  },
  MANDIRI: {
    name: "Bank Mandiri",
    vaPrefix: "89022",
    accountNo: "122-00-0948120-7",
    branch: "KC Jakarta Thamrin",
  },
  BRI: {
    name: "Bank Rakyat Indonesia (BRI)",
    vaPrefix: "26215",
    accountNo: "0206-01-004819-30-8",
    branch: "KC Jakarta Veteran",
  },
  BNI: {
    name: "Bank Negara Indonesia (BNI)",
    vaPrefix: "88080",
    accountNo: "0841-9203-11",
    branch: "KC Jakarta Dukuh Bawah",
  },
};

function hashSeed(input: string): number {
  let h = 2166136261;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

function buildQrMatrix(seedText: string): boolean[][] {
  const size = 25;
  const grid = Array.from({ length: size }, () => Array<boolean>(size).fill(false));
  const reserved = Array.from({ length: size }, () => Array<boolean>(size).fill(false));

  const placeFinder = (r0: number, c0: number) => {
    for (let dr = -1; dr <= 7; dr++) {
      for (let dc = -1; dc <= 7; dc++) {
        const r = r0 + dr;
        const c = c0 + dc;
        if (r < 0 || r >= size || c < 0 || c >= size) continue;
        reserved[r][c] = true;
        if (dr === -1 || dr === 7 || dc === -1 || dc === 7) {
          grid[r][c] = false;
        } else {
          const border = dr === 0 || dr === 6 || dc === 0 || dc === 6;
          const inner = dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4;
          grid[r][c] = border || inner;
        }
      }
    }
  };

  placeFinder(0, 0);
  placeFinder(0, size - 7);
  placeFinder(size - 7, 0);

  for (let i = 8; i < size - 8; i++) {
    reserved[6][i] = true;
    reserved[i][6] = true;
    grid[6][i] = i % 2 === 0;
    grid[i][6] = i % 2 === 0;
  }

  for (let dr = -2; dr <= 2; dr++) {
    for (let dc = -2; dc <= 2; dc++) {
      const r = 18 + dr;
      const c = 18 + dc;
      reserved[r][c] = true;
      grid[r][c] = Math.abs(dr) === 2 || Math.abs(dc) === 2 || (dr === 0 && dc === 0);
    }
  }

  let state = hashSeed(seedText) || 1337;
  for (let r = 0; r < size; r++) {
    for (let c = 0; c < size; c++) {
      if (reserved[r][c]) continue;
      state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
      grid[r][c] = ((state >>> 24) & 1) === 1;
    }
  }
  return grid;
}

function buildVaNumber(prefix: string, seedText: string): string {
  const digits = String(hashSeed(seedText)).padStart(10, "0").slice(0, 10);
  const raw = `${prefix}${digits}`;
  return raw.replace(/(\d{5})(\d{5})(\d{5})/, "$1 $2 $3").trim();
}

function fmtRp(val: number): string {
  return `Rp ${Math.round(val).toLocaleString("id-ID")}`;
}

export default function PaymentCheckoutCard({ isEn, onPaid }: Props) {
  const {
    items,
    paymentMethod,
    selectedBank,
    removeItem,
    clearItems,
    setPaymentMethod,
    setSelectedBank,
  } = useCartStore();

  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [paying, setPaying] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [receipt, setReceipt] = useState<{
    orders: string[];
    totalIdr: number;
    methodLabel: string;
    paidAt: string;
  } | null>(null);

  const totalIdr = useMemo(
    () => items.reduce((sum, item) => sum + Math.max(0, item.amountIdr), 0),
    [items]
  );

  const seedKey = useMemo(
    () =>
      items.length > 0
        ? `${items.map((i) => i.orderId).join("|")}:${Math.round(totalIdr)}`
        : "LINTAS-PANGAN-EMPTY",
    [items, totalIdr]
  );

  const qrMatrix = useMemo(() => buildQrMatrix(seedKey), [seedKey]);
  const bankInfo = BANK_DETAILS[selectedBank];
  const vaNumber = useMemo(
    () => buildVaNumber(bankInfo.vaPrefix, `${selectedBank}:${seedKey}`),
    [bankInfo.vaPrefix, selectedBank, seedKey]
  );
  const qrisPayload = useMemo(
    () =>
      `00020101021226590016ID.CO.LINTASPANGAN0215${String(hashSeed(seedKey)).padStart(15, "0")}520454115303360540${Math.round(totalIdr)}5802ID5919LINTAS PANGAN ESCRO6007JAKARTA6304`,
    [seedKey, totalIdr]
  );

  const externalPayUrl = useMemo(() => {
    const found = items.find((i) => i.redirectUrl && /^https?:\/\//i.test(i.redirectUrl));
    return found?.redirectUrl ?? null;
  }, [items]);

  const copyValue = async (key: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      window.setTimeout(() => setCopiedKey(null), 1600);
    } catch {
      /* clipboard blocked */
    }
  };

  const confirmCartPayment = async () => {
    if (items.length === 0) return;
    setPaying(true);
    setErrorMsg(null);
    setReceipt(null);
    try {
      const targetIds = items.map((i) => i.orderId);
      await Promise.all(
        targetIds.map((orderId) =>
          postJson(`/api/payments/${encodeURIComponent(orderId)}/simulate`)
        )
      );
      const methodLabel =
        paymentMethod === "qris"
          ? "QRIS Instant"
          : paymentMethod === "va"
            ? `Virtual Account ${selectedBank}`
            : `Transfer Bank ${selectedBank}`;
      setReceipt({
        orders: targetIds,
        totalIdr,
        methodLabel,
        paidAt: new Date().toLocaleTimeString("id-ID", {
          hour: "2-digit",
          minute: "2-digit",
        }),
      });
      clearItems(targetIds);
      await onPaid?.();
    } catch (err) {
      setErrorMsg(
        err instanceof Error
          ? err.message
          : isEn
            ? "Failed to confirm payment."
            : "Gagal mengonfirmasi pembayaran."
      );
    } finally {
      setPaying(false);
    }
  };

  const methods: {
    id: CheckoutPaymentMethod;
    labelId: string;
    labelEn: string;
    icon: typeof QrCode;
  }[] = [
    { id: "qris", labelId: "QRIS", labelEn: "QRIS", icon: QrCode },
    { id: "va", labelId: "Virtual Account", labelEn: "Virtual Account", icon: CreditCard },
    { id: "bank_transfer", labelId: "Rekening Bank", labelEn: "Bank Transfer", icon: Building2 },
  ];

  return (
    <section className="glass glass-spec flex w-full flex-col gap-4 p-5">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2.5">
          <ShoppingCart className="h-5 w-5 shrink-0 text-[var(--accent)]" aria-hidden="true" />
          <div>
            <h2 className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">
              {isEn ? "Payment Cart" : "Keranjang Pembayaran"}
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              {items.length > 0
                ? isEn
                  ? `${items.length} invoice(s) selected for checkout`
                  : `${items.length} tagihan siap dibayar`
                : isEn
                  ? "Add invoices from the list to check out"
                  : "Pilih tagihan dari daftar untuk lanjut bayar"}
            </p>
          </div>
        </div>

        {items.length > 0 && (
          <button
            type="button"
            onClick={() => clearItems()}
            className="text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--status-error)]"
          >
            {isEn ? "Clear" : "Kosongkan"}
          </button>
        )}
      </div>

      {receipt && (
        <div className="glass-inset border-emerald-400/35 p-3.5 text-xs text-emerald-300">
          <p className="font-semibold">
            {isEn ? "Payment confirmed!" : "Pembayaran berhasil dikonfirmasi!"}
          </p>
          <p className="mt-1 text-[var(--text-secondary)]">
            {receipt.orders.length} invoice ·{" "}
            <strong className="font-mono-num text-[#f5f5f7]">{fmtRp(receipt.totalIdr)}</strong> ·{" "}
            {receipt.methodLabel} ({receipt.paidAt})
          </p>
        </div>
      )}

      {errorMsg && (
        <p className="glass-inset border-[var(--status-error)]/40 px-3.5 py-2.5 text-xs font-medium text-[var(--status-error)]">
          {errorMsg}
        </p>
      )}

      {items.length === 0 ? (
        <div className="glass-inset border-dashed border-white/15 px-4 py-6 text-center text-xs text-[var(--text-secondary)]">
          {isEn
            ? 'Your payment cart is empty. Click "+ Add to cart" on any pending invoice.'
            : 'Keranjang masih kosong. Klik "+ Keranjang" pada invoice yang menunggu bayar.'}
        </div>
      ) : (
        <div className="flex max-h-[220px] flex-col gap-2 overflow-y-auto pr-0.5">
          {items.map((item) => (
            <div
              key={item.orderId}
              className="glass-inset flex items-start justify-between gap-2 px-3.5 py-2.5"
            >
              <div className="min-w-0 flex-1">
                <p className="truncate text-xs font-semibold text-[#f5f5f7]">{item.title}</p>
                <p className="truncate text-[11px] text-[var(--text-secondary)]">{item.subtitle}</p>
                <p className="font-mono-num mt-0.5 text-[10px] text-[var(--text-muted)]">
                  {item.orderId}
                </p>
              </div>
              <div className="flex shrink-0 flex-col items-end gap-1">
                <span className="font-mono-num text-xs font-bold text-[#f5f5f7]">
                  {fmtRp(item.amountIdr)}
                </span>
                <button
                  type="button"
                  aria-label={`Hapus ${item.orderId}`}
                  onClick={() => removeItem(item.orderId)}
                  className="inline-flex items-center gap-1 text-[11px] text-[var(--text-muted)] hover:text-[var(--status-error)]"
                >
                  <Trash2 className="h-3 w-3" aria-hidden="true" />
                  <span>{isEn ? "Remove" : "Hapus"}</span>
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {items.length > 0 && (
        <>
          <div className="glass-inset flex flex-col gap-1.5 px-4 py-3 text-xs">
            <div className="flex items-center justify-between text-[var(--text-secondary)]">
              <span>{isEn ? "Subtotal" : "Subtotal tagihan"}</span>
              <span className="font-mono-num font-semibold text-[#f5f5f7]">{fmtRp(totalIdr)}</span>
            </div>
            <div className="flex items-center justify-between text-[var(--text-secondary)]">
              <span>{isEn ? "Escrow admin fee" : "Biaya admin escrow"}</span>
              <span className="font-semibold text-emerald-400">
                {isEn ? "Included" : "Termasuk"}
              </span>
            </div>
            <div className="my-1 h-px w-full bg-white/[0.08]" />
            <div className="flex items-center justify-between text-sm font-semibold text-[#f5f5f7]">
              <span>{isEn ? "Total due" : "Total bayar"}</span>
              <span className="font-mono-num text-[var(--accent)]">{fmtRp(totalIdr)}</span>
            </div>
          </div>

          <div className="flex flex-col gap-2">
            <span className="font-mono-num text-[11px] uppercase tracking-[0.08em] text-[var(--text-muted)]">
              {isEn ? "Choose payment method" : "Pilih metode pembayaran"}
            </span>
            <div className="grid grid-cols-3 gap-1.5">
              {methods.map((m) => {
                const Icon = m.icon;
                const active = paymentMethod === m.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => setPaymentMethod(m.id)}
                    className={`flex flex-col items-center justify-center gap-1 rounded-2xl border px-2 py-2.5 text-xs font-medium transition-colors ${
                      active
                        ? "border-[var(--accent)]/60 bg-white/12 text-white"
                        : "border-white/10 bg-white/[0.04] text-[var(--text-secondary)] hover:bg-white/[0.08] hover:text-white"
                    }`}
                  >
                    <Icon className="h-4 w-4" aria-hidden="true" />
                    <span className="text-center text-[11px] leading-tight">
                      {isEn ? m.labelEn : m.labelId}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {paymentMethod === "qris" && (
            <div className="glass-inset flex flex-col items-center gap-3 p-4">
              <div className="flex w-full items-center justify-between text-[11px]">
                <span className="font-mono-num rounded-full bg-white/12 px-2.5 py-0.5 font-semibold tracking-[0.08em] text-white">
                  QRIS
                </span>
                <span className="font-mono-num text-[var(--text-secondary)]">
                  NMID: ID1026008841290
                </span>
              </div>

              <div className="rounded-2xl bg-white p-3">
                <svg
                  width={156}
                  height={156}
                  viewBox="0 0 25 25"
                  shapeRendering="crispEdges"
                  role="img"
                  aria-label="Kode QRIS pembayaran"
                >
                  <rect width="25" height="25" fill="#ffffff" />
                  {qrMatrix.map((row, r) =>
                    row.map((on, c) =>
                      on ? (
                        <rect
                          key={`${r}-${c}`}
                          x={c}
                          y={r}
                          width={1}
                          height={1}
                          fill="#0a0b0e"
                        />
                      ) : null
                    )
                  )}
                </svg>
              </div>

              <div className="text-center">
                <p className="text-xs font-semibold text-[#f5f5f7]">PT LINTAS PANGAN ESCROW</p>
                <p className="font-mono-num mt-0.5 text-sm font-bold text-[var(--accent)]">
                  {fmtRp(totalIdr)}
                </p>
                <p className="mt-1 text-[11px] text-[var(--text-secondary)]">
                  {isEn
                    ? "Scan with any Indonesian e-wallet or mobile banking app."
                    : "Scan dengan GoPay, OVO, DANA, ShopeePay, atau Mobile Banking."}
                </p>
              </div>

              <button
                type="button"
                onClick={() => copyValue("qris", qrisPayload)}
                className="glass-pill glass-interactive inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium text-white"
              >
                {copiedKey === "qris" ? (
                  <>
                    <Check className="h-3.5 w-3.5 text-emerald-400" aria-hidden="true" />
                    <span>{isEn ? "QRIS code copied" : "Kode QRIS tersalin"}</span>
                  </>
                ) : (
                  <>
                    <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{isEn ? "Copy QRIS string" : "Salin kode QRIS"}</span>
                  </>
                )}
              </button>
            </div>
          )}

          {(paymentMethod === "va" || paymentMethod === "bank_transfer") && (
            <div className="glass-inset flex flex-col gap-3 p-3.5">
              <div className="grid grid-cols-4 gap-1.5">
                {(Object.keys(BANK_DETAILS) as BankCode[]).map((bank) => {
                  const active = selectedBank === bank;
                  return (
                    <button
                      key={bank}
                      type="button"
                      onClick={() => setSelectedBank(bank)}
                      className={`rounded-full border py-1.5 text-[11px] font-semibold transition-colors ${
                        active
                          ? "border-white bg-white text-black"
                          : "border-white/12 bg-white/5 text-white/75 hover:bg-white/10"
                      }`}
                    >
                      {bank}
                    </button>
                  );
                })}
              </div>

              <div className="flex flex-col gap-2 rounded-xl border border-white/[0.08] bg-white/[0.04] p-3">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-medium text-[var(--text-secondary)]">
                    {bankInfo.name}
                  </span>
                  <span className="font-mono-num rounded-full bg-white/[0.08] px-2 py-0.5 text-[10px] text-[var(--accent)]">
                    {paymentMethod === "va" ? "VIRTUAL ACCOUNT" : "REKENING ESCROW"}
                  </span>
                </div>

                <div className="flex items-center justify-between gap-2">
                  <div>
                    <p className="font-mono-num text-[10px] uppercase text-[var(--text-muted)]">
                      {paymentMethod === "va"
                        ? isEn
                          ? "Virtual Account Number"
                          : "Nomor Virtual Account"
                        : isEn
                          ? "Account Number"
                          : "Nomor Rekening"}
                    </p>
                    <p className="font-mono-num mt-0.5 text-base font-bold tracking-[0.04em] text-[#f5f5f7]">
                      {paymentMethod === "va" ? vaNumber : bankInfo.accountNo}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      copyValue(
                        "acct",
                        paymentMethod === "va"
                          ? vaNumber.replace(/\s+/g, "")
                          : bankInfo.accountNo.replace(/-/g, "")
                      )
                    }
                    className="glass-pill glass-interactive inline-flex shrink-0 items-center gap-1 px-3 py-1.5 text-xs font-medium text-white"
                  >
                    {copiedKey === "acct" ? (
                      <>
                        <Check className="h-3.5 w-3.5 text-emerald-400" aria-hidden="true" />
                        <span>{isEn ? "Copied" : "Tersalin"}</span>
                      </>
                    ) : (
                      <>
                        <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                        <span>{isEn ? "Copy" : "Salin"}</span>
                      </>
                    )}
                  </button>
                </div>

                <div className="h-px w-full bg-white/[0.08]" />

                <div className="flex items-center justify-between text-xs">
                  <span className="text-[var(--text-secondary)]">
                    {isEn ? "Account holder" : "Atas nama"}
                  </span>
                  <span className="font-semibold text-[#f5f5f7]">PT Lintas Pangan Nusantara</span>
                </div>

                {paymentMethod === "bank_transfer" && (
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-[var(--text-secondary)]">
                      {isEn ? "Branch" : "Cabang"}
                    </span>
                    <span className="text-white/80">{bankInfo.branch}</span>
                  </div>
                )}

                <div className="flex items-center justify-between text-xs">
                  <span className="text-[var(--text-secondary)]">
                    {isEn ? "Exact amount" : "Nominal transfer"}
                  </span>
                  <button
                    type="button"
                    onClick={() => copyValue("amt", String(Math.round(totalIdr)))}
                    className="font-mono-num inline-flex items-center gap-1 font-bold text-[var(--accent)] hover:underline"
                  >
                    <span>{fmtRp(totalIdr)}</span>
                    {copiedKey === "amt" ? (
                      <Check className="h-3 w-3 text-emerald-400" aria-hidden="true" />
                    ) : (
                      <Copy className="h-3 w-3" aria-hidden="true" />
                    )}
                  </button>
                </div>
              </div>
            </div>
          )}

          <div className="flex flex-col gap-2">
            <button
              type="button"
              disabled={paying}
              onClick={confirmCartPayment}
              className="flex w-full items-center justify-center gap-2 rounded-full bg-white px-5 py-3 text-sm font-semibold text-black transition-colors hover:bg-white/90 disabled:opacity-50"
            >
              <span>
                {paying
                  ? isEn
                    ? "Confirming payment…"
                    : "Memverifikasi pembayaran…"
                  : isEn
                    ? `Confirm & Pay ${fmtRp(totalIdr)}`
                    : `Konfirmasi & Bayar ${fmtRp(totalIdr)}`}
              </span>
            </button>

            {externalPayUrl && (
              <a
                href={externalPayUrl}
                target="_blank"
                rel="noreferrer"
                className="glass-pill glass-interactive flex w-full items-center justify-center gap-1.5 px-4 py-2.5 text-xs font-medium text-white"
              >
                <span>{isEn ? "Open Online Payment Page" : "Buka Halaman Pembayaran Online"}</span>
                <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
              </a>
            )}
          </div>
        </>
      )}
    </section>
  );
}
