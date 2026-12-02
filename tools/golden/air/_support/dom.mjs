// A document whose canvases accept every drawing call and draw nothing, so the player layers' cockpits (jetcockpit.js,
// tomcatcockpit.js: canvas textures for the HUD and the gauges) can be built under Node. Nothing the simulation computes
// goes through it: the exporters drive the real layers, and the cockpits only draw. Import before the game modules.
const fn = () => P;
const P = new Proxy(fn, {
  get: (t, k) => (k === Symbol.toPrimitive ? () => 0 : k === 'width' || k === 'height' || k === 'length' ? 0 : P),
  set: () => true,
  apply: () => P,
});
const canvas = () => ({ width: 0, height: 0, style: {}, getContext: () => P, addEventListener() {}, toDataURL: () => '' });
globalThis.document = { createElement: () => canvas(), body: P, addEventListener() {} };
