// NGC-1980 crash / error log (always on; classic script, loaded by index.html BEFORE main.js so a failed module load
// is caught too). Keeps the last 400 lines in memory and in localStorage ('tz_crashlog'); when a run ends without a
// pagehide (tab crash, GPU reset, kill, power loss) the next load keeps that log as 'tz_crashlog_prev' and says so on
// the title screen. F9 (any time) saves current + previous log as a text file. Every entry carries a code:
//   E01 ERROR        uncaught exception (file:line)              E02 REJECT   unhandled promise rejection
//   E03 CONTEXTLOST  WebGL context lost (E03R = restored)        E04 CONSOLE  console.error from the game
//   E05 BOOT         main.js did not reach its first frame in 20 s (module/import failure, blocked file)
//   E06 LONGTASK     main thread stalled >= 500 ms               E07 LOWFPS   < 20 fps for 5 one-second samples
//   E08 MEMORY       JS heap > 90 % of the limit                 E09 UNCLEAN  the previous run ended without pagehide
//   W01 FPSCAP       the frame interval sits on a vsync multiple (60 / 30 fps cap: GX Control limiter, a 60 Hz monitor
//                    or Chrome falling back to the integrated GPU) while the game is not GPU bound
//   I00 INFO         boot facts (UA, GPU, screen, pixel ratio, URL), state changes, periodic fps/heap samples
// Posted to tools/serve.mjs /__log (loopback only) as well, so a local run also lands in tools/runs/client-log.txt.
(function () {
  'use strict';
  const KEY = 'tz_crashlog', PREV = KEY + '_prev', LIVE = KEY + '_live', MAX = 400;
  const lines = [], t0 = performance.now();
  let fpsLow = 0, capHits = 0, capSaid = false, lastSave = 0, booted = false, prevUnclean = null, toast = null, toastT = 0;
  let gs = '-', gm = '-';   // game state / mode, handed over with every fps sample
  const state = () => gs + '/' + gm;
  const heap = () => { const m = /** @type {any} */ (performance).memory; return m ? ' heap ' + (m.usedJSHeapSize / 1048576).toFixed(0) + '/' + (m.jsHeapSizeLimit / 1048576).toFixed(0) + 'MB' : ''; };
  const store = (k, v) => { try { localStorage.setItem(k, v); } catch (e) {} };
  const load = k => { try { return localStorage.getItem(k); } catch (e) { return null; } };
  const save = () => { lastSave = performance.now(); store(KEY, lines.join('\n')); };
  const post = (m) => { if (!/^(127\.|localhost$|::1$)/.test(location.hostname)) return; try { navigator.sendBeacon('/__log', 'CRASHLOG ' + m); } catch (e) {} };
  const log = (code, msg, urgent) => {
    const line = '[' + ((performance.now() - t0) / 1000).toFixed(1).padStart(7) + 's ' + state() + '] ' + code + ' ' + String(msg).replace(/\s+/g, ' ').slice(0, 600);
    lines.push(line); if (lines.length > MAX) lines.shift();
    if (urgent) { save(); post(line); if (/^E0[12359]/.test(code)) show(code + ' ' + String(msg).slice(0, 90)); }   // toast only for real failures; long tasks, low fps, console.error just go to the log
    else if (performance.now() - lastSave > 5000) save();
    window.__xrlog?.('CRASHLOG ' + line);
  };
  const show = (text) => {
    if (!document.body) return;
    if (!toast) { toast = document.createElement('div'); toast.id = 'crashtoast'; toast.style.cssText = 'position:fixed;left:8px;bottom:8px;z-index:9999;max-width:46vw;padding:6px 10px;font:12px/1.4 monospace;color:#fdd;background:rgba(80,0,0,.78);border:1px solid #a33;pointer-events:none;white-space:pre-wrap'; document.body.appendChild(toast); }
    toast.textContent = text + '\nF9 saves the crash log'; toast.style.display = 'block'; toastT = performance.now();
    setTimeout(() => { if (toast && performance.now() - toastT > 7900) toast.style.display = 'none'; }, 8000);
  };
  const dump = () => {
    const prev = load(PREV);
    return '# NGC-1980 crash log  ' + new Date().toISOString() + '  ' + location.href + '\n' + (prevUnclean ? '# the run before this one ended without a pagehide (see PREVIOUS RUN at the end)\n' : '') +
      '\n## THIS RUN\n' + lines.join('\n') + (prev ? '\n\n## PREVIOUS RUN\n' + prev : '') + '\n';
  };
  const download = () => {
    const a = document.createElement('a'), d = new Date(), p = n => String(n).padStart(2, '0');
    a.href = URL.createObjectURL(new Blob([dump()], { type: 'text/plain' }));
    a.download = 'ngc1980-crashlog-' + d.getFullYear() + p(d.getMonth() + 1) + p(d.getDate()) + '-' + p(d.getHours()) + p(d.getMinutes()) + '.txt';
    document.body.appendChild(a); a.click(); setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 1000);
    log('I00', 'log saved as ' + a.download);
  };

  // ---- previous run -------------------------------------------------------------------------------------------
  if (load(LIVE)) { const p = load(KEY); if (p) store(PREV, p); prevUnclean = (p || '').trim().split('\n').pop() || '(empty)'; }
  store(LIVE, '1');
  addEventListener('pagehide', () => { log('I00', 'pagehide (clean exit)'); save(); try { localStorage.removeItem(LIVE); } catch (e) {} });
  if (prevUnclean) log('E09', 'UNCLEAN previous run ended without pagehide; its last line: ' + prevUnclean, true);

  // ---- boot facts ---------------------------------------------------------------------------------------------
  log('I00', 'LOAD ' + navigator.userAgent + ' | ' + screen.width + 'x' + screen.height + ' dpr ' + devicePixelRatio + ' cores ' + (navigator.hardwareConcurrency || '?') + ' mem ' + (/** @type {any} */ (navigator).deviceMemory || '?') + 'GB | ' + location.search);
  const gpuProbe = () => {
    try { const c = document.querySelector('canvas'); const gl = c && (c.getContext('webgl2') || c.getContext('webgl')); if (!gl) return false;
      const d = gl.getExtension('WEBGL_debug_renderer_info'); log('I00', 'GPU ' + (d ? gl.getParameter(d.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)) + ' | ' + (gl instanceof WebGL2RenderingContext ? 'webgl2' : 'webgl1') + ' maxTex ' + gl.getParameter(gl.MAX_TEXTURE_SIZE) + ' lost ' + gl.isContextLost()); return true; } catch (e) { return false; }
  };

  // ---- errors -------------------------------------------------------------------------------------------------
  addEventListener('error', e => log('E01', 'ERROR ' + e.message + ' @' + (e.filename || '').replace(location.origin, '') + ':' + e.lineno + ':' + e.colno + (e.error && e.error.stack ? ' | ' + e.error.stack.split('\n').slice(1, 4).join(' <- ') : ''), true), true);
  addEventListener('unhandledrejection', e => log('E02', 'REJECT ' + (e.reason && (e.reason.stack || e.reason.message) || e.reason), true));
  addEventListener('webglcontextlost', e => { const sm = /** @type {any} */ (e).statusMessage; log('E03', 'CONTEXTLOST' + (sm ? ' ' + sm : '') + heap(), true); }, true);
  addEventListener('webglcontextrestored', () => log('E03R', 'CONTEXTRESTORED', true), true);
  { const o = console.error; console.error = (...a) => { log('E04', 'CONSOLE ' + a.map(x => x && x.stack || String(x)).join(' '), true); o.apply(console, a); }; }
  try { new PerformanceObserver(l => { for (const e of l.getEntries()) if (e.duration >= 500) log('E06', 'LONGTASK ' + Math.round(e.duration) + 'ms' + heap(), e.duration >= 2000); }).observe({ type: 'longtask', buffered: true }); } catch (e) {}
  document.addEventListener('visibilitychange', () => log('I00', 'visibility ' + document.visibilityState));
  setTimeout(() => { if (!booted) log('E05', 'BOOT main.js never reached its first frame (module/import failure? see E01 above, or the server is not serving game/js)', true); }, 20000);

  // ---- samples from main.js: window.__crashlog.fps(fps, pixRatio, state, mode) once a second ----------------------------------
  let n = 0, lastState = '', gpuDone = false;
  const fps = (f, pix, st, md) => {
    booted = true; n++; gs = st || gs; gm = md || gm;
    if (!gpuDone) gpuDone = gpuProbe();
    const s = state(); if (s !== lastState) { log('I00', 'state ' + s); lastState = s; }
    if (f < 20) { if (++fpsLow === 5) log('E07', 'LOWFPS ' + f + ' fps for 5 s at res ' + Math.round(pix * 100) + '%' + heap(), true); } else fpsLow = 0;
    // a 60 / 30 fps cap: the renderer sits exactly on a vsync multiple while the dynamic resolution is at its ceiling
    if (!capSaid && pix >= 0.99 && (Math.abs(f - 60) <= 1 || Math.abs(f - 30) <= 1)) { if (++capHits === 10) { capSaid = true; log('W01', 'FPSCAP steady ' + f + ' fps at full res for 10 s: vsync-capped (GX Control fps limiter, 60 Hz display, power saving, or the integrated GPU; see the GPU line)', true); } } else capHits = 0;
    const m = /** @type {any} */ (performance).memory;
    if (m && m.usedJSHeapSize > 0.9 * m.jsHeapSizeLimit) log('E08', 'MEMORY' + heap(), true);
    if (n % 5 === 0) log('I00', 'fps ' + f + ' res ' + Math.round(pix * 100) + '%' + heap());
  };
  addEventListener('keydown', e => { if (e.code === 'F9') { e.preventDefault(); download(); } });
  // the title screen: say when the last run died
  addEventListener('DOMContentLoaded', () => {
    if (!prevUnclean) return;
    const gi = document.getElementById('gpuinfo'); if (!gi) return;
    const el = document.createElement('p'); el.id = 'crashnote'; el.style.cssText = 'color:#e88;margin-top:6px;font-size:12px';
    el.textContent = 'Last run ended abnormally (' + prevUnclean.slice(0, 120) + ') - F9 saves the crash log'; gi.after(el);
  });
  window.__crashlog = { fps, log, dump, download, lines };
})();
