#!/usr/bin/env node
// The edge-case sheets' plan (native-briefs/edge1.md): reads native/tools/stress/<unit>.views and writes, per state, the
// program's view list for `--show-seq` (one run a state: the model is built once a run; its views cost a second each).
//
//   node views.mjs plan <unit> [set] [view]  -> one line a run: state \t pose \t seq file (Windows) \t views \t frames
//   node views.mjs list <unit>               -> the views: set, name, state, caption (for sheet.mjs)
//
// A .views file (lines; '#' starts a comment; `--` starts a view's caption):
//   unit <show name>             the `--show` unit (default: the file's name)
//   length <m>                   for distances written as `1.5L`
//   centre <x> <y> <z>           what orbits look at: model axes (x right, y up, nose along -z), y above the ground
//   fov <set> <deg>              the vertical fov of a set's views that do not give one (turn 30, move 30, close 50,
//                                lod / seat / ref 60: lod is the game's 60, a seat gives its own)
//   yaw <deg>                    `--show-yaw` (default 55.62: the nose to world -x on HOME ISLAND's pad)
//   state <name> <pose|-> [unit] a `--show-pose` (k=v,k=v) by name; [unit]: another `--show` unit for this state
//   <set> <view> <state> eye <az> <dist>              camera 1.7 m above the ground (az 0 = before the nose, 90 =
//                                                       her right side, 180 = behind), looking at the centre
//   <set> <view> <state> orbit <az> <el> <dist> [cx cy cz]   on a sphere about the centre (or about cx cy cz)
//   <set> <view> <state> g|m x y z tx ty tz [fov [near]]      a camera in the ground frame (g) or the model's frame (m)
//   <set> <view> - file <path>                              a picture from the repository (a reference), not taken
//   <set> <view> <state> w x y z tx ty tz [fov [near]]        a camera in world metres (the pad: (-1500, 9.00, 1530))
// The pictures: %USERPROFILE%\<NGC_DEST>\shots\<unit>--<set>--<view>.png.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const DEST = process.env.NGC_DEST || 'NGC-1980-edge';
const WIN = process.env.NGC_WINHOME || 'C:\\Users\\jayjay';
const LIN = process.env.NGC_LINHOME || '/mnt/c/Users/jayjay';

export function parse(unit) {
  const file = path.join(here, `${unit}.views`);
  const u = { name: unit, show: unit, length: 10, centre: [0, 1.5, 0], yaw: 55.62, states: new Map(), showOf: new Map(), views: [], fov: { turn: 30, move: 30, close: 50, ref: 60 } };
  for (const raw of fs.readFileSync(file, 'utf8').split('\n')) {
    const [body, caption = ''] = raw.replace(/#.*$/, '').split(/\s--\s?/);
    const w = body.trim().split(/\s+/).filter(Boolean);
    if (!w.length) continue;
    const num = (s) => (/L$/.test(s) ? parseFloat(s) * u.length : parseFloat(s));
    switch (w[0]) {
      case 'unit': u.show = w[1]; break;
      case 'length': u.length = +w[1]; break;
      case 'centre': u.centre = w.slice(1, 4).map(Number); break;
      case 'yaw': u.yaw = +w[1]; break;
      case 'fov': u.fov[w[1]] = +w[2]; break;
      case 'state': u.states.set(w[1], w[2] && w[2] !== '-' ? w[2] : ''); if (w[3]) u.showOf.set(w[1], w[3]); break;
      default: {
        const [set, view, state, kind, ...a] = w;
        if (kind === 'file') { u.views.push({ set, view, state, cam: ['file', a[0]], caption: caption.trim() }); break; }
        if (!u.states.has(state)) throw new Error(`${file}: view ${set}/${view}: no state ${state}`);
        const c = u.centre;
        let cam;
        if (kind === 'eye' || kind === 'orbit') {
          const az = (+a[0] * Math.PI) / 180;
          const el = kind === 'eye' ? 0 : (+a[1] * Math.PI) / 180;
          const d = num(kind === 'eye' ? a[1] : a[2]);
          const at = kind === 'orbit' && a.length >= 6 ? a.slice(3, 6).map(Number) : c;
          const x = at[0] + d * Math.sin(az) * Math.cos(el), z = at[2] - d * Math.cos(az) * Math.cos(el);
          const y = kind === 'eye' ? 1.7 : at[1] + d * Math.sin(el);
          cam = ['g', x, y, z, ...at, u.fov[set] ?? 60];
        } else if (kind === 'w') {
          cam = a.map(Number);
        } else if (kind === 'g' || kind === 'm') {
          cam = [kind, ...a.map(num)];
          if (cam.length === 7) cam.push(u.fov[set] ?? 60);
        } else throw new Error(`${file}: view ${set}/${view}: camera ${kind}?`);
        u.views.push({ set, view, state, cam, caption: caption.trim() });
      }
    }
  }
  return u;
}

const fmt = (v) => (typeof v === 'number' ? (Math.round(v * 1000) / 1000).toString() : v);

export const shotName = (u, v) => `${u.name}--${v.set}--${v.view}.png`;

function plan(unit, set, only) {
  const u = parse(unit);
  const views = u.views.filter((v) => v.cam[0] !== 'file' && (!set || set === 'all' || v.set === set) && (!only || v.view === only));
  // one run for all of them: one copy of the unit a state (`--show-pose p;q;...`), each view of its copy (`@i`);
  // EDGE_SPLIT=1: a run a state, as before (a run that would hold too many copies)
  const states = [...new Set(views.map((v) => v.state))];
  const groups = process.env.EDGE_SPLIT === '1' ? states.map((st) => [st]) : [states];
  fs.mkdirSync(path.join(LIN, DEST, 'seq'), { recursive: true });
  const hold = +(process.env.EDGE_HOLD || 75), start = +(process.env.EDGE_START || 200);
  for (const group of groups) {
    const vs = views.filter((v) => group.includes(v.state));
    const lines = [`hold ${hold}`, `start ${start}`];
    for (const v of vs) {
      const cam = v.cam[0] === 'w' ? v.cam.slice(1) : v.cam;
      lines.push(`${WIN}\\${DEST}\\shots\\${shotName(u, v)} @${group.indexOf(v.state)} ${cam.map(fmt).join(' ')}`);
    }
    const tag = `${u.name}--${set || 'all'}${group.length === 1 ? '--' + group[0] : ''}${only ? '--' + only : ''}`;
    fs.writeFileSync(path.join(LIN, DEST, 'seq', `${tag}.txt`), lines.join('\r\n') + '\r\n');
    // the run's own --shot comes after WARMUP (240 frames) + --frames: after the last view
    const frames = Math.max(60, start + vs.length * hold - 240 + 40);
    const pose = group.map((st) => u.states.get(st) || '-').join(';');
    const show = group.map((st) => u.showOf.get(st) || u.show).join(';');
    console.log([group.join('+'), pose, `${WIN}\\${DEST}\\seq\\${tag}.txt`, vs.length, frames, show, u.yaw, tag].join('\t'));
  }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [cmd, unit, set, view] = process.argv.slice(2);
  if (cmd === 'plan') plan(unit, set, view);
  else if (cmd === 'list') for (const v of parse(unit).views) console.log([v.set, v.view, v.state, v.caption].join('\t'));
  else console.error('node views.mjs plan|list <unit> [set] [view]');
}
