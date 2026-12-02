#!/usr/bin/env node
// Golden traces for the lived-in world's building and prop recipes: game/js/world/models.js (houses, terraces, cottages,
// church, filling station, hall, barns, harbour, masts, street furniture, cars), world/townkit.js (pub, school,
// chapel, 1980 cars, harbour gear, farmyard, damage overlays and ruins) and world/arch.js (the near-range
// architecture: walls with openings, windows, doors, roofs with fascias and gutters, chimney stacks), all on kit.js's
// Geo. Rust: native/crates/ngc-models-world/src/{models,townkit,arch}.rs; test tests/models.rs.
//
//   node tools/golden/models/world-models.mjs
//
// The items are the game's own: the towns, farms and control-zone sites the lived-in world lays out (world/layout.js
// on world/net.js, islandH as the ground), up to PER of each type, plus synthetic calls for the recipes no item uses.
// Each case builds one recipe in its local frame on a fresh Geo, with the item's generator (rng(seed | 0), as
// chunkgen.js itemGeo makes it): arch on (RenderKit surface, the game's default) with the trim drawn into a second
// Geo (g.trim, as chunkgen sets it), and arch off (the classic ?rk=0 recipes) for the building types whose recipe
// branches on it. Recorded: both Geos' build() (hashes, worldgeo.mjs), what the recipe returns, and the generator's
// next two values (the recipe drew exactly as many).
import { game, writeGolden, report } from '../lib.mjs';
import { geoOut, itemIn } from './_support/worldgeo.mjs';

const W = await game('world.js');
const N = await game('world/net.js');
const L = await game('world/layout.js');
const K = await game('world/kit.js');
const MD = await game('world/models.js');
const TK = await game('world/townkit.js');
const A = await game('world/arch.js');
const { rng } = await game('world/rng.js');
const hf = (x, z) => W.islandH(x, z);
const PER = 4, SEED = 19801110;

// ---- the items: towns and farms round a few points of the wild lands, then the control zone's sites
const items = [];
for (const [cx, cz] of [[3600, 1800], [-4200, 2600], [5200, -3800], [-2600, -5400], [7400, 4200]]) {
  N.ensure(cx, cz);
  for (let j = -2; j <= 2; j++) for (let i = -2; i <= 2; i++) {
    const s = N.settlementOf(Math.floor(cx / N.CELL) + i, Math.floor(cz / N.CELL) + j); if (s) items.push(...L.townItems(s, hf));
  }
  for (let j = -2; j <= 2; j++) for (let i = -2; i <= 2; i++) {
    const f = N.farmOf(Math.floor(cx / N.FARM_CELL) + i, Math.floor(cz / N.FARM_CELL) + j); if (f) items.push(...L.farmItems(f, hf));
  }
}
for (const P of L.zoneItems(hf)) items.push(...P.items);
for (let j = -6; j <= 6; j++) for (let i = -6; i <= 6; i++) { const m = L.mastOf(i, j); if (m) { m.y = hf(m.x, m.z); m.drop = 0.5; items.push(m); } }

// the near-range recipe of each item type, as chunkgen.js itemGeo calls it (in the item's local frame)
const RECIPE = {
  house: (g, r, it) => MD.house(g, r, it), cottage: (g, r, it) => MD.cottage(g, r, it), terrace: (g, r, it) => MD.terrace(g, r, it),
  church: (g, r, it) => MD.church(g, r, it), petrol: (g, r, it) => MD.petrol(g, r, it), barn: (g, r, it) => MD.barn(g, r, it),
  openshed: (g, r, it) => MD.openShed(g, r, it), silo: (g, r, it) => MD.silo(g, r, it), tractor: (g, r) => MD.tractor(g, r),
  boatshed: (g, r, it) => MD.boatShed(g, r, it), lighthouse: (g, r, it) => MD.lighthouse(g, r, it), mast: (g, r, it) => MD.mast(g, r, it),
  quay: (g, r, it) => { const sea = -Math.max(1, it.drop - it.y); MD.quayWall(g, r, 8.4, it.drop, Math.PI / 2); g.push(0, 0.15, 7.5); MD.pier(g, r, it.len, sea - 0.5); g.pop(); },
  jetty: (g, r, it) => { const sea = -Math.max(1, it.drop - it.y); g.push(0, 0.15, 0); MD.pier(g, r, it.len, sea - 0.5); g.pop(); },
  pots: (g, r) => MD.lobsterPots(g, r, 10), memorial: (g, r) => MD.memorial(g, r), bench: g => MD.bench(g), phone: g => TK.phoneK6(g),
  post: g => TK.pillarBox(g), shelter: g => MD.busShelter(g), lamp: g => TK.lampColumn(g), sign: (g, r) => MD.roadSign(g, r),
  laundry: (g, r) => MD.laundry(g, r), shed: (g, r, it) => MD.shed(g, r, it), woodpile: (g, r) => MD.woodpile(g, r),
  garage: (g, r, it) => MD.garageBox(g, r, it),
  car: (g, r, it) => TK.car2(g, r, it.paint, ['saloon', 'hatch', 'estate', 'saloon', 'mini'][(it.seed >>> 3) % 5]),
  pcar: (g, r, it) => TK.car2(g, r, it.paint, it.kind), picnic: (g, r) => TK.picnic(g, r), bin: g => TK.litterBin(g),
  psign: (g, r, it) => TK.postSign(g, r, it.kind), school: (g, r, it) => TK.school(g, r, it), chapel: (g, r, it) => TK.chapel(g, r, it),
  vhall: (g, r, it) => MD.hall(g, r, it), parlour: (g, r, it) => TK.parlour(g, r, it), office: (g, r, it) => TK.harbourOffice(g, r, it),
  slip: (g, r, it) => TK.slipway(g, r, it.len, it.depth), crane: g => TK.handCrane(g), fishbox: (g, r) => TK.fishBoxes(g, r),
  nets: (g, r) => TK.netHeap(g, r), fueltank: g => TK.fuelTank(g),
  hboat: (g, r, it) => { g.push(0, 0.15, 0, 0, 0, (r() - 0.5) * 0.3); TK.boat(g, r, it.L || 4.2, (it.L || 4.2) * 0.36, 0.66); g.pop(); },
  buoy: (g, r) => TK.buoy(g, r), balestack: (g, r) => TK.baleStack(g, r), muck: g => TK.muckHeap(g), trough: g => TK.trough(g),
  trailer: (g, r) => TK.trailer(g, r), landrover: (g, r) => TK.landRover(g, r), churns: (g, r) => TK.churnStand(g, r),
};
const ARCHY = new Set(['house', 'cottage', 'terrace', 'vhall', 'lighthouse']);
const BLD = new Set(['house', 'cottage', 'terrace', 'church', 'petrol', 'barn', 'boatshed', 'school', 'chapel', 'vhall', 'parlour', 'office', 'garage']);

const colsOut = o => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, Array.isArray(v) && v.s !== undefined ? [v[0], v[1], v[2], v.s] : v ?? null]));
const plainRet = v => (v === undefined ? null : JSON.parse(JSON.stringify(v)));
function build(fn, arch, seed) {
  A.setArch(arch);
  const g = new K.Geo(), T = arch ? new K.Geo() : null; if (T) g.trim = T;
  const r = rng(seed | 0), ret = fn(g, r);
  const next = [r(), r()];
  A.setArch(false);
  return { g: geoOut(g.build()), t: T ? geoOut(T.build()) : null, ret: plainRet(ret), next, stack: g.stack.length };
}

const cases = [], seen = new Map(), types = new Map();
for (const it of items) types.set(it.t, (types.get(it.t) || 0) + 1);
for (const it of items) {
  if (!RECIPE[it.t]) continue;
  const n = seen.get(it.t) || 0; if (n >= (ARCHY.has(it.t) ? 12 : PER)) continue; seen.set(it.t, n + 1);
  for (const arch of ARCHY.has(it.t) ? [true, false] : [true]) {
    const out = build((g, r) => RECIPE[it.t](g, r, it), arch, it.seed);
    cases.push({ name: `${it.t}/${n}${arch ? '' : '/classic'}`, input: { recipe: it.t, arch, item: itemIn(it) }, output: out });
  }
  // the damage model's two looks of a building (life.js applyRuins: rng(seed) for each)
  if (BLD.has(it.t) && n < 2) {
    for (const k of ['damageOverlay', 'ruin']) cases.push({ name: `${k}/${it.t}/${n}`, input: { recipe: k, arch: true, item: itemIn(it) }, output: build((g, r) => TK[k](g, r, it), true, it.seed) });
  }
}

// ---- recipes no item reaches, and the recipes' other arguments
const syn = (name, recipe, args, fn, seed = 7) => cases.push({ name, input: { recipe, arch: true, args, seed }, output: build(fn, true, seed) });
for (const [k, s] of [['saloon', 11], ['hatch', 12], ['estate', 13], [undefined, 14]]) syn(`car/${k}`, 'car', [0x8a2a20, k ?? null], (g, r) => MD.car(g, r, 0x8a2a20, k), s);
for (const [k, s] of [['saloon', 21], ['hatch', 22], ['estate', 23], ['mini', 24], ['van', 25], ['estate', 26], ['estate', 27]]) syn(`car2/${k}/${s}`, 'car2', [0x2e4a6e, k], (g, r) => TK.car2(g, r, 0x2e4a6e, k), s);
syn('bales/3', 'bales', [3, null], (g, r) => MD.bales(g, r, 3), 31); syn('bales/5', 'bales', [5, 0xb0a040], (g, r) => MD.bales(g, r, 5, 0xb0a040), 32);
syn('phoneBox', 'phoneBox', [], g => MD.phoneBox(g)); syn('lamp', 'lamp', [], g => MD.lamp(g)); syn('postBox', 'postBox', [], g => MD.postBox(g));
syn('pier/12', 'pier', [12, -4], (g, r) => MD.pier(g, r, 12), 41); syn('pier/30', 'pier', [30, -6.5], (g, r) => MD.pier(g, r, 30, -6.5), 42);
syn('quayWall', 'quayWall', [8.4, 3.2, 1.2], (g, r) => MD.quayWall(g, r, 8.4, 3.2, 1.2), 43);
syn('laundry/9', 'laundry', [9], (g, r) => MD.laundry(g, r, 9), 44);
syn('paneWin', 'paneWin', [0.4, 1.0, 2.5, 1.4, 2.4, 3, 4, null], g => TK.paneWin(g, 0.4, 1.0, 2.5, 1.4, 2.4, 3, 4));
syn('paneWin/frame', 'paneWin', [-1, 0.8, 0, 1.0, 1.2, 2, 2, 0x3a2c22], g => TK.paneWin(g, -1, 0.8, 0, 1.0, 1.2, 2, 2, K.col(0x3a2c22)));
for (const [k, s] of [['school', 51], ['limit', 52], ['name', 53], ['finger', 54], ['bus', 55]]) syn(`postSign/${k}`, 'psign', [k], (g, r) => TK.postSign(g, r, k), s);
syn('landRover/paint', 'landRoverPaint', [0x5a6a4a], (g, r) => TK.landRover(g, r, 0x5a6a4a), 61);
syn('boat/default', 'boat', [], (g, r) => TK.boat(g, r), 62); syn('boat/paint', 'boat', [5.2, 1.9, 0.8, 0xe8e6dc], (g, r) => TK.boat(g, r, 5.2, 1.9, 0.8, 0xe8e6dc), 63);
syn('fishBoxes/14', 'fishBoxes', [14], (g, r) => TK.fishBoxes(g, r, 14), 64);
syn('lighthouse/h', 'lighthouseH', [0.8, 21], (g, r) => MD.lighthouse(g, r, { drop: 0.8, h: 21 }), 65);
syn('mast/default', 'mastDefault', [0.5], (g, r) => MD.mast(g, r, { drop: 0.5 }), 66);
syn('barn/h', 'barnH', [14, 9, 0.6, 7.2], (g, r) => MD.barn(g, r, { w: 14, d: 9, drop: 0.6, h: 7.2 }), 67);
// arch.js pieces on their own, with the options the recipes do not happen to reach
syn('arch/windowA', 'windowA', [], g => { for (const [k, st] of ['sash', 'case', 'cot', 'pict', 'lancet'].entries()) A.windowA(g, { x0: k * 1.5, x1: k * 1.5 + 1.2, y0: 0.9, y1: 2.3 }, 0.09, { wall: K.col(0xe6d6a8), frame: A.AC.WHITE, style: st, bars: k % 2 ? [2, 2] : [3, 2], sill: k % 2 ? A.AC.SILL : null, head: k > 2 ? A.AC.STONE : null, headH: 0.2, surround: k % 2 ? null : A.AC.CREAM, seed: 1000 + k }); });
syn('arch/doorA', 'doorA', [], g => { for (const [k, kind] of ['panel', 'ledged', 'glazed', 'shop'].entries()) A.doorA(g, k * 1.6, k * 1.6 + 1.0, 2.1 + k * 0.1, 0.09, { wall: K.col(0xdcc0a8), leaf: K.col(0x2f5a3a), frame: k % 2 ? A.AC.BLACK : null, kind, fan: k % 2 ? 0 : 0.3, arch: k === 2 ? A.AC.WHITE : null, step: k !== 3, hingeR: k === 1 }); });
syn('arch/doorHood', 'doorHood', [], g => { A.doorHood(g, 0, 2.25, 0.09, 1.0, 'gable', A.AC.WHITE, K.col(0x4b515b)); A.doorHood(g, 3, 2.25, 0.09, 1.0, 'flat', A.AC.FASCIA_B, null); });
syn('arch/roofGable', 'roofGable', [], g => { A.roofGable(g, 0, 5.6, 0, 8, 6, 2.9, K.col(0x4b515b), K.col(0xe9e5da), 0.35, { pipes: false }); A.roofGable(g, 12, 3, 0, 6, 5, 2, K.col(0xa3553b), null, 0.2, { verge: false, gutter: false, barge: A.AC.BLACK }); });
syn('arch/roofHip', 'roofHip', [], g => { A.roofHip(g, 0, 5.6, 0, 9, 7, 2.8, K.col(0x575d66)); A.roofHip(g, 14, 3, 0, 6, 6, 2.2, K.col(0x8e4a33), 0.3, { gutter: false }); });
syn('arch/stackA', 'stackA', [], g => { A.stackA(g, 0, 5, 0, 8.5, K.col(0x9a523e)); A.stackA(g, 2, 5, 0, 8.2, K.col(0x86463a), 1, 0.9, 0.62, A.AC.POT2); A.stackA(g, 4, 5, 0, 8.9, K.col(0xa0624a), 3, 0.9, 0.6); });
syn('arch/quoins', 'quoins', [], g => { A.quoins(g, 3, 2.5, 1, 0.25, 5.6, A.AC.CREAM); A.quoins(g, -3, 2.5, -1, 0.25, 2.6, A.AC.STONE); });
syn('arch/wallZ', 'wallZ', [], g => A.wallZ(g, -4, 4, 0, 5.6, 2.5, [{ x0: -3, x1: -1.8, y0: 0.95, y1: 2.2 }, { x0: 0.5, x1: 1.5, y0: 0.25, y1: 2.1 }, { x0: -3, x1: -1.8, y0: 3.75, y1: 5.0 }, { x0: 2.0000004, x1: 3.1, y0: 3.75, y1: 5.0 }], K.col(0xe8e0c8)));
for (const [k, kind] of ['house', 'terrace', 'cottage', 'hall', 'chapel'].entries()) for (const s of [3, 77, 1234567, -998877]) {
  const wall = [K.col(0xe8e0c8), K.col(0x9a523e), K.col(0x8f897c), K.col(0xc9d3d6), K.col(0x7d786d)][(k + s) % 5 < 0 ? 0 : (k + s) % 5];
  cases.push({ name: `arch/styleOf/${kind}/${s}`, input: { recipe: 'styleOf', arch: true, args: [s, kind, [wall[0], wall[1], wall[2], wall.s]] }, output: { style: colsOut(A.styleOf(s, wall, kind)) } });
}
cases.push({ name: 'arch/rowPos', input: { recipe: 'rowPos', arch: true }, output: { rows: [A.rowPos(-3.4, 3.4, 2, 2.8, { skip: 0.4 }), A.rowPos(-2, 2, 1, 3, { spacing: 2.4, w: 0.8, h: 0.95, sill: 0.9 }), A.rowPos(-6, 6, 3, 3, {})] } });
cases.push({ name: 'roofHex', input: { recipe: 'roofHex', arch: true }, output: { hex: items.filter(it => it.roof !== undefined).slice(0, 60).map(it => { A.setArch(true); const a = MD.roofHex(it); A.setArch(false); return [itemIn(it), a, MD.roofHex(it)]; }) } });

report(writeGolden('models/world-models.json', {
  module: 'world/models.js + world/townkit.js + world/arch.js', seed: SEED, per_type: PER,
  item_types: Object.fromEntries([...types].sort()), cases,
}));
