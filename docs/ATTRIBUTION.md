# Atribusi & Lisensi Data

Aplikasi ini menggabungkan data sintetis, snapshot publik, dan layanan terbuka.
Label pada API/UI membedakan sumber; jangan menyajikan fallback sebagai data live.

| Sumber | Dipakai untuk | Lisensi / syarat | Catatan kejujuran data |
|---|---|---|---|
| Data seed internal | Hub, komoditas, pembeli, armada, pengiriman | Milik proyek | **Sintetis** untuk kompetisi, bukan data operasional nyata |
| Bapanas (`harga-pangan-informasi`) | Harga konsumen provinsi | Data publik pemerintah; situs sumber | Label **SNAPSHOT** + tanggal periode, bukan realtime/bursa |
| PIHPS (`GetGridData1`) | Alternatif harga daerah | Data publik pemerintah | Fallback; endpoint per-daerah tidak stabil |
| Natural Earth 50m | Garis pantai/basemap vektor | Public domain | `frontend/public/geo/land-50m.geojson` |
| BMKG prakiraan desa/kelurahan | Prakiraan 3 hari × 3 jam, peringatan T5 | Data terbuka; wajib mencantumkan BMKG | Live via `api.bmkg.go.id` bila `BMKG_LIVE=true`; fallback **SIMULASI** bila gagal |
| BMKG gempa | Gempa terbaru (M, kedalaman, potensi tsunami) | Data terbuka; wajib mencantumkan BMKG | Live via `autogempa.json` |
| BMKG maritim | Peringatan gelombang tinggi | Data terbuka; wajib mencantumkan BMKG | Endpoint `dataweb.bmkg.go.id` menolak klien server (403); panel menampilkan tidak tersedia dan T5 memakai Open-Meteo/fallback |
| Open-Meteo Marine API | Gelombang/angin laut | CC BY 4.0 — atribusi "Open-Meteo" wajib | Hanya jika `WEATHER_LIVE=true`; kegagalan → **SIMULASI** |
| OSRM | Jarak/rute darat | ODbL untuk data OSM; hormati policy server demo publik | Tanpa `OSRM_URL` → fallback great-circle ×1.3 |
| Midtrans Snap | Pembayaran | Syarat layanan Midtrans | Tanpa server key → pembayaran **SIMULASI** |
| WhatsApp Cloud API | Notifikasi approval | Syarat Meta | Tanpa kredensial → simulator in-app (**SIMULASI**) |
| LLM opsional | Narasi rencana | Tergantung provider | Tanpa LLM → planner rule-based deterministik |

Teks atribusi terlihat di footer dashboard dan kontrol peta. Perbarui tabel ini
jika menambah sumber data baru.
