# Riset API harga publik (Bapanas & PIHPS)

Catatan ini mendokumentasikan endpoint yang benar-benar dipanggil `scripts/scrape-prices.mjs`.
Semua harga publik dipakai sebagai **SNAPSHOT**, bukan LIVE, karena tidak ada adapter streaming
dan data sumber dipublikasikan harian.

## Bapanas Panel Harga Pangan

Basis: `https://api-panelhargav2.badanpangan.go.id/api`

| Endpoint | Status | Catatan |
|---|---|---|
| `GET /provinces` | publik | daftar provinsi + id |
| `GET /cities` | publik | daftar kab/kota |
| `GET /front/harga-pangan-informasi` | publik | dipakai scraper |
| `GET /front/harga-peta-provinsi` | publik | peta harga per provinsi |
| `GET /front/komoditas` | butuh API key | key tidak ada di bundle publik |
| `GET /front/harga-pangan-table*` | butuh API key | tidak dipakai |
| `GET /front/table-rekapitulasi*` | butuh API key | tidak dipakai |

Request yang terverifikasi:

```
GET /front/harga-pangan-informasi
  ?level_harga_id=3
  &province_id=11
  &period_date=08%2F12%2F2026
```

- `level_harga_id=3` = konsumen.
- Tanggal **wajib** `dd/mm/yyyy`; format `yyyy-mm-dd` menghasilkan `InvalidFormatException`.
- Satu request mengembalikan semua komoditas untuk satu provinsi, jadi scraper memanggil 11
  provinsi hub, bukan 11 × 8 komoditas.
- Harga yang dipakai: field `today` (string desimal) dan `id` komoditas.

### Pemetaan hub → provinsi Bapanas

| Hub | Provinsi | ID |
|---|---|---|
| JKT | DKI Jakarta | 11 |
| SUB | Jawa Timur | 15 |
| SMG | Jawa Tengah | 13 |
| DPS | Bali | 17 |
| MKS | Sulawesi Selatan | 27 |
| BTG | Sulawesi Utara | 25 |
| BDJ | Kalimantan Selatan | 22 |
| BPN | Kalimantan Timur | 23 |
| MDN | Sumatera Utara | 2 |
| AMQ | Maluku | 31 |
| PTK | Kalimantan Barat | 20 |

### Pemetaan komoditas

| App | Nama app | Bapanas ID | Nama sumber | Catatan |
|---|---|---|---|---|
| 1 | Cabai rawit merah | 33 | Cabai Rawit Merah | langsung |
| 2 | Bawang merah | 30 | Bawang Merah | langsung |
| 4 | Ikan cakalang | 105 | Ikan Tongkol | **proksi** (satu keluarga) |
| 7 | Daging sapi segar | 34 | Daging Sapi Murni | langsung |
| 3 | Sayur dataran tinggi | — | — | tidak ada padanan; sintetis |
| 5 | Tuna segar | — | — | tidak ada padanan; sintetis |
| 6 | Udang vaname | — | — | tidak ada padanan; sintetis |
| 8 | Susu segar | — | — | tidak ada padanan; sintetis |

## PIHPS Bank Indonesia

Basis: `https://www.bi.go.id/hargapangan/WebSite`

| Endpoint | Status | Catatan |
|---|---|---|
| `GET /Home/GetRefPriceType` | publik | `1` pasar tradisional, `2` pasar modern, `3` pedagang besar, `4` produsen |
| `GET /Home/GetGridData1` | publik | data nasional per komoditas, dipakai sebagai fallback |
| `GET /Home/GetGridDataDaerah` | tidak stabil | sering `{"data":[]}` atau `ECONNRESET` |

`GetGridData1` yang berhasil:

```
GET /Home/GetGridData1
  ?tanggal=Dec%208%2C%202026
  &commodity=com_14
  &priceType=1
  &isPasokan=1
  &jenis=1
  &periode=1
  &provId=0
```

- Tanggal memakai format tampilan PIHPS, mis. `Dec 8, 2026`.
- `commodity` menerima id numerik lama (mis. `7`) atau id baru (`com_14`); hasilnya berbeda.
- `GetGridDataDaerah` dicoba dengan cookie sesi nyata, rentang `2026-11-30..2026-12-08`, dan
  `comcat_id=com_14`, tetapi tetap kosong/reset. Karena itu PIHPS bukan sumber utama.
- ID provinsi PIHPS berbeda dari Bapanas: DKI Jakarta 13, Jawa Barat 12, Jawa Tengah 14,
  Jawa Timur 16, Sulawesi Selatan 26, Sulawesi Utara 29.

## Output scraper

`node scripts/scrape-prices.mjs` menulis `frontend/public/data/harga-live.json`:

```json
{
  "schema_version": 1,
  "provider": "BAPANAS+PIHPS",
  "period_date": "2026-12-08",
  "commodities": {
    "1": {
      "coverage": 11,
      "prices": {
        "JKT": {
          "price_per_kg": "85500.00",
          "source": "SNAPSHOT",
          "provider": "BAPANAS",
          "provider_commodity": "Cabai Rawit Merah",
          "proxy": false
        }
      }
    }
  }
}
```

`cargo run --bin import_prices` membaca file itu dan menulis baris `SNAPSHOT` ke
`regional_market_prices`, termasuk `raw` berisi provider/nama komoditas/proksi. Baris
`SYNTHETIC_REF` untuk tanggal yang sama dihapus agar tidak ada duplikat harga.

## Adapter Rust

`backend/src/providers/price/bapanas.rs` mengimplementasikan jalur yang sama untuk runtime:

- `BapanasClient::fetch_province(province_id, date)` — satu request per provinsi.
- `refresh_snapshots(db, date)` — menarik 4 provinsi sekaligus (concurrency 4), menulis baris
  `SNAPSHOT` + `raw` (provider/nama komoditas/proksi), dan menghapus `SYNTHETIC_REF` yang tertimpa.
- `POST /api/prices/refresh` memanggilnya; `bin/prewarm` memanggilnya lalu mengisi sel yang tidak
  punya padanan dengan `SYNTHETIC_REF`.
- Tanggal default memakai WIB (`jakarta_today`), bukan UTC.
- Lima tes wiremock mengunci format tanggal, parsing angka, envelope error, dan pemetaan komoditas.

## Rantai resolver runtime

`backend/src/providers/price/resolver.rs` menyusun harga per `(komoditas, hub)` dengan urutan:

1. **OVERRIDE** — `demo:override:price:{commodity}:{hub}` di Redis (selalu SIMULASI).
2. **LIVE** — baris Bapanas hasil `POST /api/prices/refresh` / prewarm.
3. **CACHE** — `price:snap:{commodity}:{hub}` di Redis hasil prewarm.
4. **SNAPSHOT** — baris `regional_market_prices` terbaru (≤ 72 jam) dari DB.
5. **SYNTHETIC_REF** — deterministik bila tidak ada sumber yang layak.

Aturan yang terverifikasi:

- Data lebih tua dari 72 jam ditolak → `SYNTHETIC_REF`.
- Lonjakan/penurunan > 40% terhadap median dianggap anomali → `SYNTHETIC_REF`.
- `POST /api/prices/refresh` dan `bin/prewarm` memakai lock `lock:price-refresh`; scheduler
  05:30 WIB berjalan di proses backend.
- Override Redis terverifikasi mengubah sumber baris SUB menjadi `OVERRIDE` dan margin kandidat.

## Batasan yang harus disebut di demo

- Harga Bapanas adalah harga harian level konsumen, bukan realtime atau harga bursa.
- Ikan cakalang memakai proksi Ikan Tongkol; UI menandai dengan `*`.
- Empat komoditas tidak punya padanan publik dan tetap memakai data sintetis.
- PIHPS per-daerah belum dipakai karena respons kosong/reset; hanya Bapanas yang aktif.
- Penjadwalan 05:30 dan lock Redis sudah ada, tetapi bergantung pada Redis yang hidup.
