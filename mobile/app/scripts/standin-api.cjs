'use strict';
// A local stand-in for the Breeze API, for the emulator test. It runs the
// API's real route code where it can:
//   - the add-on: breeze-api/breeze-api/src/bedrock.js over the add-on in
//     Breeze-Bedrock/dist/;
//   - sign-in: breeze-api/breeze-api/src/auth-ms.js (POST /auth/device/start
//     and /poll), with Microsoft and Xbox Live answered here (a made-up code,
//     a Bedrock-only Xbox profile) and the account step played by a small
//     stand-in: it gives a Bedrock account only when the app asked for one
//     (allowBedrock), as the real API does for a Microsoft account without
//     Java Edition.
// News and changelog are empty lists.
//
//   node standin-api.cjs <bedrock.js> <dist folder> [port] [auth-ms.js]
const path = require('path');
const crypto = require('crypto');
const express = require('express');

const [bedrockJs, dist, port = '8787', authJs] = process.argv.slice(2);
process.env.BREEZE_BEDROCK_DIR = path.resolve(dist);
const app = express();
app.use(express.json());
const ok = (res, data = {}, status = 200) => res.status(status).json({ success: true, ...data });
const fail = (res, error, status = 400) => res.status(status).json({ success: false, error });
require(path.resolve(bedrockJs))(app, { ok, fail, versionsRoot: path.resolve(dist, '..') });
app.get('/announcements', (req, res) => ok(res, { announcements: [] }));
app.get('/changelog', (req, res) => ok(res, { entries: [] }));

const accounts = new Map(); // token -> user
if (authJs) {
  // Microsoft and Xbox Live, as the real route code sees them. The player
  // "approves" on the sixth poll, so the code screen stays up a while.
  let polls = 0;
  const realFetch = global.fetch;
  const json = (body, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
  global.fetch = async (url, init = {}) => {
    const u = String(url);
    if (u.includes('oauth20_connect')) {
      polls = 0;
      return json({ device_code: 'standin', user_code: 'BRZ-TEST', interval: 3, expires_in: 900, verification_uri: 'https://www.microsoft.com/link' });
    }
    if (u.includes('oauth20_token')) {
      polls += 1;
      return polls < 6 ? json({ error: 'authorization_pending' }, 400) : json({ access_token: 'standin-ms' });
    }
    if (u.includes('user.auth.xboxlive.com')) return json({ Token: 'standin-xbl', DisplayClaims: { xui: [{ uhs: 'u' }] } });
    if (u.includes('xsts.auth.xboxlive.com')) {
      const body = JSON.parse(init.body || '{}');
      if (body.RelyingParty === 'http://xboxlive.com') {
        return json({ Token: 't', DisplayClaims: { xui: [{ uhs: 'u', xid: '2535400000000001', gtg: 'Pocket Tester' }] } });
      }
      return json({ Token: 'standin-xsts', DisplayClaims: { xui: [{ uhs: 'u' }] } });
    }
    if (u.includes('login_with_xbox')) return json({ access_token: 'standin-mc' });
    return realFetch(url, init);
  };
  require(path.resolve(authJs))(app, {
    ok,
    fail,
    log: { error: console.error, warn: console.warn, info: console.log },
    // This Microsoft account has no Java profile (the real API's 404 case).
    issueBreezeSessionForMcToken: async (mcToken, contact, options = {}) => {
      if (typeof options.bedrockIdentity !== 'function') return { error: 'Invalid or expired Minecraft token', status: 401 };
      const xbox = await options.bedrockIdentity();
      const uuid = '0000000000000000' + BigInt(xbox.xuid).toString(16).padStart(16, '0');
      const user = { uuid, username: `.${xbox.gamertag}`, role: 'user', edition: 'bedrock' };
      const token = crypto.randomBytes(24).toString('hex');
      accounts.set(token, user);
      console.log(`stand-in: Bedrock account for ${user.username}`);
      return { token, user };
    },
  });
}
app.get('/users/me', (req, res) => {
  const user = accounts.get(String(req.headers.authorization || '').replace(/^Bearer /, ''));
  return user ? ok(res, { user }) : fail(res, 'Invalid or expired token', 403);
});
app.use((req, res) => fail(res, 'Not found', 404));
app.listen(Number(port), '0.0.0.0', () => console.log(`stand-in API on ${port}`));
