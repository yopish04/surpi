# Sistem Survei Multi-Rover — Panduan

Tiga bagian yang saling terhubung:

| Bagian | Dipakai oleh | Isi |
|---|---|---|
| **Server** (Supabase, sudah aktif) | — | Pekerjaan, posisi live rover, titik ukur, desain stakeout, file, akun |
| **Survey Rover** (APK Android, folder `rover-android`) | 6 surveyor di lapangan | Receiver Bluetooth semua merek + NTRIP, rekam titik, stakeout dari desain server |
| **eSurvey Desk** (Windows, folder `app`) | Drafter / pemilik pekerjaan | Pantau rover live di peta, unduh titik, kirim desain & file, kelola akun |

Tidak ada lagi receiver "Demo". Posisi hanya berasal dari receiver sungguhan di rover.

```
Receiver GNSS ──Bluetooth (NMEA ⇄ RTCM)── HP Android ──internet── Server ──internet── Desktop drafter
                                              │
                                    CORS / NTRIP caster
```

---

## 1–2. Mendapatkan aplikasinya

Cara termudah: unduh hasil build otomatis dari tab **Actions** (atau **Releases**) di GitHub, lihat README.

- **Desktop:** jalankan `eSurveyDesk-….exe`. Buka tab **Server** → **Akun & Koneksi** → tempel token drafter →
  **Hubungkan**.
- **Rover:** salin `SurveyRover-….apk` ke 6 HP, pasang (izinkan "sumber tidak dikenal"). Android minimal 8.0.

Token drafter dan rover diberikan terpisah (tidak ada di repo). Rover baru dibuat dari desktop:
**Server → Akun & Koneksi → Tambah akun**.

## 3. Alur kerja

**Drafter (desktop)**
1. *Pekerjaan* → isi nama, pilih sistem koordinat (TM-3 BPN zona mis. 48.2, UTM, atau TM lain) → **Simpan**.
2. *Desain Stakeout* → kirim titik desain dari file `Nama,N,E,Z,Kode` (CSV/TXT) atau dari titik
   proyek lokal. Garis desain (as jalan, batas) dibuat dari urutan nama titik desain.
3. *File* → unggah gambar desain (PDF/DXF/foto, maks 8 MB) untuk dibuka surveyor.
4. *Pantau Live* → tabel dan peta semua rover (hijau = Fixed, oranye = Float, merah = lainnya,
   abu-abu = offline > 15 detik), titik ukur, dan titik desain.
5. *Titik Ukur* → semua titik dari semua rover, termasuk selisih stakeout dN/dE/dZ.
   **Simpan CSV**, atau **Masukkan ke proyek lokal** untuk diolah dengan menu Tools.

**Surveyor (HP)**
1. *Setelan* → tempel token rover → **Cek token** → **Pilih pekerjaan dari server**.
2. Pasangkan receiver di pengaturan Bluetooth HP. Lalu *Koneksi* → pilih receiver → **Hubungkan receiver**.
3. *Koneksi* → isi caster NTRIP (alamat, port, mountpoint, user, password) → **Mulai NTRIP**.
   Tombol **Ambil daftar mountpoint** membaca sourcetable caster.
   Lewati langkah ini bila receiver sudah dapat koreksi sendiri (radio base / modem internal).
4. *Ukur* → **REKAM TITIK**. Titik hanya tersimpan bila semua epoch memenuhi syarat
   (default: Fixed, 5 epoch, HRMS ≤ 3 cm, VRMS ≤ 5 cm, PDOP ≤ 4, ≥ 7 satelit, umur koreksi ≤ 10 s).
   Satu epoch gagal → hitungan mulai lagi.
5. *Stakeout* → pilih titik desain (atau **terdekat**) → ikuti Utara/Selatan, Timur/Barat, Gali/Timbun
   → **Rekam hasil stakeout**. Mode garis menampilkan STA dan offset Kanan/Kiri.
6. Tanpa sinyal pun titik aman: disimpan di HP dan diunggah otomatis saat internet kembali
   (status "n titik menunggu upload"). Titik yang sama tidak akan masuk dua kali.
7. **Ukur garis / poligon**: di *Ukur Titik* pilih **Garis** atau **Poligon**, beri nama (mis. G1, PL1),
   lalu rekam titik-titiknya berurutan. Peta menyambung titik-titiknya dan menampilkan panjang / keliling
   dan luas. Tombol **Baru** memulai garis berikutnya.
8. **Rekam otomatis**: centang **Otomatis tiap** → isi angka → pilih *meter* atau *detik* → **MULAI OTOMATIS**.
   Tiap titik memakai 1 epoch, dan syarat rekam (Fixed, HRMS, dll.) tetap berlaku. **BERHENTI** untuk selesai.
9. **Kalibrasi lokal** (proyek dengan koordinat lokal): ukur titik ikat dulu, lalu buka *Proyek → Kalibrasi Lokal*
   → pilih titik ikat (dari titik desain atau ketik N/E/Z) dan titik ukurnya → **Tambah pasangan** → **Pakai kalibrasi**.
   1 titik = geser saja; 2 titik atau lebih = geser + rotasi + skala (4 parameter). Bila Z diisi, tinggi ikut
   dikalibrasi. Residu tiap titik ditampilkan (hitam ≤ 3 cm, oranye ≤ 6 cm, merah lebih).

10. **Peta latar DXF**: *Proyek → Peta Latar (DXF)* → impor DXF dari HP atau ambil dari file pekerjaan (drafter
    mengunggahnya di tab *File*). Gambar tampil abu-abu di peta Ukur/Stakeout; layer bisa disembunyikan.
    Didukung: LINE, LWPOLYLINE (termasuk busur), POLYLINE, POINT, TEXT/MTEXT, CIRCLE, ARC, dan blok (INSERT).
    Koordinat DXF harus sudah dalam sistem koordinat pekerjaan (X = Timur, Y = Utara). DXF biner belum didukung.
11. **Ekspor**: *Proyek → Ekspor Data* → CSV, DXF (R12, layer = kode, garis/poligon sebagai polyline 3D), atau KML
    (Google Earth). Konsol drafter punya tombol **Simpan DXF** dan **Simpan KML** di *Titik Ukur*.
12. **Stakeout jalan**: *Survei → Stakeout Jalan* → pilih as jalan (garis desain), isi STA awal, interval, offset
    (kanan +, kiri −) dan kemiringan melintang (%) → tombol **◀ STA / Terdekat / STA ▶** memilih titik target.
    Layar menunjukkan Maju/Mundur, Ke kanan/Ke kiri, Gali/Timbun, dan jarak; hasil direkam dengan nama STA.

13. **Alat hitung (tab Alat)**: kalkulator, azimut & jarak, sudut dua garis, garis bagi sudut, titik ke garis,
    titik offset, perpanjangan garis, bagi sama, perpotongan garis, sudut & jarak, perpotongan ke muka (α, β),
    perpotongan jarak (L1, L2), luas & keliling, bagi luas (sejajar sisi / berputar di titik), volume galian/timbunan
    (TIN terhadap tinggi acuan), konversi BLH/XYZ/NEZ, jarak geodesi (Vincenty), faktor skala grid → ground,
    tikungan jalan (Full Circle / Spiral–Circle–Spiral, Bina Marga), dan cek geoid. Titik bisa diketik, dipilih dari
    titik HP/desain (**Pilih**), atau posisi sekarang (**GPS**). Sudut boleh desimal atau "45 30 15".
    Titik hasil bisa **Simpan** (jenis *hitung*) dan ikut terkirim ke server.
14. **Pustaka kode**: *Proyek → Pustaka Kode*. Di Ukur Titik, tombol **▾** di samping Kode memilih kode; kode jenis
    Garis/Poligon langsung mengubah mode ukur. Drafter bisa membuat pustaka kode per pekerjaan (*Pekerjaan → Pustaka kode*).
15. **Foto titik**: tombol **Foto** di Ukur Titik (untuk titik terakhir) atau ketuk titik di *Titik Ukur* → kamera / galeri.
    Foto diperkecil (maks 1600 px) dan dikirim ke server saat sinkron; drafter membukanya dengan tombol **Foto n** di *Titik Ukur*.

16. **Mode Receiver & Base** (*Perangkat*): untuk chip berprotokol terbuka — **u-blox ZED-F9P/F9R** (ArduSimple,
    SparkFun, dan banyak receiver murah) dan **Unicore UM980/UM982/UM960** (dipakai banyak receiver merek lokal).
    Tombol **Jadikan Rover**, **Base: survey-in** (receiver merata-ratakan posisinya), atau **Base: koordinat tetap**
    (titik diketahui + tinggi antena). Status menampilkan ACK/NAK dari receiver, kemajuan survey-in (u-blox), dan
    jenis RTCM yang keluar. **Kirim koreksi ke caster (NTRIP Server)** meneruskan RTCM base ke caster
    (milik sendiri atau publik seperti rtk2go.com) sehingga rover merek apa pun bisa memakainya.
    Merek tertutup (CHC, South, Hi-Target, dll.) tetap diatur lewat aplikasi bawaannya.
17. **Rekam Statik** (*Perangkat*): merekam data mentah (u-blox RAWX/SFRBX `.ubx`, Unicore RTCM MSM7 `.rtcm3`)
    ke HP; ubah ke RINEX dengan RTKLIB `convbin` dan olah di RTKPOST (gratis, open source).
18. **Receiver WiFi/TCP**: *Koneksi Receiver → Receiver lewat WiFi / TCP* (alamat:port), juga untuk server RTKLIB `str2str`.

19. **Cek Data Receiver** (*Perangkat*): untuk merek apa pun (CHC, Hi-Target, eSurvey, FOIF, Toknav…) — menampilkan
    kalimat NMEA yang benar-benar masuk dan lajunya, apakah GST/GSA ada, apakah koreksi NTRIP dari HP dipakai receiver
    (umur koreksi), dan apakah receiver malah mengirim data biner format pabrik. **Panduan Merek** berisi langkah
    mengatur tiap merek lewat Web UI / aplikasi bawaannya dan tombol membuka Web UI receiver.

20. **Tinggi antena** (*Perangkat → Antena*): pilih cara ukur — tegak ke dasar receiver (ARP, tongkat), miring ke garis
    ukur (tripod), atau tegak ke garis ukur — dan model antena (R, H, L1, L2 dari manual; internal atau eksternal,
    bisa ditambah sendiri). Aplikasi menghitung tinggi ARP = √(miring² − R²) − H dan pusat fase = ARP + L1.
    Base (koordinat tetap) dan Rekam Statik punya pengaturan antena tripod sendiri; posisi yang dikirim ke receiver
    base adalah ARP (standar RTCM 1005).

Pengujian receiver: semua 77 kunci konfigurasi u-blox dicocokkan otomatis dengan pustaka open-source **pyubx2**
di setiap build (pengujian ini menemukan dan memperbaiki 4 nomor kunci posisi base yang salah). Di emulator,
aplikasi disambungkan ke receiver u-blox tiruan (pyubx2/pyrtcm) dan caster tiruan: perintah survey-in diterima,
ACK kembali, RTCM sampai ke caster dengan CRC benar. Belum diuji dengan receiver fisik.

**Kalibrasi lokal untuk semua rover**: drafter mengisinya di *Pekerjaan → Kalibrasi lokal horizontal*
(nama titik ikat yang diukur rover + N/E lokal, atau kosongkan bila titik ikat sudah jadi titik desain)
→ **Hitung kalibrasi** → **Simpan pekerjaan**. Kalibrasi dari drafter selalu didahulukan daripada kalibrasi di HP.
Setiap titik menyimpan juga koordinat GNSS mentahnya (sebelum kalibrasi), jadi kalibrasi bisa dihitung ulang kapan saja.

## 4. Pengaturan receiver (semua merek)

Aplikasi membaca NMEA 0183 standar dari port Bluetooth receiver:

| Kalimat | Wajib | Dipakai untuk |
|---|---|---|
| GGA | **ya** | posisi, solusi Fixed/Float, jumlah satelit, umur koreksi, tinggi |
| GST | disarankan | HRMS / VRMS (tanpa GST, syarat HRMS/VRMS tidak bisa dicek) |
| GSA | disarankan | PDOP |
| GSV | opsional | jumlah satelit terlihat |

Atur output 1 Hz di port Bluetooth lewat web UI atau aplikasi bawaan receiver. Untuk receiver yang
bisa diatur dengan perintah teks, isi perintahnya di *Koneksi > Perintah awal*; perintah dikirim
setiap kali tersambung. Koreksi RTCM dari NTRIP dikirim ke port yang sama.
**Isi tinggi antena 0 di receiver**, karena tinggi antena dikurangi oleh aplikasi.

Tinggi (Z) bisa diambil dari tiga sumber, mengikuti pola menu *Geoid File* di SurPad:

| Sumber | Keterangan |
|---|---|
| **File geoid di aplikasi** | EGM96 wilayah Indonesia sudah tertanam (diambil dari EGM96.ggf di APK SurPad). File lain bisa dipasang manual: **.ggf** (format SurPad/Trimble), **.gtx** (mis. INAGeoid2020), atau teks **bujur lintang N** |
| MSL dari receiver | Memakai geoid di dalam receiver (umumnya EGM96/EGM2008) |
| Tinggi elipsoid | Tanpa geoid |

Interpolasi: Bilinear, Quadratic, Bi Cubic Spline. Diuji pada EGM96: selisih terhadap nilai uji resmi NGA
adalah 4,2 cm (bilinear), 0,7 cm (quadratic), dan 0,0 cm (bicubic spline).

**Cara memasang file geoid:**
- *Drafter (disarankan):* tab **File**, unggah file geoid → tab **Pekerjaan**, buka *Ubah* → *Tinggi & geoid* → pilih
  "File geoid pekerjaan" → **Simpan**. Ke-6 rover mengunduh dan memakai file itu sendiri.
- *Di HP saja:* **Setelan → Tinggi & geoid → Impor file geoid dari HP** atau **Ambil file geoid dari server**.
  Setelan HP hanya dipakai bila pekerjaan tidak mengatur tinggi.

**Kalibrasi tinggi ke BM:** rover mengukur BM dengan nama yang sama (mis. BM01). Drafter mengisi tinggi resmi BM di
*Pekerjaan → Ubah → Kalibrasi tinggi ke BM lokal* → **Hitung kalibrasi** → periksa residu → **Simpan pekerjaan**.
Satu atau dua BM memberi geser tetap; tiga BM atau lebih juga kemiringan Utara/Timur. Sebaiknya 4 BM atau lebih,
karena dengan tepat 3 BM residunya selalu nol dan tidak bisa menunjukkan BM yang salah.

## 5. Keamanan data

- Tabel database tertutup. Aplikasi hanya bisa memanggil fungsi server, dan setiap fungsi memeriksa
  token. Rover tidak bisa menghapus apa pun atau membuat akun. Token salah atau dinonaktifkan langsung ditolak
  (sudah diuji).
- Tombol hapus di desktop baru muncul setelah kotak "Izinkan tombol hapus" dicentang.
- Project Supabase gratis bisa dijeda bila lama tidak dipakai. Aktifkan lagi dari dashboard Supabase
  bila aplikasi tiba-tiba tidak bisa terhubung.

## 6. Status dan yang belum

Sudah diuji di sini:
- fungsi server: alur penuh rover → server → drafter, penolakan token, titik ganda;
- inti rover (NMEA, NTRIP Rev1 & Rev2 terhadap caster tiruan, rata-rata epoch, proyeksi TM-3/UTM
  yang hasilnya sama persis dengan kode desktop, stakeout titik dan garis): 25 uji lulus;
- modul geoid (baca .ggf/.gtx/teks, 3 mode interpolasi) dan kalibrasi BM: 17 uji lulus, termasuk membaca
  semua file .ggf dari APK SurPad;
- seluruh kode Android lolos pemeriksaan tipe;
- kode desktop lolos pemeriksaan sintaks, dan fungsi base64 untuk file teruji.

Sudah diuji di komputer Windows sungguhan: build konsol drafter, masuk sebagai drafter, membuat
pekerjaan, mengirim desain, dan memantau rover live dari server.

**Belum diuji:** APK di HP dan koneksi Bluetooth ke receiver sungguhan serta ke caster CORS sungguhan.

Belum dibuat (tahap berikutnya):
- file INAGeoid2020 / EGM2008 sendiri (fiturnya sudah ada; filenya perlu Anda unduh dari BIG / NGA lalu diunggah);
- koneksi USB/serial;
- peta latar (citra satelit) di desktop.
