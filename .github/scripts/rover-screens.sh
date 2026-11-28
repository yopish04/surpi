#!/usr/bin/env bash
# Runs inside the Android emulator job: installs the rover APK, opens every tab and saves screenshots.
set -u
APK=rover-android/app/build/outputs/apk/debug/app-debug.apk
OUT=docs/screenshots
mkdir -p "$OUT"
adb install -r "$APK"
adb shell am start -n id.survey.rover/.MainActivity
sleep 8

shot() { adb exec-out screencap -p > "$OUT/rover-$1.png"; echo "saved $1"; }

# The app refreshes every 0.5 s, so uiautomator never sees an idle screen: tap the bottom tabs by position.
# (edit: rerun) Pixel 4 profile: 1080 x 2280, tab bar centre at y = 2082.
tab() {
  case "$1" in
    Koneksi) x=108 ;; Ukur) x=324 ;; Stakeout) x=539 ;; Data) x=756 ;; Setelan) x=971 ;;
  esac
  adb shell input tap $x 2082; sleep 2
}

swipe_up() { adb shell input swipe 540 1500 540 500 400; sleep 1; }

# first start without a token opens Setelan
shot 5a-setelan-akun
swipe_up; swipe_up; shot 5b-setelan-syarat
swipe_up; swipe_up; shot 5c-setelan-tinggi-geoid
swipe_up; swipe_up; shot 5d-setelan-antena

tab Koneksi; shot 1a-koneksi-receiver
swipe_up; swipe_up; shot 1b-koneksi-ntrip
tab Ukur; shot 2-ukur
tab Stakeout; shot 3a-stakeout-titik
tab Data; shot 4-data
ls -la "$OUT"
