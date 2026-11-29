'use strict';
// A local stand-in for the Breeze API, for the emulator test when the live
// API does not serve the add-on yet. It runs the API's real route code
// (breeze-api/breeze-api/src/bedrock.js) over the add-on in
// Breeze-Bedrock/dist/, and answers news and changelog with empty lists.
//
//   node standin-api.cjs <bedrock.js> <dist folder> [port]
const path = require('path');
const express = require('express');

const [bedrockJs, dist, port = '8787'] = process.argv.slice(2);
process.env.BREEZE_BEDROCK_DIR = path.resolve(dist);
const app = express();
app.use(express.json());
const ok = (res, data = {}, status = 200) => res.status(status).json({ success: true, ...data });
const fail = (res, error, status = 400) => res.status(status).json({ success: false, error });
require(path.resolve(bedrockJs))(app, { ok, fail, versionsRoot: path.resolve(dist, '..') });
app.get('/announcements', (req, res) => ok(res, { announcements: [] }));
app.get('/changelog', (req, res) => ok(res, { entries: [] }));
app.use((req, res) => fail(res, 'Not found', 404));
app.listen(Number(port), '0.0.0.0', () => console.log(`stand-in API on ${port}`));
