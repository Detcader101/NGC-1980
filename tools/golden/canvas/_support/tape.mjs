// A 2D canvas for Node that records what is drawn on it: the JS side of native/crates/ngc-canvas.
//
// The game draws its instrument faces, lettering, markings and decals with CanvasRenderingContext2D. Pixels cannot be
// compared between a browser and the native build; the calls can. This canvas keeps every call and property set, in
// order, in the form ngc_canvas::Tape::to_json writes:
//   { width, height, ops: [ [name, ...arguments], ... ] }
//   - a property set is [property, value]:              ['fillStyle', '#fff'], ['lineWidth', 2]
//   - a gradient as a style is { gradient: index }:     ['fillStyle', { gradient: 0 }]   (index in creation order)
//   - gradient.addColorStop(o, c) is                    ['addColorStop', index, o, c]
//   - arc / ellipse always carry the counterclockwise flag (false when the JS left it out)
//   - drawImage(canvas, ...) names its source by size and length: ['drawImage', { width, height, ops: n }, ...numbers]
//   - putImageData(d, x, y) is                          ['putImageData', { width, height, sha256 }, x, y]
//   - a number JSON cannot carry (NaN, an infinity) is null
// measureText is not recorded (it draws nothing) and answers 10 px per UTF-16 code unit whatever the font
// (ngc_canvas::stub_measure). State read back (ctx.lineWidth) is what was last set, restored by restore().
//
//   import { installCanvasTape, tapeOf, newCanvas } from '../canvas/_support/tape.mjs';
//   installCanvasTape();                      // document.createElement('canvas') now gives recording canvases
//   const c = document.createElement('canvas'); c.width = 128; c.height = 128; draw(c.getContext('2d'));
//   tapeOf(c)                                 // -> { width, height, ops }
import crypto from 'node:crypto';

const DEFAULTS = {
  fillStyle: '#000000', strokeStyle: '#000000', lineWidth: 1, lineCap: 'butt', lineJoin: 'miter', miterLimit: 10,
  lineDashOffset: 0, font: '10px sans-serif', textAlign: 'start', textBaseline: 'alphabetic', globalAlpha: 1,
  globalCompositeOperation: 'source-over', shadowBlur: 0, shadowColor: 'rgba(0, 0, 0, 0)', imageSmoothingEnabled: true,
  filter: 'none',
};
const num = v => (typeof v === 'number' && !Number.isFinite(v) ? null : v);
const TAPE = Symbol('tape');

/** A recording canvas (no `document` needed). */
export function newCanvas(width = 300, height = 150) {
  let w = width, h = height, state = { ...DEFAULTS, dash: [] }, grads = 0;
  const ops = [], stack = [];
  // setting a canvas's size clears it and resets its state, as in a browser
  const reset = () => { ops.length = 0; stack.length = 0; state = { ...DEFAULTS, dash: [] }; grads = 0; };
  const canvas = {
    style: {},
    get width() { return w; }, set width(v) { w = v; reset(); },
    get height() { return h; }, set height(v) { h = v; reset(); },
    getContext: () => ctx,
    [TAPE]: () => ({ width: w, height: h, ops: ops.map(o => o.slice()) }),
  };
  const gradient = (name, args) => {
    ops.push([name, ...args.map(num)]);
    const id = grads++;
    return { [TAPE]: id, addColorStop: (o, c) => { ops.push(['addColorStop', id, num(o), String(c)]); } };
  };
  const source = s => {
    if (s && s[TAPE]) { const t = s[TAPE](); return { width: t.width, height: t.height, ops: t.ops.length }; }
    throw new Error('canvas tape: drawImage from something that is not a recording canvas (teach tape.mjs about it)');
  };
  const methods = {
    save() { stack.push({ ...state, dash: state.dash.slice() }); ops.push(['save']); },
    restore() { const s = stack.pop(); if (s) state = s; ops.push(['restore']); },
    arc(x, y, r, a0, a1, ccw = false) { ops.push(['arc', num(x), num(y), num(r), num(a0), num(a1), !!ccw]); },
    ellipse(x, y, rx, ry, rot, a0, a1, ccw = false) { ops.push(['ellipse', num(x), num(y), num(rx), num(ry), num(rot), num(a0), num(a1), !!ccw]); },
    fillText(t, x, y, mw) { ops.push(mw === undefined ? ['fillText', String(t), num(x), num(y)] : ['fillText', String(t), num(x), num(y), num(mw)]); },
    strokeText(t, x, y, mw) { ops.push(mw === undefined ? ['strokeText', String(t), num(x), num(y)] : ['strokeText', String(t), num(x), num(y), num(mw)]); },
    setLineDash(d) { state.dash = Array.from(d); ops.push(['setLineDash', Array.from(d, num)]); },
    getLineDash: () => state.dash.slice(),
    createLinearGradient: (...a) => gradient('createLinearGradient', a),
    createRadialGradient: (...a) => gradient('createRadialGradient', a),
    drawImage(s, ...a) { ops.push(['drawImage', source(s), ...a.map(num)]); },
    putImageData(d, x, y) { ops.push(['putImageData', { width: d.width, height: d.height, sha256: crypto.createHash('sha256').update(d.data).digest('hex') }, num(x), num(y)]); },
    createImageData: (cw, ch) => ({ data: new Uint8ClampedArray(cw * ch * 4), width: cw, height: ch }),
    // nothing is rasterised: a read gives a blank image (code that samples its own drawing needs the real thing)
    getImageData: (x, y, cw, ch) => ({ data: new Uint8ClampedArray(cw * ch * 4), width: cw, height: ch }),
    measureText: t => ({ width: String(t).length * 10 }),
    getTransform: () => { throw new Error('canvas tape: getTransform is not recorded'); },
    isPointInPath: () => { throw new Error('canvas tape: isPointInPath needs a rasteriser'); },
  };
  // every other method is recorded as called (fill / clip take no argument in the game: a fill rule would show up
  // here as an argument the Rust side does not have, and the golden test would say so)
  const PLAIN = new Set(['translate', 'rotate', 'scale', 'setTransform', 'beginPath', 'closePath', 'moveTo', 'lineTo', 'rect',
    'roundRect', 'quadraticCurveTo', 'bezierCurveTo', 'fill', 'stroke', 'clip', 'fillRect', 'strokeRect', 'clearRect']);
  const ctx = new Proxy({}, {
    get(_, k) {
      if (k === 'canvas') return canvas;
      if (k in methods) return methods[k];
      if (k in DEFAULTS) return state[k];
      if (PLAIN.has(k)) return (...a) => { ops.push([k, ...a.map(num)]); };
      if (typeof k === 'symbol') return undefined;
      throw new Error(`canvas tape: ctx.${k} is not recorded (add it to tape.mjs and to ngc_canvas::Op)`);
    },
    set(_, k, v) {
      if (!(k in DEFAULTS)) throw new Error(`canvas tape: ctx.${String(k)} = ... is not recorded (add it to tape.mjs and to ngc_canvas::Op)`);
      state[k] = v;
      ops.push([k, v && v[TAPE] !== undefined ? { gradient: v[TAPE] } : typeof v === 'number' ? num(v) : typeof v === 'boolean' ? v : String(v)]);
      return true;
    },
  });
  return canvas;
}

/** What was drawn on a recording canvas so far: { width, height, ops }. */
export function tapeOf(canvas) {
  if (!canvas || !canvas[TAPE]) throw new Error('tapeOf: not a recording canvas');
  return canvas[TAPE]();
}

/** Make document.createElement('canvas') give recording canvases (replaces a canvas stub if one is installed). */
export function installCanvasTape() {
  const made = [];
  globalThis.document = { createElement: () => { const c = newCanvas(); made.push(c); return c; } };
  return made;   // every canvas created since, in order
}
