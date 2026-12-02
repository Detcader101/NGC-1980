// SR-71A damage, seen (ngc/look-damage): the cockpit lamps sr71damage.js lights, and the visible damage on the model.
//   const V = buildSR71DamageView(cockpit, model, fx)   cockpit: buildSR71Cockpit()'s result, model: buildSR71Model()'s
//   V.update(D, A, dt, inside)                          D: createSR71Damage(), A: the sim
// Lamps on the traced centre panel (fig. 1-12, figure px as the panel trace): the FIRE WARNING lights under the
// tachometers (28), the FUEL DERICH light (30), MASTER CAUTION (amber) and MASTER WARNING (red) over the existing
// caption (21). The annunciator panel (25 captions, sr71damage.js SR71_ANNUNC) sits under the right instrument side
// panel - its place in the real cockpit is not in the figures this pass had (UNVERIFIED placement).
// Visible damage (sim/damagefx.js): a burning J58 trails flame and black smoke from its nacelle, a damaged one smoke
// from the nozzle, holed tanks a white JP-7 vapour streak from the tail cone and the wing roots, a leaking hydraulic
// system a mist under its nacelle; a jammed gear hangs where it stopped (the model animates A.gear).
import * as THREE from 'three';
import { canvasTex, txt } from './gaugekit.js';
import { PANEL } from './sr71cockpit.js';
import { SR71M } from './sr71model.js';
import { SR71_ANNUNC } from './sr71damage.js';
import { createDamageFx } from '../../sim/damagefx.js';
import { toY, toZ } from './sr71geo.js';

const p2m = ([px, py]) => [(px - PANEL.centre[0]) / PANEL.pxPerM, -(py - PANEL.centre[1]) / PANEL.pxPerM];
const AMBER = 0xffb43a, RED = 0xff3a2a, OFF = 0x2a2410, OFFR = 0x2a1010;

export function buildSR71DamageView(cockpit, model, fx) {
  const pp = cockpit.panel, lamps = [];
  // a caption lamp on the centre panel: legend, figure px centre, size (px), lit colour
  const lamp = (legend, c, w, hgt, col, z = 0.0025) => {
    const t = canvasTex(128, 64); t.ctx.fillStyle = '#ffffff'; t.ctx.fillRect(0, 0, 128, 64); t.ctx.strokeStyle = '#555'; t.ctx.lineWidth = 4; t.ctx.strokeRect(2, 2, 124, 60); txt(t.ctx, legend.split('|')[0], 64, legend.includes('|') ? 20 : 32, '#111', 17); if (legend.includes('|')) txt(t.ctx, legend.split('|')[1], 64, 44, '#111', 17); t.tex.needsUpdate = true;
    const m = new THREE.MeshBasicMaterial({ map: t.tex, color: col === RED ? OFFR : OFF, toneMapped: false });
    const [x, y] = p2m(c), me = new THREE.Mesh(new THREE.PlaneGeometry(w / PANEL.pxPerM, hgt / PANEL.pxPerM), m); me.position.set(x, y, z); me.name = 'dmgLamp_' + legend.replace(/\W+/g, ''); pp.add(me);
    const L = { m, col, on: false }; lamps.push(L); return L;
  };
  const fireL = lamp('L|FIRE', [1656, 1153], 110, 56, RED), fireR = lamp('R|FIRE', [1824, 1153], 110, 56, RED);
  const derich = lamp('FUEL|DERICH', [1577, 1336], 70, 44, AMBER);
  const mCaut = lamp('MASTER|CAUTION', [1335, 601], 170, 34, AMBER, 0.003), mWarn = lamp('MASTER|WARNING', [1335, 639], 170, 34, RED, 0.003);
  // the annunciator: 5 x 5 captions on one canvas, redrawn when a caption changes
  const AC = canvasTex(640, 300), ann = new THREE.MeshBasicMaterial({ map: AC.tex, toneMapped: false });
  const ag = new THREE.Group(); ag.name = 'sr71Annunciator'; ag.position.set(0.302, 0.211, -0.002); ag.rotation.y = -0.78; pp.add(ag);
  const am = new THREE.Mesh(new THREE.PlaneGeometry(0.15, 0.0703), ann); am.position.set(0.105, -0.425, 0.006); am.name = 'annunciatorFace'; ag.add(am);
  const bez = new THREE.Mesh(new THREE.BoxGeometry(0.16, 0.08, 0.008), new THREE.MeshLambertMaterial({ color: 0x141517 })); bez.position.set(0.105, -0.425, 0.002); bez.name = 'annunciatorCase'; ag.add(bez);
  let annKey = null;
  function drawAnn(D) {
    const c = AC.ctx, W = 640, H = 300, cw = W / 5, ch = H / 5; c.fillStyle = '#0b0b0c'; c.fillRect(0, 0, W, H);
    SR71_ANNUNC.forEach(([lg, lvl], i) => {
      const x = (i % 5) * cw, y = Math.floor(i / 5) * ch, on = D.lit.has(lg);
      c.fillStyle = on ? (lvl === 2 ? '#ff4a32' : '#ffbe48') : '#1d1b16'; c.fillRect(x + 4, y + 4, cw - 8, ch - 8);
      const parts = lg.length > 9 ? [lg.slice(0, lg.lastIndexOf(' ', 9) > 0 ? lg.lastIndexOf(' ', 9) : 9), lg.slice((lg.lastIndexOf(' ', 9) > 0 ? lg.lastIndexOf(' ', 9) : 9)).trim()] : [lg];
      parts.forEach((p, j) => txt(c, p, x + cw / 2, y + ch / 2 + (parts.length > 1 ? (j - 0.5) * 22 : 0), on ? '#1a1206' : '#5d574a', 20));
    });
    AC.tex.needsUpdate = true;
  }
  // visible damage on the aircraft
  const V = createDamageFx(fx, model.group, { scale: 1.6 });
  const nac = SR71M.NAC, ex = SR71M.EXIT_Z;
  const P = {
    nozzle: [[-nac[0], nac[1], ex + 0.4], [nac[0], nac[1], ex + 0.4]],
    nacelle: [[-nac[0], nac[1] + 0.3, toZ(26)], [nac[0], nac[1] + 0.3, toZ(26)]],
    hyd: [[-nac[0], nac[1] - 0.8, toZ(24)], [nac[0], nac[1] - 0.8, toZ(24)]],
    fuel: [[0, toY(2.1), toZ(32.2)], [-2.6, toY(1.7), toZ(27)], [2.6, toY(1.7), toZ(27)]],
  };
  return {
    lamps, annunciator: am, fxv: V,
    update(D, A, dt, inside) {
      const set = (L, on) => { if (L.on === on) return; L.on = on; L.m.color.setHex(on ? L.col : L.col === RED ? OFFR : OFF); };
      set(fireL, !!D.fire[0]); set(fireR, !!D.fire[1]); set(derich, D.derich[0] || D.derich[1]); set(mCaut, D.caution); set(mWarn, D.warning);
      if (inside) { const key = [...D.lit].join('|'); if (key !== annKey) { annKey = key; drawAnn(D); } }
      if (!fx || dt <= 0) return;
      const h = D.hp;
      for (let k = 0; k < 2; k++) {
        const e = h[k ? 'engR' : 'engL'];
        if (D.fire[k]) { V.emit('fire' + k, P.nacelle[k], 'fire', 1, dt, A.vel); V.emit('fireS' + k, P.nozzle[k], 'smoke', 1, dt, A.vel); }
        else if (e < 0.6) V.emit('smoke' + k, P.nozzle[k], A.eng[k].run ? 'smoke' : 'oil', (0.6 - e) * 1.8, dt, A.vel);
        const hq = D.hydQ[k ? 'B' : 'A'] + D.hydQ[k ? 'R' : 'L'];
        if ((h[k ? 'hydB' : 'hydA'] < 0.6 || h[k ? 'hydR' : 'hydL'] < 0.6) && hq > 0.1) V.emit('hyd' + k, P.hyd[k], 'hyd', 0.6, dt, A.vel);
      }
      if (D.leak > 0 && A.fuel > 0) for (let i = 0; i < 3; i++) V.emit('fuel' + i, P.fuel[i], 'fuel', Math.min(1, D.leak / 4 + 0.3), dt, A.vel);
    },
  };
}
