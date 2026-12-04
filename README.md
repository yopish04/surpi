# Surpi — Sistem Survei Multi-Rover

Sistem survei RTK untuk tim lapangan: beberapa rover (HP Android + receiver GNSS merek apa pun)
mengirim posisi dan titik ukur ke satu server, dan drafter memantau, mengunduh, serta mengirim desain
stakeout dari aplikasi desktop Windows.

```
Receiver GNSS ──Bluetooth (NMEA ⇄ RTCM)── HP Android ──internet── Server ──internet── Konsol drafter (Windows)
                                              │
                                    CORS / NTRIP caster
```

| Folder | Isi |
|---|---|
| `rover-android/` | Aplikasi rover Android (Java, tanpa pustaka luar): Bluetooth NMEA semua merek, klien NTRIP, rekam titik rata-rata epoch dengan batas kualitas, stakeout titik & garis, geoid (EGM96 bawaan, impor .ggf/.gtx/teks), antrean offline |
| `desktop/` | Konsol drafter Windows (Rust + egui): pantau rover live di peta, titik ukur, desain stakeout, file, akun, geoid & kalibrasi BM per pekerjaan, alat COGO |
| `server/schema.sql` | Database Supabase/PostgreSQL: tabel tertutup + fungsi yang memeriksa token tiap perangkat |
| `docs/PANDUAN.md` | Panduan pemakaian lengkap |

## Unduh aplikasi (dibangun otomatis oleh GitHub)

Setiap kali kode berubah, GitHub Actions membangun dan menguji kedua aplikasi:

1. Buka tab **Actions** di repo ini.
2. Pilih workflow **Rover APK (Android)** atau **Konsol Drafter (Windows)** → klik run teratas yang berstatus ✓.
3. Di bagian **Artifacts**, unduh `SurveyRover-APK` (berisi file .apk) atau `eSurveyDesk-Windows` (berisi .exe).

Untuk rilis resmi: buat tag `v1.0.0` (menu **Releases → Draft a new release**). APK dan .exe otomatis
dilampirkan ke halaman rilis itu.

Tidak perlu Android Studio atau Rust di komputer sendiri.

## Build di komputer sendiri (opsional)

- Desktop: pasang Rust, lalu jalankan `desktop/BUILD-DAN-JALANKAN.bat` (atau `cargo build --release` di folder `desktop`).
- Rover: buka folder `rover-android` di Android Studio → *Build → Build APK(s)*, atau `gradlew assembleDebug`.

## Server

Server memakai Supabase. Untuk membuat server sendiri: buat project Supabase, jalankan `server/schema.sql`
di SQL Editor, buat akun drafter pertama (petunjuk di bagian atas file itu), lalu ganti alamat server dan
kunci publik (anon key) di `rover-android/app/src/main/java/id/survey/rover/Defaults.java` dan
`desktop/src/server.rs`.

**Keamanan:** kunci anon memang publik. Semua data hanya bisa diakses lewat fungsi server yang memeriksa
token rover/drafter. Server menyimpan sidik (hash) token, bukan tokennya. **Token tidak pernah disimpan di repo ini.**

## Ketelitian yang sudah diuji

- Proyeksi TM-3 BPN / UTM: selisih < 0,1 mm terhadap seri Krüger orde-6 di dalam zona.
- Geoid EGM96 (Bi Cubic Spline): sama dengan nilai uji resmi NGA hingga 0,0 cm. Bilinear: 4,2 cm.
- Uji otomatis berjalan di setiap build: NMEA (GGA/GST/GSA/GSV), NTRIP Rev1 & Rev2, rata-rata epoch, stakeout,
  base64, kalibrasi BM.

## Data pihak ketiga

`rover-android/app/src/main/assets/geoid/EGM96_Indonesia.gtx` adalah potongan model geoid EGM96 untuk wilayah
Indonesia (−15..10° LU/LS, 90..145° BT, grid 0,25°). EGM96 adalah data publik dari NGA/NASA.

## Lisensi

Apache License 2.0, lihat [LICENSE](LICENSE).
