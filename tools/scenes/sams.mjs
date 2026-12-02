// (ngc/look-sams) The SA-2 battery in dev/defence.html: models, then one engagement against a player drone, stage by
// stage (search -> lock -> launch -> boost -> staging -> sustain / guidance -> burst or miss -> reload), shot from the
// ground by a launcher and from the target. Stepped with __D.run (fixed 1/30 s steps).
//   SAM_PART=models|fight node snap.mjs scenes/sams.mjs
const PART = process.env.SAM_PART || 'all';
const U = 'dev/defence.html?unit=sa2&hill=0&ui=0&panel=0';
export default async function (h) {
  if (PART === 'all' || PART === 'models') {
    await h.goto(`${U}&mode=view&drones=0`);
    await h.waitFor('window.__D && __D.unit', 20000);
    await h.eval(`(__D.pause(), __D.unit.mesh.rotation.y = 0, 1)`);
    // cost of one battery: meshes (draw calls) and triangles
    await h.eval(`(() => { let m = 0, t = 0; __D.unit.mesh.traverse(o => { if (o.isMesh && o.visible) { m++; t += (o.geometry.index ? o.geometry.index.count : o.geometry.attributes.position.count) / 3; } }); window.__cost = { meshes: m, tris: Math.round(t) }; return window.__cost; })()`);
    const V = (p, t) => `__D.view({x:${p[0]},y:${p[1]},z:${p[2]}},{x:${t[0]},y:${t[1]},z:${t[2]}})`;
    const shots = {
      overview: [[60, 45, 70], [0, 0, 0]],
      fansong: [[9, 6, -12], [0, 4.5, 0]],
      fansong_side: [[-13, 4, 2], [0, 4.5, 0]],
      launcher: [[6, 4, 16], [15, 3, 26]],
      launcher_side: [[30, 3, 22], [15, 3, 26]],
      missile: [[19, 4, 22], [12, 4.5, 31]],
      spoonrest: [[-4, 6, 2], [-15, 5, 13]],
      loader: [[16, 3, 18], [6, 1.5, 13]],
    };
    for (const [n, [p, t]] of Object.entries(shots)) { await h.eval(V(p, t)); await h.wait(400); await h.shot('sa2-' + n); }
  }
  if (PART === 'all' || PART === 'fight') {
    await h.goto(`${U}&mode=fight&drones=1&player=1`);
    await h.waitFor('window.__D && __D.unit', 20000);
    // the target: a jet-sized player drone circling at 1.4 km, 420 m up
    await h.eval(`(() => { __D.pause(); const d = __D.drones[0]; Object.assign(d, { R: 1400, alt: 420, spd: 170, ph: 0.3 }); window.__P = () => d.p; return 1; })()`);
    const st = `(() => { const D = __D.unit.def, ud = __D.unit.mesh.userData; return { mode: D.mode, lock: +D.lockT.toFixed(2), los: D.los, d: Math.round(D.d), msl: __D.def.missiles.length, ph: __D.def.missiles[0] && __D.def.missiles[0].vis ? __D.def.missiles[0].vis.phase : '-', rails: ud.launchers.map(L => L.state[0]).join(''), loader: ud.loader.state, rwr: __D.RWR.threats.map(t => t.kind + (t.locked ? '!' : '')).join(','), launch: __D.RWR.launch, hurt: +__D.S.playerHurt.toFixed(2) }; })()`;
    // 1. search: SPOON REST turning; the drone painted (S strobe)
    await h.eval(`(__D.run(0.7), ${st})`);
    await h.eval(`__D.view({x:-30,y:3,z:40},{x:0,y:6,z:0})`); await h.wait(300); await h.shot('fight-1-search');
    // 2. track -> lock: the FAN SONG slews onto the target, the ready rails start slewing to the intercept
    await h.eval(`(() => { for (let i = 0; i < 600; i++) { __D.run(1 / 30); const D = __D.unit.def; if (D.lockT > D.T.lock * 0.8) break; } return ${st}; })()`);
    await h.eval(`(() => { const p = __P(); __D.view({x:-12,y:3.5,z:-14}, {x:p.x*0.02,y:6,z:p.z*0.02}); return 1; })()`); await h.wait(300); await h.shot('fight-2-lock');
    await h.expect(`__D.unit.def.lockT > 1`);
    // 3. launch: the moment the first round leaves the rail
    await h.eval(`(() => { for (let i = 0; i < 900; i++) { __D.run(1 / 30); if (__D.def.missiles.length) break; } __D.run(0.25); return ${st}; })()`);
    await h.expect(`__D.def.missiles.length > 0`);
    await h.eval(`(() => { const m = __D.def.missiles[0]; __D.view({x:m.p.x - m.dir.x*30 + 25, y: Math.max(4, m.p.y - 8), z:m.p.z - m.dir.z*30 + 25}, m.p); return 1; })()`); await h.wait(300); await h.shot('fight-3-launch');
    await h.eval(`(() => { const L = __D.unit.mesh.userData.launchers.find(L => L.state === 'fired'); const p = L.root.getWorldPosition(new __D.THREE.Vector3()); __D.view({x:p.x+18,y:p.y+5,z:p.z+12}, {x:p.x,y:p.y+4,z:p.z}); return 1; })()`); await h.wait(300); await h.shot('fight-3b-rail-after');
    // 4. boost: flame and the white booster smoke
    await h.eval(`(__D.run(1.4), ${st})`);
    await h.eval(`(() => { const m = __D.def.missiles[0]; __D.view({x:m.p.x + 40, y: m.p.y - 10, z:m.p.z + 40}, m.p); return 1; })()`); await h.wait(300); await h.shot('fight-4-boost');
    // 5. staging: the booster drops away, the sustainer lights
    await h.eval(`(() => { for (let i = 0; i < 200; i++) { __D.run(1 / 30); const m = __D.def.missiles[0]; if (!m || m.vis.phase !== 'boost') break; } __D.run(0.6); return ${st}; })()`);
    await h.eval(`(() => { const m = __D.def.missiles[0]; if (!m) return 0; const b = m.vis.dropPos() || m.p, c = { x: (m.p.x + b.x) / 2, y: (m.p.y + b.y) / 2, z: (m.p.z + b.z) / 2 }, d = m.p.distanceTo(b); __D.view({x: c.x - m.dir.z * (d * 1.2 + 40), y: c.y + 5, z: c.z + m.dir.x * (d * 1.2 + 40)}, c); return { gap: Math.round(d) }; })()`); await h.wait(300); await h.shot('fight-5-staging');
    // 6. the target's view: the missile coming up at it, the trail bending with the guidance; flares do nothing (radar)
    await h.eval(`(() => { __D.flares(4); for (let i = 0; i < 300; i++) { __D.run(1 / 30); const m = __D.def.missiles[0]; if (!m || m.p.distanceTo(__P()) < 350) break; } const m = __D.def.missiles[0], p = __P(); if (!m) return ${st}; __D.view({x:p.x + (p.x - m.p.x) * 0.03, y:p.y + 6, z:p.z + (p.z - m.p.z) * 0.03}, m.p); return ${st}; })()`); await h.wait(300); await h.shot('fight-6-target-view');
    await h.expect(`__D.def.missiles.length === 0 || __D.def.missiles.every(m => !m.decoy)`);
    // 7. end: burst near the target (or a miss and self-destruct)
    await h.eval(`(() => { let last = null; for (let i = 0; i < 900; i++) { const m = __D.def.missiles[0]; if (m) last = m.p.clone(); __D.run(1 / 30); if (!__D.def.missiles.length) break; } window.__burst = last; __D.run(0.15); return ${st}; })()`);
    await h.eval(`(() => { const b = window.__burst; if (!b) return 0; __D.view({x:b.x + 160, y:b.y - 40, z:b.z + 160}, b); return 1; })()`); await h.wait(300); await h.shot('fight-7-burst');
    // 8. reload: the PR-11 drives to the empty rail and slides a round on
    await h.eval(`(() => { __D.drones[0].fixedY = -500; for (let i = 0; i < 3000; i++) { __D.run(1 / 30); if (__D.unit.mesh.userData.loader.state === 'slide') break; } __D.run(2); return ${st}; })()`);
    await h.eval(`(() => { const L = __D.unit.mesh.userData.loader; const p = L.root.getWorldPosition(new __D.THREE.Vector3()); __D.view({x:p.x+14,y:p.y+7,z:p.z-10}, {x:p.x,y:p.y+1,z:p.z}); return ${st}; })()`); await h.wait(300); await h.shot('fight-8-reload');
    await h.expect(`__D.unit.mesh.userData.loader.state === 'slide' || __D.unit.mesh.userData.loader.state === 'home'`);
  }
  if (PART === 'all' || PART === 'hawk') {
    // WESTGATE's HAWK platoon (sam_hawk.js) on the test field: a dummy SA-2-speed target comes in, the HPIR and a launcher
    // lay on it, a HAWK goes and meets it
    await h.goto('dev/defence.html?unit=sa2&hill=0&ui=0&panel=0&mode=view&drones=0');
    await h.waitFor('window.__D && __D.unit', 20000);
    await h.eval(`(() => { __D.pause(); __D.unit.mesh.visible = false; window.__HK = __D.hawk(600, 400, 0); window.__T = new __D.THREE.Vector3(3500, 2600, -2500); window.__hit = 0; return __HK.rounds(); })()`);
    await h.eval(`__D.view({x:640,y:9,z:470},{x:600,y:3,z:400})`); await h.wait(400); await h.shot('hawk-battery');
    await h.eval(`__D.view({x:609,y:3.5,z:352},{x:600,y:2.2,z:364})`); await h.wait(400); await h.shot('hawk-m192');
    await h.eval(`__D.view({x:592,y:4,z:396},{x:600,y:3.5,z:394})`); await h.wait(400); await h.shot('hawk-hpir');
    await h.eval(`__D.view({x:570,y:6,z:420},{x:582,y:4,z:410})`); await h.wait(400); await h.shot('hawk-par');
    await h.eval(`(() => { const p = window.__T; __HK.engage(() => window.__hit ? null : p, () => { window.__hit = 1; }); for (let i = 0; i < 90; i++) { p.x -= 9; p.z += 6; __D.run(1 / 30); if (__HK.flights.length) break; } __D.run(0.4); return { fl: __HK.flights.length, rounds: __HK.rounds() }; })()`);
    await h.eval(`__D.view({x:660,y:6,z:450},{x:600,y:8,z:370})`); await h.wait(400); await h.shot('hawk-launch');
    await h.eval(`(() => { const p = window.__T; for (let i = 0; i < 600 && !window.__hit; i++) { p.x -= 9; p.z += 6; __D.run(1 / 30); } __D.run(0.2); return { hit: window.__hit, fl: __HK.flights.length, rounds: __HK.rounds() }; })()`);
    await h.eval(`(() => { const p = window.__T; __D.view({x:p.x + 400,y:p.y - 150,z:p.z + 400}, p); return 1; })()`); await h.wait(300); await h.shot('hawk-intercept');
    await h.expect('window.__hit === 1');
  }
}
