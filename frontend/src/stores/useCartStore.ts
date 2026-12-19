import { create } from "zustand";
import { persist } from "zustand/middleware";

export type CheckoutPaymentMethod = "qris" | "va" | "bank_transfer";
export type BankCode = "BCA" | "MANDIRI" | "BRI" | "BNI";

export interface CartInvoiceItem {
  orderId: string;
  kind: string;
  title: string;
  subtitle: string;
  amountIdr: number;
  redirectUrl: string | null;
  shipmentId?: string | null;
}

interface CartState {
  items: CartInvoiceItem[];
  paymentMethod: CheckoutPaymentMethod;
  selectedBank: BankCode;
  addItem: (item: CartInvoiceItem) => void;
  removeItem: (orderId: string) => void;
  toggleItem: (item: CartInvoiceItem) => void;
  clearItems: (orderIds?: string[]) => void;
  reconcileOrders: (pendingOrderIds: Set<string>) => void;
  setPaymentMethod: (method: CheckoutPaymentMethod) => void;
  setSelectedBank: (bank: BankCode) => void;
}

export const useCartStore = create<CartState>()(
  persist(
    (set) => ({
      items: [],
      paymentMethod: "qris",
      selectedBank: "BCA",
      addItem: (item) =>
        set((state) => {
          if (state.items.some((x) => x.orderId === item.orderId)) return state;
          return { items: [...state.items, item] };
        }),
      removeItem: (orderId) =>
        set((state) => ({
          items: state.items.filter((x) => x.orderId !== orderId),
        })),
      toggleItem: (item) =>
        set((state) => {
          const exists = state.items.some((x) => x.orderId === item.orderId);
          return {
            items: exists
              ? state.items.filter((x) => x.orderId !== item.orderId)
              : [...state.items, item],
          };
        }),
      clearItems: (orderIds) =>
        set((state) => ({
          items: orderIds
            ? state.items.filter((x) => !orderIds.includes(x.orderId))
            : [],
        })),
      reconcileOrders: (pendingOrderIds) =>
        set((state) => {
          const next = state.items.filter((x) => pendingOrderIds.has(x.orderId));
          return next.length === state.items.length ? state : { items: next };
        }),
      setPaymentMethod: (paymentMethod) => set({ paymentMethod }),
      setSelectedBank: (selectedBank) => set({ selectedBank }),
    }),
    { name: "lintaspangan-payment-cart-v1" }
  )
);
