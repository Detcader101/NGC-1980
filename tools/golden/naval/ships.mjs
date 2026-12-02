#!/usr/bin/env node
// Golden traces for the ships as the simulation meets them: game/js/units/naval/albatross.js (deckHalf, deckEdge,
// landCentreX / landAt, islandFloor, waterHalf, localDeck, hullRings, deckOutline, ISLAND_BOXES, the ladders,
// ELEVATORS, the mounts; heightField / fpTop; the built ship's parts: the deck with the lifts and the parked aircraft,
// lift / liftAt / liftY / boxes / setJBD / tick, the fantail tug), cv41plan.js (cv41Edge), kraken.js,
// leviathan.js, containership.js (localDeck, deckHalf, waterHalf, mounts; the LEVIATHAN's turrets), ships.js
// (CARRIER, FAN_POS, the builders' dims / motion / waterline / halfW / fx). Rust side:
// native/crates/ngc-naval/src/{albatross,cv41plan,kraken,leviathan,containership,ships}.rs, test tests/ships.rs.
//
//   node tools/golden/naval/ships.mjs
//
// The builders run for real (their canvases on a do-nothing 2D context, as the deck benches do). A loader patch
// exposes the ALBATROSS's fantail tug (`parts.__tug`) without touching game/js; the exporter fails if the patch point
// moves.
import { register } from 'node:module';
import { writeGolden, report, useThree, game, sampler, sha256, leBytes } from '../lib.mjs';
import './_support/canvas.mjs';
register('data:text/javascript,' + encodeURIComponent(`
export async function load(u, c, n) {
  const r = await n(u, c); if (!u.endsWith('/game/js/units/naval/albatross.js')) return r;
  const src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  const key = 'lifts, parked, liftAt,';
  if (!src.includes(key)) throw new Error('ships.mjs exporter: albatross.js patch point not found');
  return { ...r, source: src.replace(key, key + ' __tug: tug,'), shortCircuit: true };
}`));
useThree();
const THREE = await import('three');
const A = await game('units/naval/albatross.js');
const K = await game('units/naval/kraken.js');
const L = await game('units/naval/leviathan.js');
const C = await game('units/naval/containership.js');
const P = await game('units/naval/cv41plan.js');
const S = await game('ships.js');

const r = sampler(19800103);
const cases = [];
const v3 = v => [v.x, v.y, v.z];
const mountsOf = parts => parts.mounts.map(m => ({ kind: m.kind, pos: v3(m.pos), dir: v3(m.dir), gun: m.gun ?? null, arc: m.arc ?? null, yaw: m.gun !== undefined ? parts.guns[m.gun].userData.yaw.rotation.y : 0 }));
const partsInfo = parts => ({ dims: parts.dims, motion: parts.motion, waterline: parts.waterline ?? null, halfW: parts.halfW ?? null, fx: parts.fx, bow: v3(parts.bow), stern: v3(parts.stern), guns: parts.guns.length, ladders: parts.ladders ?? [], mounts: mountsOf(parts) });

// ---- the ALBATROSS's plan: free functions on grids
{
  const zs = [], pts = [];
  for (let z = -70; z <= 64; z += 0.25) zs.push(z);
  for (const z of [-66, -65.99, -40, -25, -25.001, -18, 22, 30, 57, 60, 59.99, -60]) zs.push(z);
  for (let i = 0; i < 3000; i++) pts.push([r.range(-30, 30), r.range(-72, 66)]);
  for (let i = 0; i < 400; i++) pts.push([r.range(7, 14), r.range(-4, 16)]);   // round the island
  const tw = []; for (let i = 0; i < 1500; i++) tw.push([r.range(-4.5, 3.5), r.range(-10, 11)]);
  const land = []; for (let i = 0; i < 300; i++) land.push([r.range(-10, 10), r.range(-60, 120)]);
  cases.push({
    name: 'albatross-plan', input: { zs, pts, tw, land },
    output: {
      ALB: A.ALB, ANGLED: A.ANGLED, ISLAND_BOXES: A.ISLAND_BOXES, ISLAND_LADDERS: A.ISLAND_LADDERS, STERN_LADDER: A.STERN_LADDER, ELEVATORS: A.ELEVATORS, LIFT_UP: A.LIFT_UP, LIFT_DOWN: A.LIFT_DOWN,
      deckHalf: zs.map(A.deckHalf), deckEdge: zs.map(z => A.deckEdge(z)), waterHalf: zs.map(A.waterHalf), cv41Edge: zs.map(P.cv41Edge), landCentreX: zs.map(A.landCentreX),
      localDeck: pts.map(([x, z]) => A.localDeck(x, z)), islandFloor: tw.map(([x, z]) => A.islandFloor(x, z)), landAt: land.map(([u, v]) => A.landAt(u, v)),
      deckOutline: A.deckOutline(), deckOutline35: A.deckOutline(0.35), hullRings: A.hullRings(), hullRingsKraken: A.hullRings(z => Math.min(A.deckHalf(z), 13.6)),
    },
  });
}
// ---- heightField: the lift Tomcat's baked geometry and synthetic ones (indexed and not); the footprints' hashes
{
  const parts = A.buildAlbatross(1, { buildTomcat: S.buildTomcat });
  let tomcatGeo = null; parts.group.traverse(o => { if (o.name === 'lift-tomcat') tomcatGeo = o.geometry; });
  const geos = [{ name: 'tomcat', pos: Array.from(tomcatGeo.attributes.position.array), index: null }];
  for (let k = 0; k < 6; k++) {
    const n = r.int(3, 60), pos = [];
    for (let i = 0; i < n * 3; i++) pos.push(Math.fround(r.range(-6, 6)), Math.fround(r.range(-1, 4)), Math.fround(r.range(-8, 8)));
    const g = { name: `synthetic-${k}`, pos, index: null };
    if (k % 2) { g.index = []; for (let i = 0; i < n * 3; i++) g.index.push(r.int(0, n * 3 - 1)); }
    if (k === 4) for (let i = 0; i < 9; i++) pos[i] = [0, 0, 0, 0, 2, 0, 0, 1, 0][i];   // a vertical triangle (no area)
    geos.push(g);
  }
  for (const g of geos) {
    const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.Float32BufferAttribute(g.pos, 3)); if (g.index) geo.setIndex(g.index);
    const fp = A.heightField(geo), probes = [];
    for (let i = 0; i < 400; i++) { const x = r.range(fp.x0 - 2, fp.x0 + fp.nx * fp.cell + 2), z = r.range(fp.z0 - 2, fp.z0 + fp.nz * fp.cell + 2); probes.push([x, z, A.fpTop(fp, x, z)]); }
    cases.push({ name: `heightField-${g.name}`, input: { pos: g.pos, index: g.index }, output: { x0: fp.x0, z0: fp.z0, nx: fp.nx, nz: fp.nz, cell: fp.cell, r: fp.r, h: Array.from(fp.h), sha: sha256(leBytes(fp.h)), probes } });
  }
  cases.push({ name: 'footprints', input: {}, output: parts.parked.map(p => ({ x: p.x, z: p.z, c: p.c, s: p.s, x0: p.fp.x0, z0: p.fp.z0, nx: p.fp.nx, nz: p.fp.nz, cell: p.fp.cell, r: p.fp.r, sha: sha256(leBytes(p.fp.h)) })) });
}
// ---- the built ALBATROSS: the deck with the lifts and the parked aircraft, the lifts travelling, the JBD, the tug
for (const [k, withTomcat] of [[0, true], [1, false]]) {
  const parts = A.buildAlbatross(1, withTomcat ? { buildTomcat: S.buildTomcat, crew: false } : { crew: false }), tug = parts.__tug;
  const lifts = () => parts.lifts.map(l => ({ y: l.y, target: l.target, moving: l.moving, sd: l.sd, cx: l.cx, cz: l.cz, con: [l.con.lx, l.con.lz] }));
  const tugS = () => ({ s: tug.s, yaw: tug.yaw, seat: tug.seat.slice(), x: tug.mesh.position.x, z: tug.mesh.position.z });
  const steps = [{ op: 'built', info: partsInfo(parts), lifts: lifts(), tug: tugS(), jbd: parts.jbdK }];
  let t = 0;
  for (let i = 0; i < 400; i++) {
    const p = r(); let op;
    if (p < 0.06) { const li = r.int(0, 3), cmd = r.pick(['up', 'down', 'toggle', undefined]); op = { op: 'lift', i: li, cmd: cmd ?? null, out: cmd === undefined ? parts.lift(li) : parts.lift(li, cmd) }; }
    else if (p < 0.3) { const dt = r.range(0.005, 1.5), dist = r() < 0.5 ? 1e9 : r.range(0, 900); t += dt; parts.tick(dt, t, dist, null); op = { op: 'tick', dt, t, dist }; }
    else if (p < 0.36) { const kk = r.range(-0.3, 1.3), dt = r() < 0.2 ? null : r() < 0.1 ? 0 : r.range(0.01, 0.5); dt === null ? parts.setJBD(kk) : parts.setJBD(kk, dt); op = { op: 'jbd', k: kk, dt, out: parts.jbdK, rotX: parts.jbd.rotation.x }; }
    else if (p < 0.42) { op = { op: 'boxes', out: parts.boxes().map(b => ({ lx: b.lx, lz: b.lz, hw: b.hw, hl: b.hl, h: b.h, y0: b.y0, y1: b.y1, lift: b.L.i })) }; }
    else {
      const q = [];
      for (let j = 0; j < 30; j++) {
        const E = r.pick(A.ELEVATORS), near = r();
        const x = near < 0.5 ? r.range(E.x0 - 2, E.x1 + 2) : near < 0.7 ? r.range(12, 24) : r.range(-28, 28), z = near < 0.5 ? r.range(E.z0 - 2, E.z1 + 2) : near < 0.7 ? r.range(-30, 36) : r.range(-70, 64);
        const la = parts.liftAt(x, z);
        q.push([x, z, parts.localDeck(x, z), la ? la.i : -1, parts.liftY(x, z)]);
      }
      op = { op: 'query', q };
    }
    op.lifts = lifts(); op.tug = tugS(); steps.push(op);
  }
  cases.push({ name: `albatross-built-${k}`, input: { buildTomcat: withTomcat }, steps });
}
// ---- the KRAKEN, the LEVIATHAN, the container ship
{
  const kp = K.buildKraken(), lp = L.buildLeviathan(), cp = C.buildContainerShip();
  const grid = (xs, zs, n) => { const a = []; for (let i = 0; i < n; i++) a.push([r.range(-xs, xs), r.range(-zs, zs)]); return a; };
  const kpts = grid(30, 72, 3000), lpts = grid(12, 55, 2000), cpts = grid(10, 45, 3000);
  for (let i = 0; i < 300; i++) cpts.push([r.range(-6.5, 6.5), r.range(-34, -27)]);   // the deckhouse roof
  const zs = []; for (let z = -72; z <= 72; z += 0.25) zs.push(z);
  cases.push({
    name: 'kraken', input: { pts: kpts }, output: { KRK: K.KRK, DECK_POLY: K.DECK_POLY, ELEVS: K.ELEVS, info: partsInfo(kp), localDeck: kpts.map(([x, z]) => K.localDeck(x, z)), partsDeck: kpts.map(([x, z]) => kp.localDeck(x, z)), waterHalf: zs.map(kp.waterHalf), zs },
  });
  cases.push({
    name: 'leviathan', input: { pts: lpts, zs }, output: { LEV: L.LEV, info: partsInfo(lp), localDeck: lpts.map(([x, z]) => L.localDeck(x, z)), deckHalf: zs.map(L.deckHalf), waterHalf: zs.map(lp.waterHalf),
      turrets: lp.turrets.map(t => ({ z: t.position.z, y: t.position.y, aft: t.userData.aft, ry: t.rotation.y, heat: t.userData.heat, cz: t.userData.barrels.position.z })) },
  });
  cases.push({ name: 'container', input: { pts: cpts, zs }, output: { BOX: C.BOX, info: partsInfo(cp), localDeck: cpts.map(([x, z]) => C.localDeck(x, z)), deckHalf: zs.map(C.deckHalf), waterHalf: zs.map(cp.waterHalf) } });
  // the LEVIATHAN's turrets firing and cooling
  const steps = [];
  for (let i = 0; i < 200; i++) {
    if (r() < 0.1) { const t = r.int(0, 2); lp.turrets[t].userData.fire(); steps.push({ op: 'fire', i: t }); continue; }
    const dt = r.range(0.005, 0.8); lp.tick(dt);
    steps.push({ op: 'tick', dt, turrets: lp.turrets.map(t => ({ heat: t.userData.heat, cz: t.userData.barrels.position.z, op: t.userData.bore.material.opacity, col: [t.userData.bore.material.color.r, t.userData.bore.material.color.g, t.userData.bore.material.color.b] })) });
  }
  cases.push({ name: 'leviathan-turrets', input: {}, steps });
}
cases.push({ name: 'ships', input: {}, output: { CARRIER: S.CARRIER, FAN_POS: S.FAN_POS, TEAM: S.TEAM, BSHIP: S.BSHIP, FREIGHTER: S.FREIGHTER } });
report(writeGolden('naval/ships.json', { module: 'units/naval/albatross.js + cv41plan.js + kraken.js + leviathan.js + containership.js + ships.js', seed: 19800103, cases }));
