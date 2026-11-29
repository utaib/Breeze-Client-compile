#!/usr/bin/env bash
# Loads the Breeze add-on in Mojang's Bedrock Dedicated Server (BDS) on Linux
# and fails on any pack or script error. The owner allowed accepting the BDS
# licence for this test (2026-11-28). Runs on the public build repository
# only (Breeze-Bedrock/ci/push.sh --bds); never ship anything it changes.
#
#   bds_test.sh <label> <server zip url> <dist folder> <output folder>
#
# What it proves: the server accepts both packs (manifests, dependencies,
# @minecraft/server and @minecraft/server-ui versions) and runs the Breeze HUD
# script through to its last line without an error. For that, the copy of
# main.js in the test server (never the shipped one) gets one extra line at
# the end that logs "[BreezeProbe]"; if any API call above it threw at load,
# the line never prints. What it cannot prove: anything a player sees (the
# action bar, the menu, the crosshair and fire textures), because a server
# has no screen and no player joins.
set -euo pipefail
label=$1 url=$2 dist=$(cd "$3" && pwd) out=$4
mkdir -p "$out"; out=$(cd "$out" && pwd)
work=$(mktemp -d)
UA="Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36"

echo "== $label: downloading $url"
curl -fsSL --retry 3 --connect-timeout 30 --max-time 600 -A "$UA" -o "$work/bds.zip" "$url"
srv=$work/srv
unzip -q "$work/bds.zip" -d "$srv"
basename "$url" > "$out/version.txt"

echo "== installing the packs"
mkdir -p "$srv/behavior_packs/breeze_hud" "$srv/resource_packs/breeze_ui"
unzip -q "$dist"/Breeze-HUD-*.mcpack -d "$srv/behavior_packs/breeze_hud"
unzip -q "$dist"/Breeze-UI-*.mcpack -d "$srv/resource_packs/breeze_ui"
printf '\nconsole.warn("[BreezeProbe] main.js ran to the end");\n' >> "$srv/behavior_packs/breeze_hud/scripts/main.js"
level=breeze_test
mkdir -p "$srv/worlds/$level"
python3 - "$srv" "$level" <<'EOF'
import json, sys, pathlib
srv, level = pathlib.Path(sys.argv[1]), sys.argv[2]
def ref(pack):
    h = json.loads((srv / pack / "manifest.json").read_text())["header"]
    return [{"pack_id": h["uuid"], "version": h["version"]}]
(srv / "worlds" / level / "world_behavior_packs.json").write_text(json.dumps(ref("behavior_packs/breeze_hud")))
(srv / "worlds" / level / "world_resource_packs.json").write_text(json.dumps(ref("resource_packs/breeze_ui")))
props = srv / "server.properties"
lines = props.read_text().splitlines()
# allow-list off: newer servers refuse an allowlist without online sign-in; no player joins anyway
want = {"level-name": level, "content-log-file-enabled": "true", "content-log-console-output-enabled": "true", "allow-list": "false"}
seen = set()
for i, l in enumerate(lines):
    k = l.split("=", 1)[0].strip()
    if k in want: lines[i] = f"{k}={want[k]}"; seen.add(k)
lines += [f"{k}={v}" for k, v in want.items() if k not in seen]
props.write_text("\n".join(lines) + "\n")
EOF

echo "== starting the server"
cd "$srv"
mkfifo console
sleep 900 > console &
holder=$!
LD_LIBRARY_PATH=. ./bedrock_server < console > "$out/server.log" 2>&1 &
pid=$!
for _ in $(seq 1 180); do
  grep -q "Server started" "$out/server.log" && break
  kill -0 "$pid" 2>/dev/null || break
  sleep 1
done
alive=yes; kill -0 "$pid" 2>/dev/null || alive=no
sleep 25            # the HUD's interval runs; scripts log what they log
kill -0 "$pid" 2>/dev/null || alive=no
# never block: if the server already quit, nobody reads the console
timeout 5 bash -c 'echo stop > console' 2>/dev/null || true
for _ in $(seq 1 60); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
kill "$pid" 2>/dev/null || true; kill "$holder" 2>/dev/null || true
cat "$srv"/ContentLog__* > "$out/content.log" 2>/dev/null || : > "$out/content.log"
cd /

all="$out/server.log $out/content.log"
fail=0
echo "== $label results"
if grep -q "Server started" "$out/server.log"; then echo "PASS server started"; else echo "FAIL server never started"; fail=1; fi
if [ "$alive" = yes ]; then echo "PASS server kept running until told to stop"; else echo "FAIL server quit by itself"; fail=1; fi
if cat $all | grep -q "\[BreezeProbe\] main.js ran to the end"; then echo "PASS Breeze HUD script ran to its last line"; else echo "FAIL the Breeze HUD script did not reach its last line"; fail=1; fi
errs=$(cat $all | grep -iE "\[Scripting\].*(error|exception|fail)|\[Breeze\]|pack.*(error|invalid|failed|missing|not found|unknown)|manifest.*(error|invalid)|dependenc.*(error|missing|not found)" | grep -v "\[BreezeProbe\]" || true)
if [ -n "$errs" ]; then echo "FAIL errors in the logs:"; echo "$errs" | head -40; fail=1; else echo "PASS no pack or script errors in the server or content log"; fi
echo "-- server.log (whole):"
cat "$out/server.log"
echo "-- content.log (first 80 lines):"
head -80 "$out/content.log"
exit $fail
