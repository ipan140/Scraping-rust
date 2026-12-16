# scraper-rust

Web scraper modular berbasis **Rust** dan **WebDriver (`thirtyfour`)** dengan konfigurasi YAML, isolasi error per kategori, screenshot otomatis saat gagal, serta dukungan output **JSON**, **JSONL**, dan **CSV**.

## Fitur Utama

- **Konfigurasi YAML & `.env`**: Pengaturan WebDriver, timeout, rate limit, kategori, pagination (`next_button`, `query_param`, `none`), dan selector dinamis.
- **Isolasi Error & Screenshot Otomatis**: Kegagalan pada satu kategori tidak menghentikan kategori lain, dan otomatis menyimpan screenshot ke `artifacts/screenshots/`.
- **Output Fleksibel**: Mendukung ekspor ke `json`, `jsonl`, dan `csv` di folder `output/`.
- **Dukungan Docker**: Siap dijalankan dengan `docker compose` bersama `selenium/standalone-chrome`.

## Quick Start (Lokal)

1. Salin `.env.example` menjadi `.env` (opsional):
   ```powershell
   Copy-Item .env.example .env
   ```
2. Jalankan ChromeDriver:
   ```powershell
   .\chromedriver-win64\chromedriver.exe --port=9515
   ```
3. Jalankan scraper:
   ```powershell
   cargo run -- --format json
   ```

## Quick Start (Docker)

```powershell
docker compose up --build
```

## Opsi CLI

| Flag | Deskripsi | Default |
| :--- | :--- | :--- |
| `-c, --category <NAME>` | Filter scraping untuk satu kategori tertentu | Semua kategori |
| `-f, --format <FORMAT>` | Format output (`json`, `jsonl`, `csv`) | `json` |
| `--headless <true\|false>` | Override mode headless dari konfigurasi | `true` |
| `--config <DIR>` | Path ke direktori konfigurasi | `config` |

## Lisensi

Proyek ini menggunakan lisensi [MIT](LICENSE).
