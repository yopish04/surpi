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

# tap the bottom-most element whose text is exactly $1
tap_text() {
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null
  adb pull /sdcard/ui.xml /tmp/ui.xml > /dev/null
  xy=$(python3 - "$1" <<'PY'
import re, sys, xml.etree.ElementTree as ET
want = sys.argv[1]; best = None
for n in ET.parse('/tmp/ui.xml').iter('node'):
    if n.get('text') == want:
        x1, y1, x2, y2 = map(int, re.findall(r'\d+', n.get('bounds')))
        c = ((x1 + x2) // 2, (y1 + y2) // 2)
        if best is None or c[1] > best[1]: best = c
print(f"{best[0]} {best[1]}" if best else "")
PY
)
  if [ -n "$xy" ]; then adb shell input tap $xy; sleep 2; else echo "not found: $1"; fi
}

swipe_up() { adb shell input swipe 540 1500 540 500 400; sleep 1; }

# first start without a token opens Setelan
shot 5a-setelan-akun
swipe_up; swipe_up; shot 5b-setelan-syarat
swipe_up; swipe_up; shot 5c-setelan-tinggi-geoid
swipe_up; swipe_up; shot 5d-setelan-antena

tap_text "Koneksi"; shot 1a-koneksi-receiver
swipe_up; swipe_up; shot 1b-koneksi-ntrip
tap_text "Ukur"; shot 2-ukur
tap_text "Stakeout"; shot 3a-stakeout-titik
tap_text "Mode garis (as jalan / batas)"; shot 3b-stakeout-garis
tap_text "Data"; shot 4-data
ls -la "$OUT"
