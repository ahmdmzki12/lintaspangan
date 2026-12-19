export interface BmkgArea {
  adm4: string;
  provinsi: string;
  kotkab: string;
  kecamatan: string;
  desa: string;
  lat: number;
  lon: number;
}

export interface BmkgSlot {
  local_datetime: string | null;
  t: number | null;
  hu: number | null;
  ws: number | null;
  wd: string | null;
  weather_desc: string | null;
  tp: number | null;
  vs_text: string | null;
}

export interface BmkgDay {
  date: string;
  slots: BmkgSlot[];
}

export interface BmkgForecast {
  source: string;
  area: BmkgArea;
  days: BmkgDay[];
  fetched_at: string;
}

export interface BmkgQuake {
  tanggal: string;
  jam: string;
  magnitude: string;
  kedalaman: string;
  wilayah: string;
  potensi: string;
  dirasakan: string;
  coordinates: string;
}

export interface BmkgWaveArea {
  code: string;
  name: string;
  category: string;
}

export interface BmkgWaveRegion {
  region: string;
  valid_from: string;
  valid_until: string;
  time_zone: string;
  synoptic: string;
  areas: BmkgWaveArea[];
}

export const BMKG_ATTRIBUTION =
  "Sumber: Badan Meteorologi, Klimatologi, dan Geofisika (BMKG)";

export function parseBmkgQuake(gempa: BmkgQuake | null | undefined) {
  if (!gempa?.coordinates) return null;
  const parts = gempa.coordinates.split(",").map((s) => Number(s.trim()));
  if (parts.length < 2 || !Number.isFinite(parts[0]) || !Number.isFinite(parts[1])) {
    return null;
  }
  const potensiLower = (gempa.potensi || "").toLowerCase();
  const tsunami = potensiLower.includes("tsunami") && !potensiLower.includes("tidak berpotensi");
  return {
    lat: parts[0],
    lon: parts[1],
    magnitude: gempa.magnitude,
    wilayah: gempa.wilayah,
    tsunami,
  };
}
