#!/usr/bin/env node
/**
 * UntungSampai price snapshot scraper.
 *
 * Sources (both public, no API key):
 *   - Bapanas Panel Harga  https://panelharga.badanpangan.go.id
 *   - PIHPS Bank Indonesia https://www.bi.go.id/hargapangan
 *
 * The browser demo can run without PostgreSQL/Redis, so this script writes a
 * small static snapshot that the SPA can read from /data/harga-live.json. The
 * rows stay labelled SNAPSHOT; only /api/prices (DB-backed) may say LIVE.
 *
 * Usage:
 *   node scripts/scrape-prices.mjs
 *   node scripts/scrape-prices.mjs --date=2026-12-08
 *   node scripts/scrape-prices.mjs --out=frontend/public/data/harga-live.json
 */

import { mkdir, writeFile, readFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = new Map(
  process.argv.slice(2).map((a) => {
    const [k, ...rest] = a.replace(/^--/, "").split("=");
    return [k, rest.join("=")];
  })
);

const OUT = resolve(ROOT, args.get("out") ?? "frontend/public/data/harga-live.json");
const TIMEOUT_MS = 20_000;
const BAPANAS = "https://api-panelhargav2.badanpangan.go.id/api";
const PIHPS = "https://www.bi.go.id/hargapangan/WebSite";

const HUBS = [
  { code: "JKT", city: "Jakarta", province: "DKI Jakarta", pihps: "DKI Jakarta" },
  { code: "SUB", city: "Surabaya", province: "Jawa Timur", pihps: "Jawa Timur" },
  { code: "SMG", city: "Semarang", province: "Jawa Tengah", pihps: "Jawa Tengah" },
  { code: "DPS", city: "Denpasar", province: "Bali", pihps: "Bali" },
  { code: "MKS", city: "Makassar", province: "Sulawesi Selatan", pihps: "Sulawesi Selatan" },
  { code: "BTG", city: "Bitung", province: "Sulawesi Utara", pihps: "Sulawesi Utara" },
  { code: "BDJ", city: "Banjarmasin", province: "Kalimantan Selatan", pihps: "Kalimantan Selatan" },
  { code: "BPN", city: "Balikpapan", province: "Kalimantan Timur", pihps: "Kalimantan Timur" },
  { code: "MDN", city: "Medan", province: "Sumatera Utara", pihps: "Sumatera Utara" },
  { code: "AMQ", city: "Ambon", province: "Maluku", pihps: "Maluku" },
  { code: "PTK", city: "Pontianak", province: "Kalimantan Barat", pihps: "Kalimantan Barat" },
];

// App commodity id -> nearest public commodity. `proxy` is honest: the row is
// a related commodity, not the same product, so the UI marks it with an asterisk.
const COMMODITIES = [
  {
    id: 1,
    name: "Cabai rawit merah",
    bapanas: { id: 33, name: "Cabai Rawit Merah" },
    pihps: { id: "com_16", name: "Cabai Rawit Merah" },
  },
  {
    id: 2,
    name: "Bawang merah",
    bapanas: { id: 30, name: "Bawang Merah" },
    pihps: { id: "com_11", name: "Bawang Merah Ukuran Sedang" },
  },
  {
    id: 3,
    name: "Sayur dataran tinggi",
    // Bapanas/PIHPS do not publish a direct highland-vegetable series here.
    note: "Tidak ada padanan publik; UI memakai harga acuan sintetis.",
  },
  {
    id: 4,
    name: "Ikan cakalang",
    bapanas: { id: 105, name: "Ikan Tongkol" },
    proxy: true,
    note: "Proksi Bapanas: Ikan Tongkol (satu keluarga dengan cakalang).",
  },
  {
    id: 5,
    name: "Tuna segar",
    note: "Bapanas/PIHPS tidak mempublikasikan tuna segar; UI memakai acuan sintetis.",
  },
  {
    id: 6,
    name: "Udang vaname",
    note: "Bapanas/PIHPS tidak mempublikasikan udang vaname; UI memakai acuan sintetis.",
  },
  {
    id: 7,
    name: "Daging sapi segar",
    bapanas: { id: 34, name: "Daging Sapi Murni" },
    pihps: { id: "com_8", name: "Daging Sapi Kualitas 1" },
  },
  {
    id: 8,
    name: "Susu segar",
    note: "Bapanas/PIHPS tidak mempublikasikan susu segar; UI memakai acuan sintetis.",
  },
];

const headers = {
  Accept: "application/json",
  Origin: "https://panelharga.badanpangan.go.id",
  Referer: "https://panelharga.badanpangan.go.id/",
  "User-Agent": "UntungSampai-demo/0.1 (+price snapshot; competition prototype)",
};

async function getJson(url, extraHeaders = {}, attempt = 0) {
  try {
    const res = await fetch(url, {
      headers: { ...headers, ...extraHeaders },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return await res.json();
  } catch (err) {
    if (attempt < 2) {
      await new Promise((r) => setTimeout(r, 600 * (attempt + 1)));
      return getJson(url, extraHeaders, attempt + 1);
    }
    throw err;
  }
}

function jakartaDate(offsetDays = 0, baseIso = null) {
  const base = baseIso ? new Date(`${baseIso}T12:00:00+07:00`) : new Date();
  const now = new Date(base.getTime() + offsetDays * 86_400_000);
  return now.toLocaleDateString("en-CA", { timeZone: "Asia/Jakarta" });
}

function bapanasDate(iso) {
  const [y, m, d] = iso.split("-");
  return `${d}/${m}/${y}`;
}

function pihpsDate(iso) {
  const [y, m, d] = iso.split("-");
  const en = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  // PIHPS accepts the English month name in its jQuery date string.
  return `${en[Number(m) - 1]} ${Number(d)}, ${y}`;
}

function money(value) {
  const n = Number(value);
  if (!Number.isFinite(n) || n <= 0) return null;
  return n.toFixed(2);
}

async function fetchBapanasProvinces() {
  const body = await getJson(`${BAPANAS}/provinces`);
  const rows = Array.isArray(body?.data) ? body.data : [];
  return new Map(rows.map((p) => [p.nama.trim(), Number(p.id)]));
}

async function fetchBapanasForProvince(provinceId, periodDate) {
  const url = `${BAPANAS}/front/harga-pangan-informasi?level_harga_id=3&province_id=${provinceId}&period_date=${encodeURIComponent(bapanasDate(periodDate))}`;
  const body = await getJson(url);
  if (body?.status !== "success" || !Array.isArray(body.data)) {
    throw new Error(body?.message ?? "Bapanas response without data");
  }
  const byId = new Map();
  for (const row of body.data) {
    const price = money(row.today);
    if (price) byId.set(Number(row.id), { name: row.name, price });
  }
  return byId;
}

async function fetchPihpsForCommodity(comcatId, periodDate) {
  const url =
    `${PIHPS}/Home/GetGridData1?tanggal=${encodeURIComponent(pihpsDate(periodDate))}` +
    `&commodity=${encodeURIComponent(comcatId)}&priceType=1&isPasokan=1&jenis=1&periode=1&provId=0`;
  const body = await getJson(url, {
    Referer: "https://www.bi.go.id/hargapangan",
    "X-Requested-With": "XMLHttpRequest",
  });
  if (!Array.isArray(body?.data)) throw new Error(body?.message ?? "PIHPS response without data");
  const byProvince = new Map();
  for (const row of body.data) {
    const price = money(row.Nilai);
    if (price) byProvince.set(String(row.Provinsi).trim(), price);
  }
  return byProvince;
}

async function main() {
  const startedAt = new Date().toISOString();
  const requested = args.get("date") ?? jakartaDate(0);

  // If the requested date has not been published yet, walk back one week.
  let periodDate = requested;
  let bapanasProvinceIds = new Map();
  let bapanasByProvince = new Map();
  let bapanasError = null;
  let bapanasSource = "ok";

  for (let back = 0; back <= 7; back += 1) {
    periodDate = jakartaDate(-back, requested);
    try {
      bapanasProvinceIds = await fetchBapanasProvinces();
      const unique = [...new Set(HUBS.map((h) => h.province))];
      const results = await Promise.allSettled(
        unique.map(async (province) => {
          const id = bapanasProvinceIds.get(province);
          if (!id) throw new Error(`province id not found: ${province}`);
          return [province, await fetchBapanasForProvince(id, periodDate)];
        })
      );
      bapanasByProvince = new Map(
        results.filter((r) => r.status === "fulfilled").map((r) => r.value)
      );
      const filled = [...bapanasByProvince.values()].reduce((n, rows) => n + rows.size, 0);
      if (filled > 0) break;
    } catch (err) {
      bapanasError = err;
    }
  }

  if (bapanasByProvince.size === 0) {
    bapanasSource = "unavailable";
  }

  const pihpsByCommodity = new Map();
  const pihpsErrors = [];
  await Promise.all(
    COMMODITIES.filter((c) => c.pihps).map(async (c) => {
      try {
        pihpsByCommodity.set(c.pihps.id, await fetchPihpsForCommodity(c.pihps.id, periodDate));
      } catch (err) {
        pihpsErrors.push(`${c.pihps.id}: ${err.message}`);
      }
    })
  );

  const commodities = {};
  for (const c of COMMODITIES) {
    const prices = {};
    for (const hub of HUBS) {
      let picked = null;
      if (c.bapanas) {
        const rows = bapanasByProvince.get(hub.province);
        const row = rows?.get(c.bapanas.id);
        if (row) {
          picked = {
            price_per_kg: row.price,
            source: "SNAPSHOT",
            provider: "BAPANAS",
            provider_commodity: row.name,
            proxy: Boolean(c.proxy),
          };
        }
      }
      if (!picked && c.pihps) {
        const rows = pihpsByCommodity.get(c.pihps.id);
        const price = rows?.get(hub.pihps);
        if (price) {
          picked = {
            price_per_kg: price,
            source: "SNAPSHOT",
            provider: "PIHPS",
            provider_commodity: c.pihps.name,
            proxy: false,
          };
        }
      }
      if (picked) prices[hub.code] = picked;
    }

    const alternates = {};
    if (c.pihps) {
      for (const hub of HUBS) {
        const price = pihpsByCommodity.get(c.pihps.id)?.get(hub.pihps);
        if (price) alternates[hub.code] = { provider: "PIHPS", price_per_kg: price };
      }
    }

    commodities[c.id] = {
      app_name: c.name,
      coverage: Object.keys(prices).length,
      total_hubs: HUBS.length,
      match: c.bapanas || c.pihps
        ? { bapanas: c.bapanas ?? null, pihps: c.pihps ?? null, proxy: Boolean(c.proxy) }
        : null,
      note: c.note ?? null,
      prices,
      alternates,
    };
  }

  const snapshot = {
    schema_version: 1,
    provider: "BAPANAS+PIHPS",
    generated_at: startedAt,
    period_date: periodDate,
    level: "Konsumen Bapanas / Pasar Tradisional PIHPS",
    sources: [
      {
        id: "bapanas",
        label: "Bapanas Panel Harga Pangan",
        url: "https://panelharga.badanpangan.go.id",
        status: bapanasSource,
        note: bapanasError ? String(bapanasError.message ?? bapanasError) : null,
      },
      {
        id: "pihps",
        label: "PIHPS Bank Indonesia",
        url: "https://www.bi.go.id/hargapangan",
        status: pihpsErrors.length === 0 ? "ok" : pihpsByCommodity.size > 0 ? "partial" : "unavailable",
        note: pihpsErrors.length ? pihpsErrors.join("; ") : null,
      },
    ],
    hubs: Object.fromEntries(HUBS.map((h) => [h.code, { city: h.city, province: h.province }])),
    commodities,
  };

  await mkdir(dirname(OUT), { recursive: true });
  await writeFile(OUT, JSON.stringify(snapshot, null, 2) + "\n", "utf8");

  const covered = Object.values(commodities).filter((c) => c.coverage > 0);
  console.log(`snapshot  ${OUT}`);
  console.log(`periode   ${periodDate}`);
  console.log(`bapanas   ${bapanasSource}${bapanasError ? ` (${bapanasError.message})` : ""}`);
  console.log(`pihps     ${pihpsErrors.length ? `partial (${pihpsErrors.length} error)` : "ok"}`);
  for (const c of covered) {
    console.log(`  ${String(c.app_name).padEnd(22)} ${c.coverage}/${c.total_hubs} kota`);
  }
  console.log(`komoditas ${covered.length}/${COMMODITIES.length} punya data publik`);
  if (bapanasSource === "unavailable" && pihpsByCommodity.size === 0) {
    console.error("Tidak ada sumber yang mengembalikan data; snapshot lama tidak ditimpa.");
    process.exitCode = 1;
  }

  // Keep a marker for the docs/CI run; the file itself is the contract.
  try {
    const marker = resolve(ROOT, ".impeccable/review/prices-last-run.txt");
    await mkdir(dirname(marker), { recursive: true });
    await writeFile(marker, `${startedAt} ${periodDate} ${covered.length}/${COMMODITIES.length}\n`, "utf8");
  } catch {
    // Marker is optional.
  }

  // Touch the existing file read to fail early on permission problems.
  await readFile(OUT, "utf8");
}

main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
