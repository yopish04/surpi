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
ls -la "$OUT"
