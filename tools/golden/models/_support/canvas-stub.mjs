// The least of a DOM a model builder touches under Node: document.createElement('canvas') with a 2D context that
// draws nothing (hueymodel.js's "U.S. ARMY" / tail-number decals, the Huey cockpit's instrument faces). The textures
// themselves are the renderer's; the exporters only need the calls to succeed. Any context method is a no-op;
// getImageData returns a blank image (hueygeo.js glyphs: no markings), measureText a width, gradients / patterns an
// object that takes colour stops.
export function installCanvasStub() {
  if (globalThis.document) return;
  const noop = () => {};
  const special = {
    getImageData: (x, y, w, h) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
    createImageData: (w, h) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
    measureText: t => ({ width: String(t).length * 10 }),
    createLinearGradient: () => ({ addColorStop: noop }), createRadialGradient: () => ({ addColorStop: noop }),
    createPattern: () => ({}), getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }), isPointInPath: () => false,
  };
  const ctx = c => new Proxy({ canvas: c }, {
    get: (t, k) => (k in t ? t[k] : k in special ? special[k] : typeof k === 'string' ? noop : undefined),
    set: (t, k, v) => { t[k] = v; return true; },
  });
  globalThis.document = { createElement: () => { const c = { width: 300, height: 150, style: {} }; const x = ctx(c); c.getContext = () => x; return c; } };
}
