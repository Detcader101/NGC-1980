#!/usr/bin/env node
// snap.mjs - headless "oracle" harness for the Thrust/Zarch browser game.
// Serves game/ (or uses --url), opens the page in headless Chrome with software WebGL,
// runs a scene script of steps, and writes screenshots + log.txt + result.json to tools/runs/.
//
//   node snap.mjs scenes/smoke.json
//   node snap.mjs scenes/cave.json --url http://127.0.0.1:8765/
//   node snap.mjs --query "?debug&auto" --steps "wait 1500" "shot a" "expect __G.G.mode==='zarch'"
//
// See README.md for the step reference.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import puppeteer from 'puppeteer-core';
import { sourceInfo, hostInfo, digest, fixtureDigest } from './evidence.mjs';
import { createEvidenceCapture } from './browser-evidence.mjs';
import { voiceBankIndex } from './voice-bank.mjs';

const TOOLS = path.dirname(fileURLToPath(import.meta.url));
const GAME = path.resolve(TOOLS, '..', 'game');
const BROWSERS = [
  process.env.CHROME_PATH,
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
].filter(Boolean);

// ---------- CLI ----------
function parseArgs(argv) {
  const o = { steps: null, script: null };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    const next = () => argv[++i];
    if (a === '--url') o.url = next();
    else if (a === '--query') o.query = next();
    else if (a === '--name') o.name = next();
    else if (a === '--out') o.out = next();
    else if (a === '--browser') o.browser = next();
    else if (a === '--headful') o.headful = true;
    else if (a === '--gpu') o.gpu = next();
    else if (a === '--seed') o.seed = +next();
    else if (a === '--frames') o.frames = +next();
    else if (a === '--capture') o.capture = true;
    else if (a === '--no-benchmark') o.noBenchmark = true;
    else if (a === '--allow-console-errors') o.allowConsoleErrors = true;
    else if (a === '--width') o.width = +next();
    else if (a === '--height') o.height = +next();
    else if (a === '--steps') { o.steps = []; while (argv[i + 1] && !argv[i + 1].startsWith('--')) o.steps.push(argv[++i]); }
    else if (a === '-h' || a === '--help') o.help = true;
    else if (!o.script) o.script = a;
    else throw new Error('unexpected argument: ' + a);
  }
  return o;
}

async function loadScript(file) {
  const abs = path.resolve(file);
  if (/\.(m?js)$/i.test(abs)) {
    const mod = await import(pathToFileURL(abs).href);
    const d = mod.default ?? mod;
    return typeof d === 'function' ? { name: path.basename(abs).replace(/\.\w+$/, ''), run: d } : d;
  }
  return JSON.parse(fs.readFileSync(abs, 'utf8'));
}

// ---------- static server ----------
const MIME = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css', '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg',
  '.gif': 'image/gif', '.svg': 'image/svg+xml', '.wav': 'audio/wav', '.mp3': 'audio/mpeg', '.ogg': 'audio/ogg',
  '.glb': 'model/gltf-binary', '.gltf': 'model/gltf+json', '.bin': 'application/octet-stream', '.wasm': 'application/wasm',
  '.txt': 'text/plain', '.ico': 'image/x-icon',
};
function startServer(root, source, logFile) {
  return new Promise((resolve, reject) => {
    const srv = http.createServer((req, res) => {
      let p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
      if (p === '/favicon.ico' && !fs.existsSync(path.join(root, 'favicon.ico'))) { res.writeHead(204); return res.end(); }
      if (p === '/__log' && req.method === 'POST') { let body = ''; req.on('data', c => { if (body.length < 65536) body += c; }); req.on('end', () => { if (logFile) fs.appendFile(logFile, new Date().toISOString() + ' ' + body + '\n', () => {}); res.writeHead(204); res.end(); }); return; }   // game/js/crashlog.js (and ?xrlog) posts: kept with the run
      if (p === '/version.json') { res.writeHead(200, { 'Content-Type': 'application/json' }); return res.end(JSON.stringify(source)); }
      if (p === '/audio/voices/index.json') { res.writeHead(200, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' }); return res.end(JSON.stringify(voiceBankIndex(root))); }
      if (p.endsWith('/')) p += 'index.html';
      const f = path.resolve(root, '.' + p);
      if (!f.startsWith(root)) { res.writeHead(403); return res.end(); }
      fs.readFile(f, (err, buf) => {
        if (err) { res.writeHead(404, { 'Content-Type': 'text/plain' }); return res.end('not found'); }
        res.writeHead(200, { 'Content-Type': MIME[path.extname(f).toLowerCase()] || 'application/octet-stream', 'Cache-Control': 'no-store' });
        res.end(buf);
      });
    });
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => resolve(srv));
  });
}

// ---------- step parsing ----------
// A step may be a string ("key tap Space 1000"), an array (["key","tap","Space",1000]) or an object ({op:"wait", ms:500}).
function normStep(s) {
  if (typeof s === 'string') {
    const m = s.match(/^\s*(\S+)\s*(.*)$/s);
    const op = m[1], rest = m[2];
    if (['eval', 'expect', 'log', 'waitfor', 'waitFor'].includes(op)) {
      // expressions keep the rest verbatim; waitfor takes "[timeoutMs] expr"
      if (op.toLowerCase() === 'waitfor') { const t = rest.match(/^(\d+)\s+(.*)$/s); return t ? [op, t[2], +t[1]] : [op, rest]; }
      return [op, rest];
    }
    return [op, ...rest.split(/\s+/).filter(Boolean)];
  }
  if (Array.isArray(s)) return s;
  if (s && typeof s === 'object') {
    const { op, ...r } = s;
    switch (op) {
      case 'wait': return ['wait', r.ms];
      case 'key': return ['key', r.action || 'tap', r.code, r.ms];
      case 'eval': case 'expect': case 'log': return [op, r.expr ?? r.msg, r.label];
      case 'waitFor': case 'waitfor': return ['waitFor', r.expr, r.timeout];
      case 'shot': return ['shot', r.name];
      case 'clip': return ['clip', r.name, r.ms];
      case 'benchmark': return ['benchmark', r.name, r.frames];
      case 'goto': return ['goto', r.query];
      case 'click': return ['click', r.x, r.y];
      case 'notblank': return ['notblank', r.min];
      default: return [op, ...Object.values(r)];
    }
  }
  throw new Error('bad step: ' + JSON.stringify(s));
}

const sleep = ms => new Promise(r => setTimeout(r, ms));
const stamp = () => new Date().toISOString().replace(/[:.]/g, '-').replace('T', '_').slice(0, 19);

// ---------- main ----------
async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help || (!args.script && !args.steps)) {
    console.log(fs.readFileSync(path.join(TOOLS, 'README.md'), 'utf8'));
    process.exit(args.help ? 0 : 2);
  }
  const scene = args.script ? await loadScript(args.script) : {};
  if (args.steps) scene.steps = args.steps;
  const name = (args.name || scene.name || 'adhoc').replace(/[^\w.-]+/g, '_');
  const query = args.query ?? scene.query ?? '?debug&auto';
  const W = args.width || scene.width || 1280, H = args.height || scene.height || 720;
  const allowConsoleErrors = args.allowConsoleErrors || scene.allowConsoleErrors || false;
  const rendererMode = args.gpu || 'swiftshader';
  if (!['swiftshader', 'hardware'].includes(rendererMode)) throw new Error('--gpu must be swiftshader or hardware');
  const seed = args.seed ?? scene.seed ?? null;
  if (seed !== null && !Number.isInteger(seed)) throw new Error('--seed must be an integer');

  const runDir = path.resolve(args.out || path.join(TOOLS, 'runs', `${stamp()}-${name}`));
  fs.mkdirSync(runDir, { recursive: true });
  const logLines = [];
  const t0 = Date.now();
  const log = (kind, msg) => {
    const line = `[${((Date.now() - t0) / 1000).toFixed(3).padStart(8)}] ${kind.padEnd(8)} ${msg}`;
    logLines.push(line);
    console.log(line);
  };
  const result = { schemaVersion: 2, name, query, seed, viewport: { width: W, height: H, deviceScaleFactor: 1 },
    sceneSha256: args.script ? fixtureDigest(path.resolve(args.script), scene.fixtureFiles) : digest(JSON.stringify(args.steps)),
    command: [process.execPath, ...process.argv.slice(1)],
    rendererMode, host: hostInfo(), source: sourceInfo(path.resolve(TOOLS, '..')),
    url: null, ok: false, browser: null, gpu: null, fps: null, shots: [], clips: [], benchmarks: [],
    evals: [], expects: [], errors: [], consoleErrors: [], startedAt: new Date(t0).toISOString() };

  let server = null, browser = null;
  try {
    let base = args.url;
    if (!base) {
      server = await startServer(GAME, result.source, path.join(runDir, 'client-log.txt'));
      base = `http://127.0.0.1:${server.address().port}/`;
      log('server', `serving ${GAME} at ${base}`);
    } else log('server', `using existing ${base}`);
    result.servedSource = await fetch(new URL('/version.json', base), { signal: AbortSignal.timeout(5000) }).then(r => r.json()).catch(() => ({ unknown: true }));
    result.sourceQualification = server ? 'Owned server serves the fingerprinted local game tree.'
      : 'External server version is recorded separately; the local source fingerprint alone does not prove remote content.';
    const pageUrl = new URL(query, base).href;
    result.url = pageUrl;

    const exe = args.browser || BROWSERS.find(p => fs.existsSync(p));
    if (!exe) throw new Error('no Chrome/Edge found; pass --browser or set CHROME_PATH');
    result.browser = exe;
    browser = await puppeteer.launch({
      executablePath: exe,
      protocolTimeout: 1800000,   // (ngc/bugsweep) puppeteer's default 180 s cut every longer waitFor short: a 400 s wait timed out at 180 s
      headless: args.headful ? false : 'new',
      defaultViewport: { width: W, height: H, deviceScaleFactor: 1 },
      args: [
        `--window-size=${W},${H}`,
        ...(rendererMode === 'swiftshader' ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : []),
        '--ignore-gpu-blocklist', '--enable-webgl',
        '--disable-background-timer-throttling', '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows',
        '--autoplay-policy=no-user-gesture-required', '--mute-audio', '--no-first-run', '--no-default-browser-check',
      ],
    });
    result.browserVersion = await browser.version();
    log('browser', `${exe} ${result.browserVersion}`);
    const page = await browser.newPage();
    if (seed !== null) await page.evaluateOnNewDocument(seed => {
      let state = seed >>> 0;
      Math.random = () => { state += 0x6D2B79F5; let x = state; x = Math.imul(x ^ x >>> 15, x | 1); x ^= x + Math.imul(x ^ x >>> 7, x | 61); return ((x ^ x >>> 14) >>> 0) / 4294967296; };
    }, seed);
    const evidence = createEvidenceCapture({ page, runDir, result, log, frames: args.frames });

    page.on('console', m => {
      const loc = m.location?.(); const where = loc?.url ? ` (${loc.url.replace(base, '')}:${loc.lineNumber ?? '?'})` : '';
      log('console', `${m.type()}: ${m.text()}${where}`);
      if (m.type() === 'error') result.consoleErrors.push(m.text());
    });
    page.on('pageerror', e => { log('PAGEERR', e.stack || e.message || String(e)); result.errors.push(String(e.message || e)); });
    page.on('requestfailed', r => { log('REQFAIL', `${r.url()} ${r.failure()?.errorText}`); result.errors.push(`request failed: ${r.url()}`); });
    page.on('response', r => { if (r.status() >= 400) { log('HTTP', `${r.status()} ${r.url()}`); result.errors.push(`HTTP ${r.status()}: ${r.url()}`); } });

    const fail = (msg) => { log('FAIL', msg); result.expects.push({ ok: false, msg }); };
    let lastShot = null;

    // ngc/bugsweep: 'wait' and 'key hold' run on the GAME clock (__G.war.time) when the page has one: the headless build
    // runs 1-10 fps on a loaded machine and the frame step is capped at 0.1 s, so a wall-clock wait gave the game a
    // fraction of the time the scene meant (the main cause of the scene table's flakes). Use wall time outside
    // active world play (title, pause, cave); a slow frame in play is not a stopped clock. Keep the hard wall cap.
    // SNAP_WALL=1 restores wall-clock waits.
    const gclock = () => page.evaluate(() => (window.__G?.G?.state === 'play' && __G.G.mode === 'zarch' && typeof __G.war?.time === 'number') ? __G.war.time : null).catch(() => null);
    async function gameSleep(ms) {
      ms = +ms; const t0 = Date.now(); let last = process.env.SNAP_WALL ? null : await gclock();
      if (last === null) { await sleep(ms); return 'wall'; }
      let el = 0;
      for (;;) {
        await sleep(Math.min(50, Math.max(5, ms)));
        const now = Date.now(), g = await gclock();
        if (g !== null && g !== last) { el += g > last ? g - last : Math.max(0, g); last = g; }
        if (el >= ms / 1000) return 'game';
        if (now - t0 >= ms && g === null) return 'outside active world play';
        if (now - t0 > Math.max(ms * 20, ms + 120000)) return 'cap';
      }
    }
    const ctx = {
      page, log, capture: !!args.capture,
      benchmark: args.noBenchmark ? async name => {
        const reason = 'Explicit --no-benchmark: functional/visual validation only; no frame intervals sampled.';
        (result.skippedBenchmarks ||= []).push({ name, reason }); log('skip-benchmark', `${name}: ${reason}`);
      } : evidence.benchmark,
      clip: evidence.clip,
      async goto(q) {
        evidence.assertIdle();
        const u = new URL(q ?? query, base).href;
        log('goto', u);
        await page.goto(u, { waitUntil: 'load', timeout: +(process.env.SNAP_NAV_MS || 30000) });   // SNAP_NAV_MS: a loaded machine needs longer than 30 s to boot the game
        await page.bringToFront();
      },
      wait: async (ms) => { log('wait', `${ms} ms`); await gameSleep(ms); },
      async key(action, code, ms) {
        action = action || 'tap';
        log('key', `${action} ${code}${ms ? ' ' + ms + 'ms' : ''}`);
        if (action === 'down') await page.keyboard.down(code);
        else if (action === 'up') await page.keyboard.up(code);
        else if (action === 'tap') { await page.keyboard.down(code); await sleep(+ms || 60); if (!process.env.SNAP_WALL) await Promise.race([page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(1))))).catch(() => 0), sleep(10000)]); await page.keyboard.up(code); }   // (ngc/bugsweep) a tap lasts at least one game frame: at 0-2 fps a 60 ms tap fell between frames and the game, which reads the keys each frame, never saw it
        else if (action === 'hold') { await page.keyboard.down(code); await gameSleep(+ms || 60); await page.keyboard.up(code); }
        else throw new Error('key action must be down|up|tap|hold');
      },
      async click(x, y) { log('click', `${x},${y}`); await page.mouse.click(+x, +y); },
      async eval(expr, label) {
        const v = await page.evaluate(`(async()=>{ const __r = (${expr}); return JSON.parse(JSON.stringify(await __r ?? null)); })()`).catch(e => ({ __error: e.message }));
        log('eval', `${label ? label + ': ' : ''}${expr}  =>  ${JSON.stringify(v)}`);
        result.evals.push({ expr, label, value: v });
        return v;
      },
      async expect(expr, label) {
        let v, err;
        try { v = await page.evaluate(`(async()=>(${expr}))()`); } catch (e) { err = e.message; }
        const ok = !err && !!v;
        log(ok ? 'PASS' : 'FAIL', `expect ${label ? label + ': ' : ''}${expr}  =>  ${err ? 'ERROR ' + err : JSON.stringify(v)}`);
        result.expects.push({ expr, label, ok, value: v ?? null, error: err });
        return ok;
      },
      async waitFor(expr, timeout = 10000) {
        log('waitFor', `${expr} (≤${timeout} ms)`);
        // (ngc/bugsweep) the timeout is GAME time when the page has a game clock (__G.war.time): a scene's 30 s for an AI
        // leg is 30 s of the game, however slowly the loaded machine renders it. It ends on wall time only while the game
        // leaves active world play (title, pause, cave), and at a wall cap of 3-20x. SNAP_WALL=1: plain wall-clock timeout.
        timeout = +timeout;
        if (!process.env.SNAP_WALL && (await gclock()) !== null) {
          const t0 = Date.now(), cap = Math.max(3 * timeout, Math.min(20 * timeout, 600000));
          let last = await gclock(), el = 0;
          for (;;) {
            const ok = await page.evaluate(`!!(${expr})`).catch(() => false);
            if (ok) return true;
            const now = Date.now(), g = await gclock();
            if (g !== null && g !== last) { el += g > last ? g - last : Math.max(0, g); last = g; }
            if (el * 1000 >= timeout || (now - t0 >= timeout && g === null) || now - t0 > cap) break;
            await sleep(50);
          }
          fail(`waitFor timed out: ${expr}`); return false;
        }
        // no game clock yet (page loading, dev pages): wall time, at least 60 s - the load at ~150 took 28 s to boot the game
        // (polled here: page.waitForFunction rejects at once when the page's context is replaced while it boots)
        const tw = process.env.SNAP_WALL ? timeout : Math.max(timeout, 60000), tw0 = Date.now();
        while (Date.now() - tw0 < tw) { if (await page.evaluate(`!!(${expr})`).catch(() => false)) return true; await sleep(50); }
        fail(`waitFor timed out: ${expr}`); return false;
      },
      async shot(sname) {
        evidence.assertIdle();
        sname = (sname || `shot${result.shots.length + 1}`).replace(/[^\w.-]+/g, '_');
        const file = path.join(runDir, `${String(result.shots.length + 1).padStart(2, '0')}-${sname}.png`);
        const buf = await page.screenshot({ path: file, type: 'png' });
        // pixel stats of the PNG, computed in the page with a 2D canvas (no extra deps)
        const stats = await page.evaluate(async (b64) => {
          const img = await createImageBitmap(await (await fetch('data:image/png;base64,' + b64)).blob());
          const c = new OffscreenCanvas(img.width, img.height), g = c.getContext('2d');
          g.drawImage(img, 0, 0);
          const d = g.getImageData(0, 0, img.width, img.height).data;
          let sum = 0, lit = 0, n = 0; const colors = new Set();
          for (let i = 0; i < d.length; i += 16) { // every 4th pixel
            const l = 0.299 * d[i] + 0.587 * d[i + 1] + 0.114 * d[i + 2];
            sum += l; n++; if (l > 16) lit++;
            if (colors.size < 5000) colors.add((d[i] >> 4) << 8 | (d[i + 1] >> 4) << 4 | (d[i + 2] >> 4));
          }
          return { w: img.width, h: img.height, meanLuma: +(sum / n).toFixed(1), litFraction: +(lit / n).toFixed(4), colors: colors.size };
        }, Buffer.from(buf).toString('base64'));
        lastShot = { name: sname, file: path.relative(runDir, file), ...stats };
        result.shots.push(lastShot);
        log('shot', `${lastShot.file}  ${JSON.stringify(stats)}`);
        return lastShot;
      },
      async notblank(min = 0.05) {
        if (!lastShot) return fail('notblank: no screenshot taken yet');
        const ok = lastShot.litFraction >= +min && lastShot.colors > 8;
        log(ok ? 'PASS' : 'FAIL', `notblank ${lastShot.name}: litFraction=${lastShot.litFraction} (min ${min}) colors=${lastShot.colors}`);
        result.expects.push({ expr: `notblank(${lastShot.name})`, ok, value: lastShot.litFraction });
        return ok;
      },
      async logmsg(msg) { log('note', msg); },
    };

    await ctx.goto(query);
    // GPU string / WebGL sanity
    const gl = await page.evaluate(() => {
      const c = document.createElement('canvas'); const g = c.getContext('webgl2') || c.getContext('webgl');
      const ext = g && g.getExtension('WEBGL_debug_renderer_info');
      return { webgl: !!g, renderer: ext ? g.getParameter(ext.UNMASKED_RENDERER_WEBGL) : null };
    });
    log('webgl', JSON.stringify(gl));
    result.gpu = gl.renderer;
    if (!gl.webgl) result.errors.push('WebGL unavailable in this browser');

    if (typeof scene.run === 'function') {
      await scene.run(ctx);
    } else {
      for (const raw of scene.steps || []) {
        const [op, ...a] = normStep(raw);
        switch (op) {
          case 'wait': await ctx.wait(a[0]); break;
          case 'key': await ctx.key(a[0], a[1], a[2]); break;
          case 'tap': case 'hold': await ctx.key(op, a[0], a[1]); break;
          case 'down': case 'up': await ctx.key(op, a[0]); break;
          case 'click': await ctx.click(a[0], a[1]); break;
          case 'eval': await ctx.eval(a[0], a[1]); break;
          case 'expect': await ctx.expect(a[0], a[1]); break;
          case 'waitFor': case 'waitfor': await ctx.waitFor(a[0], a[1]); break;
          case 'shot': await ctx.shot(a[0]); break;
          case 'clip': await ctx.clip(a[0], a[1] ? { durationMs: +a[1] } : {}); break;
          case 'benchmark': await ctx.benchmark(a[0], a[1] ? { frames: +a[1] } : {}); break;
          case 'notblank': await ctx.notblank(a[0]); break;
          case 'goto': await ctx.goto(a[0]); break;
          case 'log': await ctx.logmsg(a[0]); break;
          default: throw new Error('unknown step op: ' + op);
        }
      }
    }

    // final telemetry
    const tail = await page.evaluate(() => ({
      gpu: document.getElementById('gpuinfo')?.textContent || null,
      fps: document.getElementById('dbg')?.textContent || null,
      mode: window.__G?.G?.mode ?? null, state: window.__G?.G?.state ?? null,
    })).catch(() => ({}));
    result.gpu = gl.renderer || tail.gpu;
    result.fps = tail.fps;
    result.final = { mode: tail.mode, state: tail.state };
    log('final', JSON.stringify(tail));
  } catch (e) {
    log('CRASH', e.stack || String(e));
    result.errors.push('harness: ' + (e.message || e));
  } finally {
    if (browser) await browser.close().catch(() => {});
    if (server) server.close();
  }

  const failedExpects = result.expects.filter(x => !x.ok).length;
  result.sourceEnd = sourceInfo(path.resolve(TOOLS, '..'));
  if (result.source.gameSha256 && result.sourceEnd.gameSha256 !== result.source.gameSha256) result.errors.push('Game source changed during this run');
  const consoleFail = !allowConsoleErrors && result.consoleErrors.length > 0;
  result.ok = result.errors.length === 0 && failedExpects === 0 && !consoleFail;
  result.summary = `${result.ok ? 'PASS' : 'FAIL'}: ${result.expects.length - failedExpects}/${result.expects.length} expects, ${result.errors.length} page errors, ${result.consoleErrors.length} console errors${consoleFail ? ' (fatal)' : ''}`;
  result.durationMs = Date.now() - t0;
  result.runDir = runDir;
  log('result', result.summary);
  fs.writeFileSync(path.join(runDir, 'log.txt'), logLines.join('\n') + '\n');
  fs.writeFileSync(path.join(runDir, 'result.json'), JSON.stringify(result, null, 2));
  console.log(`run folder: ${runDir}`);
  process.exit(result.ok ? 0 : 1);
}

main();
