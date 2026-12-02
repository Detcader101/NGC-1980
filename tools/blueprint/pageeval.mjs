#!/usr/bin/env node
// pageeval.mjs - load a page, wait for an expression to be truthy, evaluate a script and print the JSON result.
//   CHROME_PATH=... node blueprint/pageeval.mjs "<url>" "<ready expr>" "<js expr>"
import puppeteer from 'puppeteer-core';
const [url, ready, js] = process.argv.slice(2);
const br = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const pg = await br.newPage(); const errs = []; pg.on('pageerror', e => errs.push(String(e)));
await pg.goto(url, { waitUntil: 'load' });
await pg.waitForFunction(ready, { timeout: 120000 }).catch(() => errs.push('not ready'));
try { console.log(JSON.stringify(await pg.evaluate(js), null, 0)); } catch (e) { console.log('eval error', String(e).slice(0, 400)); }
if (errs.length) console.log('ERRORS', errs.slice(0, 4).join('\n'));
await br.close();
