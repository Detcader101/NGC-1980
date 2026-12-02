// The naval builders paint decals and the deck on a canvas: under Node a do-nothing 2D context is enough for the
// geometry (as tools/catdeckbench.mjs / deckopsbench.mjs do). Import before the ship modules.
const ctx2 = new Proxy({}, { get: (t, k) => k in t ? t[k] : k === 'measureText' ? () => ({ width: 10 }) : /Gradient|Pattern/.test(k) ? () => ({ addColorStop() {} }) : /ImageData/.test(k) ? () => ({ data: new Uint8ClampedArray(4) }) : () => {}, set: (t, k, v) => (t[k] = v, true) });
globalThis.document ??= { createElement: () => ({ width: 0, height: 0, style: {}, getContext: () => ctx2 }) };
