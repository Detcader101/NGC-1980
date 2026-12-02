// CH-46E damage, seen (ngc/look-damage): FIRE 1 / FIRE 2 warning lamps beside each MASTER CAUTION on the glare shield
// (the engine fire warning; INFERRED place - ch46cockpit.js is a layout from photos, not a traced panel), and the
// visible damage at the parts (sim/damagefx.js): a burning T58 trails flame and black smoke from its nacelle on the aft
// pylon, a damaged one smoke from the exhaust, a transmission running out of oil smoke at its pylon, holed sponson
// cells a fuel mist, a holed hydraulic system mist along the cabin roof.
//   const V = buildCH46DamageView(ck, model, fx);  V.update(P, dt, vel)   ck: buildCH46Cockpit()'s result
import * as THREE from 'three';
import { createDamageFx } from '../../../sim/damagefx.js';

function lampMesh(w, h, text, on) {
  const cv = document.createElement('canvas'); cv.width = 128; cv.height = Math.round(128 * h / w);
  const tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace;
  const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ map: tex, toneMapped: false }));
  const draw = lit => { const c = cv.getContext('2d'), W = cv.width, H = cv.height; c.fillStyle = lit ? on : '#3a0e08'; c.fillRect(0, 0, W, H); c.strokeStyle = '#000'; c.lineWidth = 4; c.strokeRect(0, 0, W, H);
    c.fillStyle = lit ? '#fff' : '#6a4a40'; c.font = 'bold ' + Math.round(H * 0.5) + 'px Arial'; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(text, W / 2, H / 2); tex.needsUpdate = true; };
  draw(false); m.userData.set = lit => { if (m.userData.lit !== lit) { m.userData.lit = lit; draw(lit); } };
  return m;
}

export function buildCH46DamageView(ck, model, fx) {
  const lamps = [];
  if (ck && typeof document !== 'undefined') {
    // the instrument panel's frame (ch46cockpit.js: P at (0, -0.27, -6.2), tilted -0.3; master caution at x +-0.86, y 0.2)
    const P = new THREE.Group(); P.name = 'ch46DmgLamps'; P.position.set(0, -0.27, -6.2); P.rotation.x = -0.3; ck.group.add(P);
    for (const side of [1, -1]) for (let k = 0; k < 2; k++) { const m = lampMesh(0.04, 0.022, 'FIRE ' + (k + 1), '#ff2a14'); m.position.set(side * 0.86 + (k ? 0.022 : -0.022), 0.245, 0.005); P.add(m); lamps.push({ m, k }); }
  }
  const V = createDamageFx(fx, model.group, { scale: 1.1 });
  const NAC = [[-0.80, 1.25, 3.9], [0.80, 1.25, 3.9]], EXH = [[-0.80, 1.2, 4.9], [0.80, 1.2, 4.9]];
  return {
    lamps, fxv: V,
    update(P, dt, vel) {
      const D = P.dmg, h = P.hp;
      for (const L of lamps) L.m.userData.set(!!D.fire[L.k] && P.sys.volts > 18);
      if (!fx || dt <= 0) return;
      for (let k = 0; k < 2; k++) {
        const e = h[k ? 'eng2' : 'eng1'];
        if (D.fire[k]) { V.emit('f' + k, NAC[k], 'fire', 1, dt, vel); V.emit('fs' + k, EXH[k], 'smoke', 1, dt, vel); }
        else if (e < 0.6) V.emit('s' + k, EXH[k], P.S.eng[k].lit ? 'smoke' : 'oil', (0.6 - e) * 1.6 + 0.15, dt, vel);
      }
      if (h.fxmsn < 0.35 && P.S.rpm > 0.3) V.emit('xf', [0, 1.6, -5.1], 'oil', 0.7, dt, vel);
      if (h.axmsn < 0.35 && P.S.rpm > 0.3) V.emit('xa', [0, 2.1, 5.0], 'oil', 0.7, dt, vel);
      if (h.fuel < 0.75 && P.fuel > 0) { V.emit('fl', [-1.45, -0.9, 1.6], 'fuel', 0.6, dt, vel); V.emit('fr', [1.45, -0.9, 1.6], 'fuel', 0.6, dt, vel); }
      if ((h.hyd < 0.3 || (h.hyd2 ?? 1) < 0.3) && P.S.rpm > 0.3) V.emit('hy', [0, 1.7, 0], 'hyd', 0.5, dt, vel);
    },
  };
}
