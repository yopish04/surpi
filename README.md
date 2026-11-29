# Strata Studio

Aplikasi desktop Windows untuk pengolahan data tambang: membuka, mengedit, dan menganalisis
file string (`.str`) dan DTM (`.dtm`) bergaya Surpac. Ditulis dengan Rust + [egui/eframe](https://github.com/emilk/egui).

![Strata Studio – DTM 3D](docs/screenshots/dtm3d.png)

## Fitur

- **File**: baca & tulis `.str` dan `.dtm`, teks maupun biner (termasuk header, axis line, field deskripsi D1…D100), Navigator file, Preview, Properties.
- **Layer**: banyak layer, tampil/sembunyi, layer aktif; style gambar dari file `.ssi`.
- **Grafis**: tampilan plan dan 3D (GPU), orbit / pan / zoom, latar hitam/putih, grid koordinat, label, marker titik, pewarnaan elevasi, lighting & transparansi DTM, skala Z.
- **Digitising & edit**: titik baru, tutup segmen, hapus titik terakhir, follow segment, midpoint, string baru, insert point, break/join, reverse, open/close, renumber, hapus segmen/string, undo/redo.
- **Surface**: Create DTM dari layer (Delaunay + breakline + boundary string), contour DTM, volume ke elevasi, cut & fill antar DTM (grid, dan eksak per segmen boundary).
- **Inquire / ukur**: jarak & bearing (DDD.MMSS), panjang 2D/3D, luas segmen, gradien, laporan string file.
- **Function chooser**: ketik nama fungsi (`CREATE DTM`, `VOLUME`, `ZOOM ALL`, …) lalu Enter.

Aturan format dan nilai bawaan yang dipakai, beserta asal tiap nilai, tercatat di [`app/MECHANICS.md`](app/MECHANICS.md) dan [`app/mechanics.json`](app/mechanics.json).

## Build

Butuh [Rust](https://rustup.rs) (stable).

```powershell
cd app
cargo build --release
.\target\release\strata_studio.exe
```

Menjalankan dengan file langsung:

```powershell
.\target\release\strata_studio.exe ..\samples\sample_pit.str ..\samples\sample_pit.dtm
```

Opsi baris perintah:

| Opsi | Fungsi |
|---|---|
| `--demo-3d` | mulai dengan sample pit yang sudah di-triangulasi dan tampil 3D |
| `--screenshot <file.png>` | gambar ~120 frame, simpan tangkapan layar, lalu keluar |

> Toolchain GNU (`x86_64-pc-windows-gnu`) juga bisa dipakai. Crate `webbrowser` diganti stub lokal di
> `app/vendor/webbrowser` supaya tidak butuh library impor Windows tambahan.

## Test

```powershell
cd app
cargo test
```

Beberapa test memakai data demo di `../demo_data` (di luar repo). Kalau folder itu tidak ada, test tersebut
dilewati. Test data besar dijalankan dengan `cargo test --release -- --ignored --nocapture`.

## Struktur

```
app/                 crate Rust (strata_studio)
  src/
    main.rs          titik masuk, argumen baris perintah
    app.rs, ui.rs    state aplikasi dan tata letak jendela
    files.rs         baca/tulis .str dan .dtm
    binfmt.rs        file .str/.dtm versi biner (binary=on)
    model.rs         layer, segmen, titik
    graphics.rs, gpu*.rs, view.rs, nav.rs   tampilan plan/3D dan navigasi
    digitiser.rs, edit*.rs                  digitising dan edit string
    surface.rs       pembuatan DTM, contour
    volume.rs        volume dan cut & fill
    styles.rs, style_draw.rs                style gambar dari file .ssi
    toolbar.rs, tools.rs, dialogs.rs        toolbar, alat, dialog
    tests.rs         unit test
  MECHANICS.md       lembar aturan & nilai
  vendor/webbrowser  stub pembuka link
samples/             contoh sample_pit.str / .dtm (dibuat oleh aplikasi)
docs/screenshots/    tangkapan layar
```

## Catatan

Ini proyek pribadi dan independen; tidak berafiliasi dengan, atau didukung oleh, pemilik perangkat lunak
tambang komersial mana pun. Nama produk lain hanya disebut untuk menjelaskan kompatibilitas format file.
Repo ini tidak menyertakan perangkat lunak, file bantuan, maupun data tutorial pihak lain.

## Lisensi

Apache License 2.0, lihat [LICENSE](LICENSE).
