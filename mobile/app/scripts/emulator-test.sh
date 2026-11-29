#!/usr/bin/env bash
# The emulator test (mobile.yml): installs the APK, checks the sign-in
# screen renders, starts a sign-in against the API (live only), then
# downloads the add-on in the app and checks it passed its size and SHA-256
# check and that the app says Minecraft is missing (the emulator has no
# Minecraft). Screens and the app's own log lines go to $OUT.
#
#   emulator-test.sh <apk> <out dir> <live|standin>
set -uo pipefail
apk=$1; OUT=$2; mode=$3
PKG=net.breezeclient.mobile
mkdir -p "$OUT"
fails=0
step() { echo "::group::$1"; }
endstep() { echo "::endgroup::"; }
check() { if "$@"; then echo "PASS: $DESC"; echo "PASS: $DESC" >> "$OUT/results.txt"; else echo "FAIL: $DESC"; echo "FAIL: $DESC" >> "$OUT/results.txt"; fails=$((fails+1)); fi; }
shot() { adb exec-out screencap -p > "$OUT/$1.png" 2>/dev/null || true; }
applog() { adb logcat -d -s Breeze:I 2>/dev/null; }
wait_log() { # pattern, seconds
  local n=$(( ${2:-60} / 2 )); for _ in $(seq 1 "$n"); do applog | grep -q -- "$1" && return 0; sleep 2; done; return 1; }
dump() { adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb shell cat /sdcard/ui.xml 2>/dev/null; }
wait_text() { # text, seconds
  local n=$(( ${2:-40} / 2 )); for _ in $(seq 1 "$n"); do dump | grep -qF -- "$1" && return 0; sleep 2; done; return 1; }
tap_text() { # text: taps the centre of the first node whose text or description is exactly it
  local xml; xml=$(dump)
  local xy; xy=$(printf '%s' "$xml" | python3 -c '
import re, sys, xml.etree.ElementTree as ET
want = sys.argv[1]
try:
    root = ET.fromstring(sys.stdin.read())
except Exception:
    sys.exit(1)
for n in root.iter("node"):
    if n.get("text", "").strip() == want or n.get("content-desc", "").strip() == want:
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", n.get("bounds", "")))
        print((x1 + x2) // 2, (y1 + y2) // 2)
        break
' "$1")
  [ -n "$xy" ] || return 1
  adb shell input tap $xy
}

step "Install and start"
adb logcat -c
DESC="APK installs"; check adb install -r "$apk"
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
DESC="the app starts (its first log line)"; check wait_log "BREEZE start" 60
endstep

step "Sign-in screen"
DESC="the sign-in screen is shown (the page says so)"; check wait_log "BREEZE_UI screen=sign-in" 90
DESC="the sign-in screen renders its button"; check wait_text "Sign in with Microsoft" 40
shot 1-sign-in
dump > "$OUT/1-sign-in.xml"
endstep

if [ "$mode" = live ]; then
  step "Start a sign-in against the live API"
  if tap_text "Sign in with Microsoft"; then
    sleep 8
    # The app opens Microsoft's page in the browser; come back to the app.
    shot 2-browser
    adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
    sleep 3
    DESC="the API gave a sign-in code and the app shows it"; check wait_text "enter this code" 30
    shot 3-sign-in-code
    tap_text "Cancel" || true
  else
    DESC="the sign-in button can be pressed"; check false
  fi
  endstep
fi

step "Home"
tap_text "Not now"
DESC="Not now opens Home"; check wait_log "BREEZE_UI screen=home" 30
sleep 4
shot 4-home
dump > "$OUT/4-home.xml"
DESC="Home says Minecraft is not installed (the emulator has none)"; check wait_text "Minecraft is not installed on this phone" 20
endstep

step "The add-on: download, size and SHA-256 check, hand-off"
tap_text "Add-on"
DESC="the Add-on tab opens"; check wait_log "BREEZE_UI screen=addon" 30
DESC="the API announced the add-on"; check wait_text "Install the add-on" 40
shot 5-addon
tap_text "Install the add-on"
DESC="the add-on downloaded and passed its size and SHA-256 check"; check wait_log "BREEZE addon verified" 90
DESC="the hand-off says Minecraft is missing, as it should here"; check wait_log "BREEZE addon handoff ok=false reason=not_installed" 30
sleep 2
DESC="the app tells the player Minecraft is missing"; check wait_text "Minecraft is not installed on this phone" 20
shot 6-addon-result
dump > "$OUT/6-addon-result.xml"
endstep

step "Play"
DESC="the Play card says Minecraft is not installed"; check wait_text "Get it from Google Play" 10
endstep

applog > "$OUT/app-log.txt"
cat "$OUT/app-log.txt"
echo "failures: $fails" | tee -a "$OUT/results.txt"
[ "$fails" -eq 0 ]
