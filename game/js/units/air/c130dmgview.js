// C-130 damage, seen (ngc/look-damage), on the traced flight deck (c130cockpit.js, T.O. 1C-130B-1):
// - the overhead's fire emergency panel (fig. 1-10 item 7): its FIRE lights and T-handles are the deck's own, driven by
//   e.fire / e.firePulled, which c130damage.js writes; the handles discharge the model's bottles (the hosts' click).
// - the fuel control panel (item 6): a LOW PRESS light by each main tank's boost pump switch (1-4) - INFERRED place, the
//   T.O. panel has boost pump pressure lights there;
// - the overhead electrical panel (item 5): GEN OUT 1-4 lights - INFERRED place;
// - the main panel's ENG OIL LOW / PROP OIL LOW warning lights (fig. 1-11 items 17 / 20), the oil temperature, pressure and
//   quantity gauges of the engine stack and the copilot's hydraulic pressure gauges read the model (hooks in
//   c130cockpit.js);
// - everything without a traced home (hydraulic system states, manual reversion, jams, leaks, structure, the agent left)
//   on an ENGINEER'S STATUS board at the aft end of the overhead, where the engineer works: a GAME panel, labelled so.
// Visible damage on the aeroplane (sim/damagefx.js): a burning nacelle trails flame and black smoke, a damaged T56
// smoke, an oil leak thin smoke, holed wing tanks a fuel mist off the trailing edge, a leaking hydraulic system mist
// from the wheel well. Jammed flaps / gear / ramp show as they stopped (the model animates the sim's positions).
//   const V = buildC130DamageView(deck | null, fx);  V.update(D, S, dt, inside, root)   root: the aeroplane's group (a host
//   that builds a new aeroplane per mission passes its current one; the deck's lamps are built once)
import * as THREE from 'three';
import { C130M } from './c130model.js';
import { C130_PANEL } from './c130panel.js';
import { createDamageFx } from '../../sim/damagefx.js';

// a small lamp on a canvas of its own: legend, lit colour
function lampMesh(w, h, text, on) {
  const cv = document.createElement('canvas'); cv.width = 128; cv.height = Math.max(32, Math.round(128 * h / w));
  const tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace;
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ map: tex, toneMapped: false }));
  const draw = lit => { const c = cv.getContext('2d'), W = cv.width, H = cv.height; c.fillStyle = lit ? on : '#2a2418'; c.fillRect(0, 0, W, H); c.strokeStyle = '#000'; c.lineWidth = 4; c.strokeRect(0, 0, W, H);
    const L = text.split('|'); c.fillStyle = lit ? '#111' : '#6a6250'; c.font = 'bold ' + Math.round(H * (L.length > 1 ? 0.36 : 0.5)) + 'px Arial'; c.textAlign = 'center'; c.textBaseline = 'middle';
    L.forEach((t, i) => c.fillText(t, W / 2, H / 2 + (i - (L.length - 1) / 2) * H * 0.42)); tex.needsUpdate = true; };
  draw(false); m.userData.set = lit => { if (m.userData.lit !== lit) { m.userData.lit = lit; draw(lit); } };
  return m;
}

export function buildC130DamageView(deck, fx) {
  const OH = deck && typeof document !== 'undefined' ? deck.group.getObjectByName('overhead') : null;
  let ctx2 = null, tex = null, panel = null; const lowP = [], genOut = [];
  if (OH) {
    // on the overhead group: x = u (right), y = v (aft up the slope), z toward the crew
    const on = (m, u, v) => { m.position.set(u, v, 0.004); OH.add(m); return m; };   // (the deck's own overhead lamps: unrotated planes, +y aft)
    const FQ = C130_PANEL.overhead.items;
    for (let k = 0; k < 4; k++) { const it = FQ.find(i => i.id === 'fq' + (k + 2)); lowP.push(on(lampMesh(0.036, 0.016, 'LOW|PRESS', '#ffb020'), it.uv[0], 0.236)); }
    for (let k = 0; k < 4; k++) genOut.push(on(lampMesh(0.04, 0.02, 'GEN ' + (k + 1) + '|OUT', '#ffb020'), -0.40 + k * 0.075, 0.60));
    const cv = document.createElement('canvas'); cv.width = 512; cv.height = 112; ctx2 = cv.getContext('2d'); tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace;
    panel = on(new THREE.Mesh(new THREE.PlaneGeometry(0.40, 0.0875), new THREE.MeshBasicMaterial({ map: tex, toneMapped: false })), -0.24, 0.935); panel.name = 'feStatusBoard';
  }
  let key = null;
  function draw(D, S) {
    const c = ctx2, W = 512, H = 112; c.fillStyle = '#121314'; c.fillRect(0, 0, W, H);
    c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillStyle = '#9a9d98'; c.font = 'bold 11px Arial'; c.fillText("ENGINEER'S STATUS  (GAME PANEL)", W / 2, 8);
    const cell = (x, y, w, t, lit, col = '#ffb020') => { c.fillStyle = lit ? col : '#2a2418'; c.fillRect(x + 2, y + 2, w - 4, 22); c.fillStyle = lit ? '#111' : '#6a6250'; c.font = 'bold 11px Arial'; c.fillText(t, x + w / 2, y + 13); };
    const sysL = [['UTIL HYD'], ['BOOST HYD'], ['AUX HYD'], ['MAN REVERSION', '#ff5030'], ['FUEL LEAK L'], ['FUEL LEAK R'], ['FLAP JAM'], ['GEAR EMER'], ['RAMP JAM'], ['BATTERY ONLY'], ['STRUCT', '#ff5030']];
    sysL.forEach(([t, col], i) => cell((i % 6) * 85, 16 + Math.floor(i / 6) * 24, 85, t, D.lit.has(t), col));
    cell(425, 40, 85, 'PROP ' + [1, 2, 3, 4].filter(k => D.lit.has('PROP ' + k)).join(' '), [1, 2, 3, 4].some(k => D.lit.has('PROP ' + k)));
    cell(0, 64, 170, 'FIRE ' + [0, 1, 2, 3].filter(k => D.fire[k]).map(k => k + 1).join(' '), D.fire.some(f => f), '#ff3020');
    cell(170, 64, 170, `AGENT ${D.bottles} BOTTLE${D.bottles === 1 ? '' : 'S'}`, D.bottles < 2, '#e8e8e0');
    cell(340, 64, 170, D.leak > 0 ? 'LEAK ' + Math.round(D.leak * 2.20462 * 60) + ' LB/MIN' : 'NO LEAK', D.leak > 0);
    c.fillStyle = '#9a9d98'; c.font = '11px Arial'; c.fillText('OIL QTY ' + D.oilQ.map(q => Math.round(q * 12)).join(' / ') + ' GAL', W / 2, 100);
    tex.needsUpdate = true;
  }
  let V = null, root = null; const EX = C130M.ENG_X, EY = C130M.ENG_Y;
  return {
    panel, get fxv() { return V; },
    update(D, S, dt, inside, rootNow) {
      if (panel && inside) {
        const k = [...D.lit].join('|') + D.fire.join('') + D.bottles + Math.round(D.leak * 10) + D.oilQ.map(q => Math.round(q * 20)).join(''); if (k !== key) { key = k; draw(D, S); }
        for (let i = 0; i < 4; i++) { lowP[i].userData.set(D.lit.has('FUEL PRESS ' + (i + 1))); genOut[i].userData.set(D.lit.has('GEN OUT ' + (i + 1))); }
      }
      if (!fx || dt <= 0 || !rootNow) return;
      if (rootNow !== root) { root = rootNow; V = createDamageFx(fx, root, { scale: 1.4 }); }
      for (let k = 0; k < 4; k++) {
        const e = D.hp['eng' + (k + 1)];
        if (D.fire[k]) { V.emit('fire' + k, [EX[k], EY + 0.5, 1.2], 'fire', 1, dt, S.vel); V.emit('fs' + k, [EX[k], EY + 0.6, 2.4], 'smoke', 1, dt, S.vel); }
        else if (e < 0.6) V.emit('sm' + k, [EX[k], EY + 0.55, 1.8], S.eng[k].run ? 'smoke' : 'oil', (0.6 - e) * 1.6 + 0.15, dt, S.vel);
        else if (D.oilLeak[k] > 0 && D.oilQ[k] > 0 && S.eng[k].N > 0.2) V.emit('oil' + k, [EX[k], EY - 0.4, 1.6], 'oil', 0.5, dt, S.vel);
      }
      if (D.leakL > 0 && S.fuel > 0) V.emit('fl', [-8, 1.9, 2.6], 'fuel', Math.min(1, D.leakL / 2 + 0.3), dt, S.vel);
      if (D.leakR > 0 && S.fuel > 0) V.emit('fr', [8, 1.9, 2.6], 'fuel', Math.min(1, D.leakR / 2 + 0.3), dt, S.vel);
      if (D.hp.hydUtil < 0.6 && D.hydQ.util > 0.05) V.emit('hu', [-2.2, -2.3, 0.5], 'hyd', 0.6, dt, S.vel);
      if (D.hp.hydBoost < 0.6 && D.hydQ.boost > 0.05) V.emit('hb', [2.2, -2.3, 0.5], 'hyd', 0.6, dt, S.vel);
    },
  };
}
