'use strict';
/* ============================================================
   bedrock.js, the Breeze add-on for Bedrock Edition (1.3.0)
   ------------------------------------------------------------
   Serves the add-on the way the mod jars are served: whatever is
   in versions/bedrock/ (filled by deploy-to-host.sh --bedrock),
   the newest Breeze-<version>.mcaddon there, with the SHA-256
   from that folder's SHA256SUMS. The launcher checks the hash
   before it imports anything. Public, like launcher downloads.

     GET /bedrock/addon          { available, version, file, sha256, size, url }
     GET /bedrock/addon/:file    the file itself (only names listed in SHA256SUMS)

   Env: BREEZE_BEDROCK_DIR (tests; default <versions>/bedrock).
   ============================================================ */

const fs = require('fs');
const path = require('path');

const FILE_RE = /^Breeze(?:-(?:UI|HUD))?-(\d+)\.(\d+)\.(\d+)\.(mcaddon|mcpack)$/;

/** { name: sha256 } from a SHA256SUMS file, only well-formed lines with safe names. */
function readSums(dir) {
    let text;
    try {
        text = fs.readFileSync(path.join(dir, 'SHA256SUMS'), 'utf8');
    } catch {
        return {};
    }
    const out = {};
    for (const line of text.split(/\r?\n/)) {
        const m = /^([0-9a-f]{64}) [ *]?(\S+)$/.exec(line.trim());
        if (m && FILE_RE.test(m[2])) out[m[2]] = m[1];
    }
    return out;
}

/** The newest listed .mcaddon that is really on disk, or null. */
function latestAddon(dir) {
    const sums = readSums(dir);
    let best = null;
    for (const [name, sha256] of Object.entries(sums)) {
        const m = FILE_RE.exec(name);
        if (!m || m[4] !== 'mcaddon' || !name.startsWith('Breeze-')) continue;
        let size;
        try {
            const st = fs.statSync(path.join(dir, name));
            if (!st.isFile()) continue;
            size = st.size;
        } catch {
            continue;
        }
        const v = [Number(m[1]), Number(m[2]), Number(m[3])];
        const newer = !best || v[0] !== best.v[0] ? !best || v[0] > best.v[0] : v[1] !== best.v[1] ? v[1] > best.v[1] : v[2] > best.v[2];
        if (newer) best = { v, name, sha256, size };
    }
    return best;
}

module.exports = function registerBedrock(app, ctx) {
    const { ok, fail, versionsRoot } = ctx;
    const dir = () => path.resolve(process.env.BREEZE_BEDROCK_DIR || path.join(versionsRoot, 'bedrock'));

    app.get('/bedrock/addon', (req, res) => {
        const best = latestAddon(dir());
        if (!best) return ok(res, { available: false });
        return ok(res, {
            available: true,
            version: best.v.join('.'),
            file: best.name,
            sha256: best.sha256,
            size: best.size,
            url: `/bedrock/addon/${encodeURIComponent(best.name)}`,
        });
    });

    app.get('/bedrock/addon/:file', (req, res) => {
        const name = String(req.params.file || '');
        const sums = readSums(dir());
        if (!FILE_RE.test(name) || !sums[name]) return fail(res, 'Bedrock add-on file not found', 404);
        const filePath = path.join(dir(), name);
        if (!fs.existsSync(filePath)) return fail(res, 'Bedrock add-on file not found', 404);
        res.setHeader('X-Breeze-SHA256', sums[name]);
        return res.download(filePath, name);
    });
};

module.exports.latestAddon = latestAddon;
module.exports.readSums = readSums;
