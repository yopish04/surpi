#!/usr/bin/env bash
# Runs inside the Android emulator job: installs the rover APK and saves a screenshot of each page.
# The debug build accepts extras that open a page directly and start the receiver simulator
# (there is no Bluetooth receiver in the emulator), so no screen coordinates are needed.
set -u
APK=rover-android/app/build/outputs/apk/debug/app-debug.apk
OUT=docs/screenshots
mkdir -p "$OUT"
rm -f "$OUT"/rover-*.png
adb install -r "$APK"

# shot <file> <wait s> [am start extras...]
shot() {
  name=$1; wait=$2; shift 2
  adb shell am force-stop id.survey.rover
  adb shell am start -n id.survey.rover/.MainActivity --ez demo true "$@" >/dev/null
  sleep "$wait"
  adb exec-out screencap -p > "$OUT/rover-$name.png"
  echo "saved $name"
}

shot 01-menu-proyek     8 --ei tab 0 --es screen MAIN
shot 02-menu-perangkat  4 --ei tab 1 --es screen MAIN
shot 03-menu-survei     4 --ei tab 2 --es screen MAIN
shot 04-menu-alat       4 --ei tab 3 --es screen MAIN
shot 05-ukur-garis-otomatis 16 --es screen SURVEY --ez autodemo true
shot 06-stakeout-titik 12 --es screen STAKE --es target PT-05
shot 07-stakeout-garis 10 --es screen STAKE_LINE --es line AS-JALAN
shot 08-status-gps      5 --es screen GPS
shot 09-koneksi         4 --es screen CONNECT
shot 10-ntrip           4 --es screen NTRIP
shot 11-tinggi-geoid    4 --es screen HEIGHT
shot 12-syarat-rekam    4 --es screen LIMITS
shot 13-pekerjaan       4 --es screen JOB
shot 14-cek-geoid       4 --es screen COGO --ei tool 19
shot 15-akun            4 --es screen ACCOUNT
shot 16-kalibrasi-lokal 5 --es screen CALIB
shot 17-titik-ukur      4 --es screen POINTS
shot 18-peta-latar      6 --es screen BASEMAP
shot 19-stakeout-jalan 12 --es screen STAKE_ROAD --es line AS-JALAN
shot 20-cogo-azimut     6 --es screen COGO --ei tool 1 --ez cogodemo true
shot 21-cogo-luas       6 --es screen COGO --ei tool 12 --ez cogodemo true
shot 22-cogo-bagi-luas  6 --es screen COGO --ei tool 13 --ez cogodemo true
shot 23-cogo-volume     6 --es screen COGO --ei tool 14 --ez cogodemo true
shot 24-cogo-tikungan   6 --es screen COGO --ei tool 18 --ez cogodemo true
shot 25-pustaka-kode    4 --es screen CODES
shot 27-cek-data-receiver 10 --es screen RXCHECK
shot 28-panduan-merek   4 --es screen BRANDS
shot 29-antena          5 --es screen ANTENNA
shot 30-rekam-statik    5 --es screen RAWLOG

# --- receiver test: virtual u-blox F9P + NTRIP caster on the build machine (pyubx2 / pyrtcm) ---
: > /tmp/vr_log.txt; : > /tmp/caster_log.txt
python3 .github/scripts/virtual_receiver.py > /tmp/vr_out.txt 2>&1 &
VR=$!
sleep 3
shot 26-receiver-base 40 --es screen RXMODE --es tcp 10.0.2.2:5018 --ez rxdemo true --ei scrollms 36000
kill $VR 2>/dev/null
echo "=== receiver tiruan menerima:"; sort /tmp/vr_log.txt | uniq -c
echo "=== caster menerima:"; sort /tmp/caster_log.txt | uniq -c
cat /tmp/vr_out.txt | tail -5
RX_OK=1
grep -q "CFG CFG_TMODE_MODE=1" /tmp/vr_log.txt || { echo "GAGAL: receiver tidak menerima perintah survey-in"; RX_OK=0; }
grep -q "REQUEST SOURCE rahasia /UJI" /tmp/caster_log.txt || { echo "GAGAL: caster tidak menerima SOURCE"; RX_OK=0; }
grep -q "RTCM 1005 .*crc=OK" /tmp/caster_log.txt || { echo "GAGAL: RTCM 1005 tidak sampai ke caster"; RX_OK=0; }
grep -q "crc=SALAH" /tmp/caster_log.txt && { echo "GAGAL: ada RTCM rusak"; RX_OK=0; }
cp /tmp/vr_log.txt "$OUT/rover-26-receiver-log.txt"; cat /tmp/caster_log.txt >> "$OUT/rover-26-receiver-log.txt"
[ "$RX_OK" = 1 ] && echo "UJI RECEIVER LULUS"
ls -la "$OUT"
