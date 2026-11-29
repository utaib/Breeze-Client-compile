// Product text rules (CLAUDE.md): no em dashes, and no "coming soon" or
// "not implemented yet" in anything a player can see. Fails the build.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const roots = ["src", "index.html", "src-tauri/src", "handoff/src", "handoff/android/src"];
const banned = [/—/, /coming soon/i, /not implemented/i];
let bad = 0;
function walk(p) {
  let st;
  try { st = statSync(p); } catch { return; }
  if (st.isDirectory()) return readdirSync(p).forEach((f) => walk(join(p, f)));
  if (!/\.(jsx?|css|html|rs|kt|xml)$/.test(p)) return;
  readFileSync(p, "utf8").split("\n").forEach((line, i) => {
    for (const re of banned) if (re.test(line)) { console.error(`${p}:${i + 1}: ${line.trim()}`); bad++; }
  });
}
roots.forEach(walk);
if (bad) { console.error(`text-check: ${bad} line(s) break the product text rules`); process.exit(1); }
console.log("text-check: ok");
