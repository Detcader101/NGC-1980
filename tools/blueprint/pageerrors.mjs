#!/usr/bin/env node
// pageerrors.mjs - load a dev page for a few seconds and print its errors (page errors, console errors, failed requests).
//   CHROME_PATH=... node blueprint/pageerrors.mjs "<url>" [ms]
import puppeteer from 'puppeteer-core';
const [url, ms = 20000] = process.argv.slice(2);
const br = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const pg = await br.newPage(); const out = [];
pg.on('pageerror', e => out.push('pageerror: ' + (e.stack || e).toString().split('\n').slice(0, 3).join(' | ')));
pg.on('console', m => { if (m.type() === 'error') out.push('console: ' + m.text()); });
pg.on('requestfailed', r => out.push('requestfailed: ' + r.url()));
await pg.goto(url, { waitUntil: 'load' }).catch(e => out.push('goto: ' + e));
await new Promise(r => setTimeout(r, +ms));
console.log('__T:', await pg.evaluate('!!window.__T')); console.log(out.slice(0, 10).join('\n') || 'no errors');
await br.close();
