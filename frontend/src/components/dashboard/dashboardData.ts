export type LangCode = "ID" | "EN";

export const COPY = {
  ID: {
    navDashboard: "Dasbor",
    navWeather: "Cuaca",
    navAllocation: "Alokasi",
    navDeparture: "Keberangkatan",
    navInvoice: "Invoice",
    apiConnected: "API TERHUBUNG",
    crawlActive: "DATA BAPANAS · PIHPS",
    eyebrow: "DASBOR LOGISTIK  /  INDONESIA",
    heroTitle: "Pantau jalur pangan.",
    heroSubtitle: "Lihat pergerakan barang pokok dan antisipasi cuaca di sepanjang rute pengiriman.",
    planRoute: "Rencanakan rute",
    mapTitle: "Peta perjalanan",
    weatherActive: "Cuaca aktif",
    weatherInactive: "Cuaca disembunyikan",
    nationalMap: "Peta nasional",
    legendRoute: "Rute pengiriman",
    legendRainPotential: "Potensi hujan",
    legendModerateRain: "Hujan sedang",
    baseMapCredit: "PETA DASAR: NATURAL EARTH",
    forecastTitle: "Prakiraan cuaca",
    forecastSubtitle: "Pada estimasi waktu lintas",
    waypointsHeader: "TITIK LINTAS",
    localTimeHeader: "WAKTU SETEMPAT",
    percentCaption: "Persentase = peluang hujan",
    summaryTitle: "Ringkasan pengiriman",
    cardRoute: "RUTE PENGIRIMAN",
    cardCargo: "MUATAN BARANG POKOK",
    cardMode: "MODA PENGIRIMAN",
    cardEta: "ESTIMASI TIBA",
    footerBrand: "Lintas Pangan  /  Pemantauan distribusi Indonesia",
    footerSource: "Sumber data: Backend API, Bapanas/PIHPS & BMKG.",
  },
  EN: {
    navDashboard: "Dashboard",
    navWeather: "Weather",
    navAllocation: "Allocation",
    navDeparture: "Departures",
    navInvoice: "Invoices",
    apiConnected: "API CONNECTED",
    crawlActive: "BAPANAS · PIHPS DATA",
    eyebrow: "LOGISTICS DASHBOARD  /  INDONESIA",
    heroTitle: "Track food corridors.",
    heroSubtitle: "Monitor staple cargo movement and anticipate weather along sea delivery routes.",
    planRoute: "Plan route",
    mapTitle: "Voyage map",
    weatherActive: "Weather active",
    weatherInactive: "Weather hidden",
    nationalMap: "National map",
    legendRoute: "Shipping route",
    legendRainPotential: "Rain potential",
    legendModerateRain: "Moderate rain",
    baseMapCredit: "BASE MAP: NATURAL EARTH",
    forecastTitle: "Weather forecast",
    forecastSubtitle: "At estimated crossing time",
    waypointsHeader: "WAYPOINTS",
    localTimeHeader: "LOCAL TIME",
    percentCaption: "Percentage = rain chance",
    summaryTitle: "Shipment summary",
    cardRoute: "SHIPPING ROUTE",
    cardCargo: "STAPLE CARGO",
    cardMode: "TRANSPORT MODE",
    cardEta: "ESTIMATED ARRIVAL",
    footerBrand: "Lintas Pangan  /  Indonesia distribution monitor",
    footerSource: "Data sources: Backend API, Bapanas/PIHPS & BMKG.",
  },
} as const;

export const COMMODITY_CATEGORY_ORDER = [
  "PERIKANAN",
  "HORTIKULTURA",
  "DAGING",
  "TELUR",
  "SUSU",
  "PANGAN_POKOK",
  "SEMBAKO",
] as const;

export function commodityCategoryLabel(cls: string, isEn = false): string {
  switch (cls.toUpperCase()) {
    case "PERIKANAN":
      return isEn ? "Fisheries" : "Perikanan";
    case "HORTIKULTURA":
      return isEn ? "Horticulture" : "Hortikultura";
    case "DAGING":
      return isEn ? "Meat & Poultry" : "Daging & Unggas";
    case "TELUR":
      return isEn ? "Eggs" : "Telur";
    case "SUSU":
      return isEn ? "Dairy" : "Susu";
    case "PANGAN_POKOK":
      return isEn ? "Staple Grains" : "Pangan Pokok";
    case "SEMBAKO":
      return isEn ? "Pantry Essentials" : "Sembako";
    default:
      return cls;
  }
}

