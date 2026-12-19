import { create } from "zustand";
import { persist } from "zustand/middleware";

export type VehicleKind = "auto" | "reefer_ship" | "reefer_truck" | "pickup_box" | "multimodal";

export interface ManifestLine {
  id: string;
  commodityId: number;
  weightKg: number;
}

export interface RecordedDeparture {
  id: string;
  refCode: string;
  originCode: string;
  destCode: string;
  vehicle: VehicleKind;
  departIso: string;
  etaIso: string;
  manifest: ManifestLine[];
  status: "TERCATAT" | "DRAF";
  createdAt: string;
}

interface RoutePlanState {
  originCode: string;
  destCode: string;
  vehicle: VehicleKind;
  shipmentRef: string;
  departIso: string;
  selectedSchedule: "now" | "shift6h";
  activeShipmentId: string | null;
  manifest: ManifestLine[];
  recorded: RecordedDeparture[];
  setOriginCode: (code: string) => void;
  setDestCode: (code: string) => void;
  setVehicle: (vehicle: VehicleKind) => void;
  setShipmentRef: (ref: string) => void;
  setDepartIso: (iso: string) => void;
  setSelectedSchedule: (s: "now" | "shift6h") => void;
  setActiveShipmentId: (id: string | null) => void;
  setManifest: (items: ManifestLine[]) => void;
  updateManifestLine: (id: string, patch: Partial<ManifestLine>) => void;
  addManifestLine: (commodityId: number, weightKg?: number) => void;
  removeManifestLine: (id: string) => void;
  saveRecordedDeparture: (dep: RecordedDeparture) => void;
}

export function generateUniqueRef(): string {
  const now = new Date();
  const ymd = now.toISOString().slice(0, 10).replace(/-/g, "");
  const hm = `${String(now.getHours()).padStart(2, "0")}${String(now.getMinutes()).padStart(2, "0")}`;
  const suffix = Math.random().toString(36).slice(2, 5).toUpperCase();
  return `LP-${ymd}-${hm}-${suffix}`;
}

function defaultDepartIso(): string {
  const now = new Date();
  now.setMinutes(0, 0, 0);
  return now.toISOString();
}

export const useRoutePlanStore = create<RoutePlanState>()(
  persist(
    (set) => ({
      originCode: "SUB",
      destCode: "MKS",
      vehicle: "auto",
      shipmentRef: generateUniqueRef(),
      departIso: defaultDepartIso(),
      selectedSchedule: "now",
      activeShipmentId: null,
      manifest: [],
      recorded: [],
      setOriginCode: (originCode) => set({ originCode }),
      setDestCode: (destCode) => set({ destCode }),
      setVehicle: (vehicle) => set({ vehicle }),
      setShipmentRef: (shipmentRef) => set({ shipmentRef }),
      setDepartIso: (departIso) => set({ departIso }),
      setSelectedSchedule: (selectedSchedule) => set({ selectedSchedule }),
      setActiveShipmentId: (activeShipmentId) => set({ activeShipmentId }),
      setManifest: (manifest) => set({ manifest }),
      updateManifestLine: (id, patch) =>
        set((state) => ({
          manifest: state.manifest.map((row) => (row.id === id ? { ...row, ...patch } : row)),
        })),
      addManifestLine: (commodityId, weightKg = 1000) =>
        set((state) => ({
          manifest: [
            ...state.manifest,
            { id: `m-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, commodityId, weightKg },
          ],
        })),
      removeManifestLine: (id) =>
        set((state) => ({
          manifest: state.manifest.filter((row) => row.id !== id),
        })),
      saveRecordedDeparture: (dep) =>
        set((state) => ({
          recorded: [dep, ...state.recorded.filter((r) => r.id !== dep.id)].slice(0, 15),
          activeShipmentId: dep.id.startsWith("dep-") ? state.activeShipmentId : dep.id,
        })),
    }),
    { name: "lintaspangan-route-plan-v4" }
  )
);
