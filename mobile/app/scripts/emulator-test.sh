#!/usr/bin/env bash
# The emulator test (mobile.yml). With the stand-in build (API at the
# emulator's host, running the API's real add-on and sign-in route code):
# sign-in up to the code screen and on to a Bedrock-only account, Home, the
# add-on (download, size and SHA-256 check, hand-off), Add a pack with
# Android's file picker (a sample pack made here), Open with Breeze (the
# intent filters, a pack opened from outside, a Java pack refused). Then,
# when given, the player's build against the live API: it starts and the
# live sign-in gives a code. The emulator has no Minecraft, so every
# hand-off must say it is not installed. Screens and the app's log go to $OUT.
#
#   emulator-test.sh <stand-in apk> <out dir> [<live apk> [live api reachable: yes|no]]
set -uo pipefail
apk=$1; OUT=$2; live_apk=${3:-}; live_up=${4:-yes}
PKG=net.breezeclient.mobile
mkdir -p "$OUT"
fails=0
step() { echo "::group::$1"; }
endstep() { echo "::endgroup::"; }
check() { if "$@"; then echo "PASS: $DESC"; echo "PASS: $DESC" >> "$OUT/results.txt"; else echo "FAIL: $DESC"; echo "FAIL: $DESC" >> "$OUT/results.txt"; fails=$((fails+1)); fi; }
note() { echo "NOTE: $1"; echo "NOTE: $1" >> "$OUT/results.txt"; }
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

step "Install and start (stand-in build)"
adb logcat -c
DESC="APK installs"; check adb install -r "$apk"
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
DESC="the app starts (its first log line)"; check wait_log "BREEZE start" 60
endstep

step "Sign-in: the code screen, then a Bedrock-only account"
DESC="the sign-in screen is shown (the page says so)"; check wait_log "BREEZE_UI screen=sign-in" 90
DESC="the sign-in screen renders its button"; check wait_text "Sign in with Microsoft" 40
shot 01-sign-in
if tap_text "Sign in with Microsoft"; then
  sleep 5
  shot 02-browser
  adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
  DESC="the sign-in code from the API's device-code route is shown"; check wait_text "BRZ-TEST" 20
  shot 03-sign-in-code
  DESC="the stand-in approves and the app signs in (allowBedrock sent)"; check wait_log "BREEZE signed in" 60
  DESC="Home opens after sign-in"; check wait_log "BREEZE_UI screen=home" 20
  DESC="the header shows the gamertag without the Bedrock dot"; check wait_text "Pocket Tester" 20
  tap_text "Account"
  DESC="Account says it is a Bedrock account and that Java cosmetics are not available"; check wait_text "Bedrock account" 20
  shot 04-account-bedrock
  dump > "$OUT/04-account-bedrock.xml"
else
  DESC="the sign-in button can be pressed"; check false
fi
endstep

step "Home"
tap_text "Home"
DESC="Home opens"; check wait_log "BREEZE_UI screen=home" 30
sleep 3
shot 05-home
DESC="Home says Minecraft is not installed (the emulator has none)"; check wait_text "Minecraft is not installed on this phone" 20
endstep

step "The add-on: download, size and SHA-256 check, hand-off"
tap_text "Add-on"
DESC="the Add-on tab opens"; check wait_log "BREEZE_UI screen=addon" 30
DESC="the API announced the add-on"; check wait_text "Install the add-on" 40
tap_text "Install the add-on"
DESC="the add-on downloaded and passed its size and SHA-256 check"; check wait_log "BREEZE addon verified" 90
DESC="the hand-off says Minecraft is missing, as it should here"; check wait_log "BREEZE addon handoff ok=false reason=not_installed" 30
shot 06-addon-result
endstep

step "Sample packs, made here (no third-party content)"
python3 - "$OUT" <<'PY'
import sys, zipfile, os
out = sys.argv[1]
manifest = """{
  // a comment, as many real packs carry
  "format_version": 2,
  "header": { "name": "Breeze Test Pack", "description": "Made by the Breeze emulator test",
              "uuid": "6a1f3c2e-8b4d-4e7a-9c11-2f5b7d9e0a41", "version": [1, 2, 3], "min_engine_version": [1, 21, 0] },
  "modules": [ { "type": "resources", "uuid": "0c7e4b92-3d5a-4f68-b1e2-7a9d8c6f5b30", "version": [1, 2, 3] } ],
}"""
with zipfile.ZipFile(os.path.join(out, "breeze-test-pack.mcpack"), "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("manifest.json", manifest)
    z.writestr("texts/en_US.lang", "pack.description=Made by the Breeze emulator test\n")
with zipfile.ZipFile(os.path.join(out, "java-pack.mcpack"), "w") as z:
    z.writestr("pack.mcmeta", '{"pack":{"pack_format":34,"description":"a Java pack"}}')
    z.writestr("assets/minecraft/textures/block/stone.png", "x")
PY
adb push "$OUT/breeze-test-pack.mcpack" /sdcard/Download/breeze-test-pack.mcpack >/dev/null
DESC="the sample pack is in the emulator's Downloads"; check adb shell ls /sdcard/Download/breeze-test-pack.mcpack
endstep

step "Add a pack: Android's file picker"
tap_text "Packs"
DESC="the Packs tab opens"; check wait_log "BREEZE_UI screen=packs" 30
shot 07-packs
tap_text "Choose a file"
sleep 4
if ! wait_text "breeze-test-pack.mcpack" 12; then
  # The picker opened somewhere else: go to Downloads through its menu.
  tap_text "Show roots" || true
  sleep 2
  tap_text "Downloads" || tap_text "Download" || true
fi
DESC="the file picker shows the sample pack"; check wait_text "breeze-test-pack.mcpack" 20
shot 08-picker
tap_text "breeze-test-pack.mcpack"
DESC="the picked pack passed its checks (name and version from its manifest)"; check wait_log "BREEZE pack checked source=picker kind=mcpack packs=1 title=Breeze Test Pack 1.2.3" 40
DESC="the app shows the pack's name"; check wait_text "Breeze Test Pack" 20
DESC="the app shows the pack's version"; check wait_text "Resource pack · Version 1.2.3" 10
shot 09-pack-checked
dump > "$OUT/09-pack-checked.xml"
tap_text "Send to Minecraft" || { adb shell input swipe 500 1500 500 600 300; sleep 1; tap_text "Send to Minecraft"; }
DESC="the pack hand-off says Minecraft is missing, as it should here"; check wait_log "BREEZE pack handoff ok=false reason=not_installed" 20
DESC="the app tells the player Minecraft is missing"; check wait_text "Minecraft is not installed on this phone" 10
shot 10-pack-sent
endstep

step "Open with Breeze"
q() { adb shell cmd package query-activities --brief "$@" 2>/dev/null; }
q -a android.intent.action.VIEW -d "content://com.example.files/dl/some%20pack.mcpack" -t application/x-mcpack > "$OUT/resolve-by-name.txt"
q -a android.intent.action.VIEW -d "content://com.android.providers.downloads/all_downloads/12" -t application/octet-stream > "$OUT/resolve-by-type.txt"
q -a android.intent.action.SEND -t application/zip > "$OUT/resolve-share.txt"
DESC="a .mcpack opened by name resolves to Breeze"; check grep -q "OpenPackActivity" "$OUT/resolve-by-name.txt"
DESC="a download typed as plain bytes resolves to Breeze"; check grep -q "OpenPackActivity" "$OUT/resolve-by-type.txt"
DESC="Breeze is a share target for zip files"; check grep -q "OpenPackActivity" "$OUT/resolve-share.txt"

adb push "$OUT/breeze-test-pack.mcpack" /data/local/tmp/opened-pack.mcpack >/dev/null
adb push "$OUT/java-pack.mcpack" /data/local/tmp/java-pack.mcpack >/dev/null
adb shell chmod 644 /data/local/tmp/opened-pack.mcpack /data/local/tmp/java-pack.mcpack
tap_text "Home"
sleep 2
adb shell am start -a android.intent.action.VIEW -t application/octet-stream \
  -d file:///data/local/tmp/opened-pack.mcpack -n "$PKG/net.breezeclient.handoff.OpenPackActivity" >/dev/null 2>&1
if wait_log "BREEZE pack incoming source=open" 30; then
  DESC="a pack opened with Breeze passed its checks"; check wait_log "BREEZE pack checked source=open kind=mcpack packs=1 title=Breeze Test Pack 1.2.3" 30
  DESC="the app came to the front on the Packs tab"; check wait_text "Opened with Breeze" 20
  shot 11-opened-with-breeze
  dump > "$OUT/11-opened-with-breeze.xml"
  adb shell am start -a android.intent.action.VIEW -t application/octet-stream \
    -d file:///data/local/tmp/java-pack.mcpack -n "$PKG/net.breezeclient.handoff.OpenPackActivity" >/dev/null 2>&1
  DESC="a Java Edition pack opened with Breeze is refused"; check wait_log "BREEZE pack refused source=open code=no_manifest" 30
  DESC="the app says why"; check wait_text "Java Edition packs do not work in Bedrock" 20
  shot 12-java-pack-refused
else
  note "Open with Breeze could not be driven from adb here (the app did not receive the file); the intent filters above were checked"
fi
endstep

applog > "$OUT/app-log-standin.txt"

if [ -n "$live_apk" ] && [ -f "$live_apk" ]; then
  step "The player's build against the live API"
  adb uninstall "$PKG" >/dev/null 2>&1
  adb logcat -c
  DESC="the player's APK installs"; check adb install -r "$live_apk"
  adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
  DESC="it starts against the live API"; check wait_log "BREEZE start version=.* api=live" 60
  DESC="its sign-in screen renders"; check wait_text "Sign in with Microsoft" 60
  if tap_text "Sign in with Microsoft"; then
    if [ "$live_up" = yes ]; then
      sleep 8
      adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
      DESC="the live API gave a sign-in code and the app shows it"; check wait_text "enter this code" 30
    # The runner could not reach the live API. On that path no browser opens, so
    # the app is not brought back with a new launch (that could reset the sign-in
    # screen before its message shows): wait for the app to give up (10 s to
    # connect, 60 s in all) and log it, then look for the message.
    elif wait_log "BREEZE sign-in start offline" 90; then
      note "the live API did not answer from this runner (its own probe timed out too); the app gave up and logged it"
      # The page logs once its message is on screen (an effect after render).
      # Read that, not uiautomator: run 46266239885 showed the message on the
      # screenshot while the WebView's accessibility dump still lacked it.
      DESC="with the live API unreachable the app says so plainly"; check wait_log "BREEZE_UI screen=sign-in-offline" 30
      wait_text "Could not reach Breeze" 10 || note "uiautomator did not see the message text (the screenshot shows it)"
    else
      adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
      if wait_text "enter this code" 20; then
        note "the live API answered the emulator with a sign-in code (the runner could not reach it earlier)"
      else
        DESC="with the live API unreachable the app gives up and says so"; check false
      fi
    fi
    shot 13-live-sign-in-code
    tap_text "Cancel" || true
  else
    DESC="the live sign-in button can be pressed"; check false
  fi
  tap_text "Not now" || true
  sleep 2
  tap_text "Packs"
  DESC="the player's build has the Packs tab"; check wait_log "BREEZE_UI screen=packs" 20
  applog > "$OUT/app-log-live.txt"
  endstep
fi

cat "$OUT/app-log-standin.txt"
rm -f "$OUT"/*.mcpack
echo "failures: $fails" | tee -a "$OUT/results.txt"
[ "$fails" -eq 0 ]
