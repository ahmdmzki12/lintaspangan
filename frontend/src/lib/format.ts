export function vehicleLabel(vehicle: string): string {
  const map: Record<string, string> = {
    auto: "Otomatis (Darat / Kapal)",
    reefer_truck: "Truk berpendingin",
    reefer_ship: "Kapal kargo reefer",
    pickup_box: "Mobil boks",
    multimodal: "Multimoda (Truk + Kapal)",
  };
  return map[vehicle] ?? vehicle;
}

export function priceSourceLabel(
  source: string | undefined,
  provider?: string,
  isEn = false
): string {
  const src = (source ?? "").toUpperCase();
  const prov = (provider ?? "").trim();

  if (src === "LIVE") {
    return isEn ? "Live Market" : "Harga Langsung";
  }
  if (src === "SNAPSHOT") {
    if (prov && prov.toUpperCase() !== "ACUAN") {
      return isEn ? `${prov} Data` : `Data ${prov}`;
    }
    return isEn ? "Official Snapshot" : "Data Resmi";
  }
  if (src === "CACHE") {
    return isEn ? "Cached Quote" : "Cache Resmi";
  }
  if (src === "OVERRIDE") {
    return isEn ? "Manual Adjustment" : "Penyesuaian Manual";
  }
  if (src === "SIMULASI") {
    return isEn ? "Simulated Estimate" : "Estimasi Simulasi";
  }
  if (src === "SYNTHETIC_REF" || src === "ACUAN" || src === "") {
    return isEn ? "Reference Price" : "Harga Acuan";
  }
  return source ?? (isEn ? "Reference Price" : "Harga Acuan");
}

