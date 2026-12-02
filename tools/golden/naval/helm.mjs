#!/usr/bin/env node
// Golden traces for the SKY CARRIER's helm: game/js/helm.js (canTake, take, leave, toggleView, update: the
// telegraph, the wheel, the lift lever by keys or a throttle; status; camera: the bridge eye on the moving hull and
// the lagging outside view). Rust side: native/crates/ngc-naval/src/helm.rs, test tests/helm.rs.
//
//   node tools/golden/naval/helm.mjs
//
// A war stand-in ({ carrier }) with the carrier's unit (sky, p, speed, yaw, hp, parts.tower under its mesh), driven
// through random scripts: the controls (keyboard and a HOTAS throttle, stick values, undefined fields), the carrier
// moving and rolling, landing / grounding, being shot down; every lever, message and camera pose after each step.
import { writeGolden, report, useThree, game, sampler } from '../lib.mjs';
import './_support/canvas.mjs';
useThree();
const THREE = await import('three');
globalThis.performance ??= { now: () => 0 };
const { createHelm } = await game('helm.js');

const r = sampler(19800105);
const cases = [];
const skyS = S => ({ tel: S.tel, helmIn: S.helmIn, lift: S.lift, telV: S.telV, helmV: S.helmV, liftV: S.liftV, manual: !!S.manual, hold: S.hold, up: !!S.up });
for (let k = 0; k < 8; k++) {
  const mesh = new THREE.Group(), tower = new THREE.Group(); tower.position.set(10.5, 8, 6); mesh.add(tower);
  const u = { type: 'carrier', side: 1, p: new THREE.Vector3(r.range(-500, 500), r.range(0, 120), r.range(-500, 500)), yaw: r.range(-3, 3), speed: r.range(0, 12), hp: 600, hpMax: 600, sinking: undefined,
    path: [[1, 2]], goal: [1, 2], sky: { up: true, tel: 0, helmIn: 0, lift: 0, telV: r.range(-0.3, 1), helmV: r.range(-1, 1), liftV: r.range(-1, 1), manual: false, hold: 40, vy: 0 },
    parts: { tower, band: { visible: true } }, mesh, interior: k % 3 === 2 ? { wheel: new THREE.Group() } : undefined };
  const war = { carrier: u }, msgs = [];
  const gy = (x, z) => 20 * Math.sin(x * 0.01) * Math.cos(z * 0.013);
  const H = createHelm({ war, say: (t, d) => msgs.push([t, d]), groundY: gy });
  const steps = [];
  const pose = () => { mesh.position.set(u.p.x, u.p.y + r.range(-0.5, 0.5), u.p.z); mesh.rotation.set(r.range(-0.05, 0.05), u.yaw, r.range(-0.06, 0.06), 'YXZ'); };
  const unitS = () => ({ p: [u.p.x, u.p.y, u.p.z], yaw: u.yaw, speed: u.speed, sinking: u.sinking ?? null, path: u.path.map(p => [p[0], p[1]]), goal: u.goal ?? null, sky: u.sky ? skyS(u.sky) : null });
  const init = unitS();
  steps.push({ op: 'canTake', args: [true, true], out: H.canTake(true, true), unit: unitS() });
  for (let i = 0; i < 160; i++) {
    const p = r(); let op;
    msgs.length = 0;
    if (i === 0 || p < 0.03) { H.take(); op = { op: 'take' }; }
    else if (p < 0.05) { H.leave(); op = { op: 'leave' }; }
    else if (p < 0.08) { H.toggleView(); op = { op: 'toggleView' }; }
    else if (p < 0.1) { const a = [r() < 0.7, r() < 0.7]; op = { op: 'canTake', args: a, out: H.canTake(...a) }; }
    else if (p < 0.12) { u.sky.up = r() < 0.5; op = { op: 'setUp', up: u.sky.up }; }
    else if (p < 0.13) { u.sinking = 0; op = { op: 'sink' }; }
    else if (p < 0.4) {
      const dt = r.range(0.005, 0.2), head = r() < 0.5 ? { pitch: r.range(-0.5, 0.5), yaw: r.range(-1, 1) } : undefined;
      u.p.x += r.range(-3, 3); u.p.y = Math.max(0, u.p.y + r.range(-2, 2)); u.p.z += r.range(-3, 3); u.yaw += r.range(-0.05, 0.05); pose();
      if (!H.active) { op = { op: 'skipCam' }; }
      else {
        const camA = new THREE.PerspectiveCamera();
        H.camera(camA, dt, head);
        op = { op: 'camera', dt, head: head ? [head.pitch, head.yaw] : null, mesh: { p: [mesh.position.x, mesh.position.y, mesh.position.z], r: [mesh.rotation.x, mesh.rotation.y, mesh.rotation.z] }, interior: !!u.interior, cam: [camA.position.x, camA.position.y, camA.position.z], q: [camA.quaternion.x, camA.quaternion.y, camA.quaternion.z, camA.quaternion.w] };
      }
    } else {
      const dt = r.range(0.005, 0.2), kb = r() < 0.6;
      const ctl = { source: kb ? 'KEYBOARD' : 'HOTAS' };
      if (r() < 0.8) ctl.cx = r() < 0.2 ? 0 : r.range(-1, 1);
      if (r() < 0.8) ctl.cy = r() < 0.2 ? 0 : r.range(-1, 1);
      if (r() < 0.7) ctl.coll = r.range(0, 1);
      const keys = { up: r() < 0.3, down: r() < 0.3 };
      H.update(dt, ctl, keys);
      op = { op: 'update', dt, ctl: { cx: ctl.cx ?? null, cy: ctl.cy ?? null, coll: ctl.coll ?? null, kb }, keys };
      if (r() < 0.3) { u.sky.telV += r.range(-0.1, 0.1); u.sky.helmV += r.range(-0.1, 0.1); u.sky.liftV += r.range(-0.1, 0.1); op.levers = [u.sky.telV, u.sky.helmV, u.sky.liftV]; }
    }
    op.active = H.active; op.bridge = H.bridgeView; op.status = H.status(); op.msgs = msgs.slice(); op.unit = unitS();
    steps.push(op);
  }
  cases.push({ name: `helm-${k}`, input: { unit: init, interior: !!u.interior }, steps });
}
report(writeGolden('naval/helm.json', { module: 'helm.js', seed: 19800105, cases }));
