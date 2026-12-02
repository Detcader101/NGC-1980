#!/usr/bin/env node
// Golden traces for the racing-wheel reader: game/js/units/wheeled/wheelinput.js (WHEEL_ID, parseAxes,
// createWheelInput().read). Rust side: native/crates/ngc-ground/src/wheeled/wheelinput.rs, test tests/wheelinput_golden.rs.
//
//   node tools/golden/ground/wheelinput.mjs
//
// WHEEL_ID on every wheel / stick / pad name the bench knows plus generated ones around each alternative of the pattern
// (word boundaries, case, the ferrari line rule); parseAxes on well-formed and broken overrides; and scripts of read()
// calls on fake pads (the reader keeps state: the learnt map, rest values, which pedals moved, the buttons' last
// state), replayed whole: no arithmetic beyond + - * / abs, so EXACT.
import { game, writeGolden, report, sampler } from '../lib.mjs';

const W = await game('units/wheeled/wheelinput.js');
const R = sampler(0x3ee1);
const cases = [];

// ------------------------------------------------------------------------------------------------ WHEEL_ID
const ids = ['G29 Driving Force Racing Wheel (Vendor: 046d Product: c24f)', 'Logitech G920 Driving Force Racing Wheel for Xbox One (Vendor: 046d Product: c262)',
  'Thrustmaster T150 Racing Wheel (Vendor: 044f Product: b677)', 'T.Flight Hotas 4 (Vendor: 044f Product: b67c)', 'T-Rudder (Vendor: 044f Product: b679)',
  'Xbox 360 Controller (XInput STANDARD GAMEPAD)', 'Logitech G923 Racing Wheel', 'Thrustmaster T300RS Racing wheel', 'Fanatec CSL Elite Wheel', 'MOZA R5 Base', 'Simucube 2 Pro',
  'Thrustmaster Ferrari 458 Spider', 'Ferrari F599 GTB', 'ferrari\n458', 'T-GT II', 'TGT', 'xT-GT', 'T-GTx', 'TMX Pro', 'aTMX', 'TMXb', 'T248', 'xt248', 'T2480', 'T300', 'T3000', 'at300',
  'T150', 'T1500', 'aT150', 'G27', 'G270', 'G29x', 'G29_', 'G29-', 'G920', 'G923', 'G9203', 'G903', 'G902', 'G930', 'CSL', 'CSLx', 'acsl dd', 'T500 RS', 'WHEEL', 'Racing', 'driving  force', '',
  'Generic USB Joystick', 'PXN V9 steering wheel', 'Ferrari 599XX', 'FERRARI 458 Italia', 'Ferrari 458'];
const al = 'abcdefgt0123456789 -_.xg29TGMXCSL';
for (let i = 0; i < 400; i++) { let s = ''; const n = R.int(1, 10); for (let k = 0; k < n; k++) s += al[R.int(0, al.length - 1)]; ids.push(s); }
cases.push({ name: 'WHEEL_ID', input: { ids }, output: { test: ids.map(s => W.WHEEL_ID.test(s)) } });

// ------------------------------------------------------------------------------------------------ parseAxes
const axs = ['0,!5,2', '0,5,2', '0,1,2,3', '0, 1 ,2 , 3', '0,1', '', '!0,!1,!2,!3', '-1,2,3', '0,x,2', '0,1,2,', '1e3,2,3', '+4,5,6', ' 7 , ! 8,9', '0x10,1,2', '3.7,2.2,1', '0,1,2,3,4',
  '00012,1,2', '!,1,2', ',,', '99999999999999999999999,1,2', '﻿1,2,3'];
cases.push({ name: 'parseAxes', input: { s: [...axs, null, 42] }, output: { map: [...axs, null, 42].map(s => W.parseAxes(s)) } });

// ------------------------------------------------------------------------------------------------ read() scripts
const pad = (uid, id, axes, nb = 16) => ({ uid, id, connected: true, mapping: '', axes: [...axes], buttons: Array.from({ length: nb }, () => ({ pressed: false, value: 0 })) });
const nan = x => typeof x === 'number' && Number.isNaN(x) ? null : Array.isArray(x) ? x.map(nan) : x && typeof x === 'object' ? Object.fromEntries(Object.entries(x).map(([k, v]) => [k, nan(v)])) : x;   // NaN on purpose: null
const padJ = p => p && { uid: p.uid, id: p.id, connected: p.connected, axes: nan([...p.axes]), buttons: p.buttons.map(b => b.pressed) };
const readJ = r => r && { ...r };
function script(name, store, fn) {
  const Wi = W.createWheelInput(store === undefined ? {} : { store: { get: k => { if (store === 'throw') throw new Error('x'); return store; } } });
  const reads = [];
  fn((pads) => { const r = Wi.read(pads); reads.push(nan({ pads: pads.map(padJ), out: readJ(r), map: Wi.map, rest: [...Wi.rest], moved: [...Wi.moved], prevB: [...Wi.prevB] })); return r; });
  cases.push({ name, input: { store: store === undefined ? null : store }, steps: reads });
}
script('g29', undefined, read => {   // the bench's G29: pedals at +1, a hat at 1.29 on axis 9, paddles
  const P = pad(1, 'G29 Driving Force Racing Wheel', [0, 1, 1, 1, 0, 0, 0, 0, 0, 1.2857]);
  read([null, P]); P.axes[0] = -0.5; P.axes[1] = -1; P.axes[2] = 0; read([P]);
  P.buttons[4].pressed = true; read([P]); read([P]); P.buttons[4].pressed = false; read([P]); P.buttons[5].pressed = true; P.buttons[0].pressed = true; read([P]);
});
script('g923-reversed', undefined, read => { const P = pad(2, 'Logitech G923 Racing Wheel', [0.02, -1, -1, -1]); read([P]); P.axes[1] = 1; read([P]); P.axes[2] = 0.5; read([P]); });
script('t300-zero', undefined, read => { const Q = pad(3, 'Thrustmaster T300RS Racing wheel', [0, 0, 0, 0]); read([Q]); Q.axes[1] = 0.6; read([Q]); Q.axes[1] = -1; read([Q]); });
script('override', '0,5,2', read => { const P = pad(4, 'Fanatec CSL Elite Wheel', [0.3, 0, 1, 0, 0, 1]); read([P]); P.axes[5] = -1; read([P]); });
script('override-inv', '!0,!1,2,3', read => { const P = pad(5, 'MOZA R9', [0.4, 0, 0, 0.3]); read([P]); P.axes[1] = 0.5; P.axes[3] = 1; read([P]); });
script('store-throws', 'throw', read => { const P = pad(6, 'G27 Racing Wheel', [0, 1, 1]); read([P]); P.axes[2] = -1; read([P]); });
script('xbox', undefined, read => { read([pad(7, 'Xbox 360 Controller (XInput STANDARD GAMEPAD)', [0, 0, 0, 0])]); read([]); });
script('swap-pads', undefined, read => {   // a different pad object, the same id; a disconnected wheel; a one-axis device
  const A = pad(8, 'G29 Driving Force Racing Wheel', [0, 1, 1, 1]), B = pad(9, 'G29 Driving Force Racing Wheel', [0.5, -1, 1, 1]);
  read([A]); A.axes[1] = 0; read([A]); read([B]); B.connected = false; read([B, A]); read([pad(10, 'Racing wheel', [0])]);
  const C = pad(11, 'T150 Racing Wheel', [NaN, 1, 1], 30); read([C]); C.buttons[25].pressed = true; C.buttons[7].pressed = true; read([C]);
});
for (let s = 0; s < 6; s++) {   // random wheels and inputs
  script(`random-${s}`, R() < 0.3 ? `${R.int(0, 3)},${R() < 0.5 ? '!' : ''}${R.int(0, 6)},${R.int(0, 6)}` : undefined, read => {
    const P = pad(100 + s, R.pick(['G29 Driving Force Racing Wheel', 'Thrustmaster TMX', 'Fanatec CSL']), Array.from({ length: R.int(3, 8) }, () => R.pick([1, -1, 0, 1.2857, R.range(-1, 1)])), R.int(0, 20));
    for (let k = 0; k < 25; k++) {
      for (let a = 0; a < P.axes.length; a++) if (R() < 0.3) P.axes[a] = R.range(-1.1, 1.1);
      for (const b of P.buttons) if (R() < 0.2) b.pressed = !b.pressed;
      read(R() < 0.1 ? [] : [P]);
    }
  });
}
report(writeGolden('ground/wheelinput.json', { module: 'game/js/units/wheeled/wheelinput.js', seed: 0x3ee1, cases }));
