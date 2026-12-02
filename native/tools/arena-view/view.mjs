#!/usr/bin/env node
// The arena's second screen: the seat's feed, live, as the agent holding that seat would read it.
//
//   node native/tools/arena-view/view.mjs                 then open http://localhost:7370 on the second monitor
//     --listen P      where the program dials in with its feed (default 7361: the program's --arena-viewer)
//     --connect P     instead, connect to a feed served on 127.0.0.1:P (ngc-arena's examples/watch --listen P)
//     --http P        the page (default 7370)
//     --rate HZ       ask the feed for this many frames a second (default: the publisher's: 60 live, the entrant's
//                     own rate in a replay)
//     --dump FILE     every frame folded (tick, canonical content) and every action, for check.mjs
//     --shots DIR     the page's state saved at each picture the program takes (`# doc: shot`), shown by
//                     http://localhost:7370/?state=/shots/<name>.json
//     --serve-only    no feed: only the page and the saved states (for capturing them)
//     --seat-bridge   also bridge the seat: an agent connects to 127.0.0.1:7360 here (as to `serve`: the scripted
//                     pilot's `client`, the model harness `bot.mjs --port 7360`) and the program, started with
//                     `--arena-seat socket`, dials 127.0.0.1:7362; the bytes go through unchanged (--agent-port,
//                     --program-port to change them)
//
// No dependency beyond Node itself (22). The program runs on Windows and this in WSL: Windows reaches WSL's localhost,
// WSL does not reach Windows', so the program dials in (findings/native-arena-view.md).

import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { canon, classify, flowText, fold, leaves } from './feed.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const val = (f, d) => {
  const i = argv.indexOf(f);
  return i >= 0 ? argv[i + 1] : d;
};
const has = (f) => argv.includes(f);
const LISTEN = Number(val('--listen', 7361));
const CONNECT = val('--connect') ? Number(val('--connect')) : null;
const HTTP = Number(val('--http', 7370));
const RATE = val('--rate') ? Number(val('--rate')) : null;
const DUMP = val('--dump');
const SHOTS = val('--shots');
const LIT_MS = 500;

const dump = DUMP ? fs.createWriteStream(DUMP) : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });

// ---------------------------------------------------------------- what the viewer holds
let v; // the view's state
function reset(why) {
  v = {
    connected: false,
    why,
    brief: null,
    state: null, // the folded frame
    frame: null, // the newest frame's header: seq, base, t, kind, ack, bytes
    layout: { top: [], sub: {}, ids: [] }, // stable slots: keys in the order first seen, ids of things ever seen
    changed: {}, // path -> wall ms of its last change
    action: null, // the newest action that set, pressed or turned something: {tick, seq, line, body}
    receipt: null, // the newest action of any kind (a model's harness sends read receipts)
    held: {}, // the controls as the actions left them (axes and the head hold until set again): set.cyclic, ..., head, press
    delays: [], // [wall ms, frame -> action ms]
    frames: [], // [wall ms, bytes, full]
    notes: {}, // status, replay, result, shot
    folds: { ok: 0, refused: 0 },
    stampLag: [],
  };
}
reset('waiting for the feed');

function noteLayout(state) {
  const L = v.layout;
  for (const [k, x] of Object.entries(state)) {
    if (['v', 'seq', 'base', 't', 'kind', 'ack', 'gone'].includes(k)) continue;
    if (!L.top.includes(k)) L.top.push(k);
    if (k === 'view' && Array.isArray(x)) {
      for (const it of x) if (!L.ids.includes(it.id)) L.ids.push(it.id);
      L.ids.sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));
    } else if (x && typeof x === 'object' && !Array.isArray(x)) {
      L.sub[k] = L.sub[k] || [];
      for (const s of Object.keys(x)) if (!L.sub[k].includes(s)) L.sub[k].push(s);
    }
  }
}

function onFrame(body, meta, bytes) {
  const now = Date.now();
  const before = v.state ? leaves(v.state) : {};
  const next = fold(v.state, body);
  if (!next) {
    v.folds.refused++;
    return false;
  }
  v.folds.ok++;
  v.state = next;
  noteLayout(next);
  const after = leaves(next);
  for (const k of new Set([...Object.keys(before), ...Object.keys(after)])) if (before[k] !== after[k]) v.changed[k] = now;
  v.frame = { seq: body.seq, base: body.base, t: body.t, kind: body.kind, ack: body.ack ? flowText(body.ack) : null, bytes };
  v.frames.push([now, bytes, body.kind === 'full']);
  const stamp = meta.wall_us ? Number(meta.wall_us) / 1000 : null;
  if (stamp) v.stampLag.push([now, now - stamp]);
  if (dump) dump.write(`F\t${body.seq}\t${canon(next)}\n`);
  for (const s of pendingShots.splice(0)) {
    if (Number(body.seq) >= s.tick) saveShot(s);
    else pendingShots.push(s);
  }
  return true;
}

function onAction(body, meta) {
  const now = Date.now();
  const tick = Number(meta.tick);
  const line = flowText(body);
  const a = { tick, seq: body.seq ? Number(body.seq) : null, line, body, note: meta.note || null, delayMs: meta.delay_ms ? Number(meta.delay_ms) : null };
  if (a.note) v.note = a.note;
  if (a.delayMs !== null) v.agentDelay = a.delayMs;
  v.receipt = a;
  if (body.set || body.press || body.head) {
    v.action = { ...a, at: now };
    const put = (k, x) => {
      v.held[k] = flowText(x);
      v.changed[`action.${k}`] = now;
    };
    for (const [k, x] of Object.entries(body.set || {})) put(`set.${k}`, x);
    if (body.head) put('head', body.head);
    if (body.press) put('press', body.press);
  }
  if (a.seq !== null) v.delays.push([now, ((tick - a.seq) * 1000) / 360]);
  if (dump) dump.write(`A\t${tick}\t${line}\n`);
}

const pendingShots = [];
function saveShot(s) {
  if (!SHOTS) return;
  // (the note's file is a YAML string: quoted, with its backslashes escaped)
  const file = s.file.replace(/^"(.*)"$/, '$1').replace(/\\\\/g, '\\');
  const name = path.basename(file.replace(/\\/g, '/')).replace(/\.png$/, '');
  fs.writeFileSync(path.join(SHOTS, `${name}.json`), JSON.stringify({ ...view(), shot: s }));
  console.log(`state saved for ${name} (tick ${s.tick}, frame ${v.frame && v.frame.seq})`);
}

/** What the page draws. */
function view() {
  const now = Date.now();
  const win = (l, ms) => l.filter((x) => now - x[0] <= ms);
  v.frames = win(v.frames, 5000);
  v.delays = win(v.delays, 5000);
  v.stampLag = win(v.stampLag, 5000);
  const last1 = v.frames.filter((x) => now - x[0] <= 1000);
  const med = (l) => {
    if (!l.length) return null;
    const s = l.map((x) => x[1]).sort((a, b) => a - b);
    return s[Math.floor((s.length - 1) / 2)];
  };
  const lit = {};
  for (const [k, t] of Object.entries(v.changed)) if (now - t <= LIT_MS) lit[k] = now - t;
  return {
    connected: v.connected,
    why: v.why,
    brief: v.brief,
    state: v.state,
    frame: v.frame,
    layout: v.layout,
    lit,
    litMs: LIT_MS,
    action: v.action,
    receipt: v.receipt,
    held: v.held,
    note: v.note || null,
    agentDelay: v.agentDelay ?? null,
    stats: {
      fps: last1.length,
      bytesPerS: last1.reduce((a, x) => a + x[1], 0),
      fullPerS: last1.filter((x) => x[2]).length,
      delayMs: med(v.delays),
      stampLagMs: med(v.stampLag),
      folds: v.folds,
    },
    notes: v.notes,
  };
}

// ---------------------------------------------------------------- the feed
function attach(sock, how) {
  reset(`connected (${how})`);
  v.connected = true;
  console.log(`feed: ${how}`);
  sock.setNoDelay(true);
  if (RATE) sock.write(`rate_hz: ${RATE}\n...\n`);
  let buf = '';
  sock.setEncoding('utf8');
  sock.on('data', (chunk) => {
    buf += chunk;
    let i;
    while ((i = buf.indexOf('\n...\n')) >= 0 || buf.startsWith('...\n')) {
      const end = buf.startsWith('...\n') ? 0 : i + 1;
      const doc = buf.slice(0, end);
      buf = buf.slice(end + 4);
      if (!doc.trim()) continue;
      let d;
      try {
        d = classify(doc);
      } catch (e) {
        console.error(`unreadable document: ${e.message}`);
        continue;
      }
      if (d.kind === 'frame') {
        if (!onFrame(d.body, d.meta, doc.length)) sock.write('resync: true\n...\n');
        sock.write(`seq: ${d.body.seq}\n...\n`);
      } else if (d.kind === 'brief') {
        v.brief = d.body;
        v.state = null;
      } else if (d.kind === 'action') onAction(d.body, d.meta);
      else {
        v.notes[d.kind] = d.body;
        if (d.kind === 'shot') pendingShots.push({ tick: Number(d.body.tick), t: d.body.t, file: d.body.file });
      }
    }
  });
  const done = () => {
    if (v.connected) console.log('feed: closed');
    v.connected = false;
    v.why = 'the feed closed (the viewer keeps the last state)';
  };
  sock.on('close', done);
  sock.on('error', done);
}

if (!has('--serve-only')) {
  if (CONNECT) {
    const s = net.connect(CONNECT, '127.0.0.1', () => attach(s, `connected to 127.0.0.1:${CONNECT}`));
    s.on('close', () => {
      if (dump) dump.end();
      if (has('--exit-on-close')) setTimeout(() => process.exit(0), 200);
    });
  } else {
    let current = null;
    net
      .createServer((s) => {
        if (current) current.destroy();
        current = s;
        attach(s, `the program dialled in from ${s.remoteAddress}:${s.remotePort}`);
      })
      .listen(LISTEN, '127.0.0.1', () => console.log(`waiting for the program's feed on 127.0.0.1:${LISTEN}`));
  }
}

// ---------------------------------------------------------------- the page
const page = fs.readFileSync(path.join(here, 'page.html'), 'utf8');
http
  .createServer((req, res) => {
    const u = new URL(req.url, 'http://localhost');
    if (u.pathname === '/') {
      res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
      res.end(page);
    } else if (u.pathname === '/state') {
      res.writeHead(200, { 'content-type': 'application/json', 'cache-control': 'no-store' });
      res.end(JSON.stringify(view()));
    } else if (u.pathname === '/events') {
      res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store', connection: 'keep-alive' });
      const t = setInterval(() => res.write(`data: ${JSON.stringify(view())}\n\n`), 1000 / 30);
      req.on('close', () => clearInterval(t));
    } else if (u.pathname.startsWith('/shots/') && SHOTS) {
      const f = path.join(SHOTS, path.basename(u.pathname));
      if (fs.existsSync(f)) {
        res.writeHead(200, { 'content-type': 'application/json' });
        res.end(fs.readFileSync(f));
      } else {
        res.writeHead(404);
        res.end();
      }
    } else {
      res.writeHead(404);
      res.end();
    }
  })
  .listen(HTTP, '127.0.0.1', () => console.log(`the page: http://localhost:${HTTP}`));

// ---------------------------------------------------------------- the seat's bridge (WSL cannot reach Windows' loopback)
if (has('--seat-bridge')) {
  const AGENT = Number(val('--agent-port', 7360));
  const PROGRAM = Number(val('--program-port', 7362));
  let prog = null;
  let agent = null;
  const pair = () => {
    if (!prog || !agent) return;
    prog.pipe(agent);
    agent.pipe(prog);
    prog.resume();
    console.log('seat: the agent and the program are joined');
  };
  net
    .createServer((s) => {
      if (prog) {
        s.destroy();
        return;
      }
      prog = s;
      s.pause();
      s.setNoDelay(true);
      console.log('seat: the program dialled in');
      s.on('close', () => {
        prog = null;
        if (agent) agent.destroy();
      });
      s.on('error', () => {});
      pair();
    })
    .listen(PROGRAM, '127.0.0.1', () => console.log(`seat bridge: the program dials 127.0.0.1:${PROGRAM}`));
  net
    .createServer((s) => {
      if (agent) {
        s.end('# doc: refused\nwhy: the seat is taken\n...\n');
        return;
      }
      agent = s;
      s.setNoDelay(true);
      console.log('seat: an agent connected');
      s.on('close', () => {
        agent = null;
        if (prog) prog.destroy();
      });
      s.on('error', () => {});
      pair();
    })
    .listen(AGENT, '127.0.0.1', () => console.log(`seat bridge: the agent connects to 127.0.0.1:${AGENT}`));
}
