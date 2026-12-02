// The stub world of the ground host's goldens (ground.mjs, wheeledenv.mjs): createGround on two worlds the Rust side
// builds the same way (native/crates/ngc-ground/tests/common/groundworld.rs).
import { game } from '../../lib.mjs';

export const { createGround } = await game('ground.js');
export const { shipPointY } = await game('units/naval/seamotion.js');

export const CARRIER = { L: 120, W: 28, DECK: 8, TOWER_X: 10.5, TOWER_Z: 6, TOWER_H: 17 };
export const fin = v => v === Infinity ? 'Infinity' : v === -Infinity ? '-Infinity' : Number.isNaN(v) ? null : v;

// ---------------------------------------------------------------- the stub world (tests/ground_golden.rs builds the same)
export const terrainH = (x, z) => Math.max(-40, Math.max(30 * (1 - (x * x + z * z) / 250000), 12 * (1 - ((x - 1400) * (x - 1400) + z * z) / 22500)) + 2 * Math.sin(x * 0.013) * Math.cos(z * 0.017) + (z < -200 && z > -300 ? 8 * Math.max(0, Math.min(1, (x - 300) * 0.5)) : 0) - 1.5);
export const HOLES = [{ x: 120, z: -80, r: 3 }, { x: -60, z: 140, r: 2.5 }];
export const holeOf = (x, z) => { for (const h of HOLES) if ((x - h.x) * (x - h.x) + (z - h.z) * (z - h.z) < h.r * h.r) return true; return false; };
export const inZone = (x, z) => x > -200;
export const PADS = [{ x: 0, z: 0, isl: { cave: false } }, { x: 200, z: 150, isl: { cave: true } }];

export function makeWorld(kind, R) {
  const ISLANDS = [
    { name: 'HOME', x: 0, z: 0, r: 500, owner: 1, pad: { x: 0, z: 0, r: 12 }, structs: [
      { kind: 'hq', x: 40, y: terrainH(40, 30), z: 30, r: 5, h: 4, dead: false },
      { kind: 'aa', x: -35, y: terrainH(-35, 20), z: 20, r: 3, h: 2, dead: false },
      { kind: 'bunker', x: 25, y: terrainH(25, -45), z: -45, r: 4, h: 1.5, dead: true },
      { kind: 'bunker', x: 60, y: terrainH(60, -10), z: -10, r: 6, h: 0.8, dead: false },
    ] },
    { name: 'SMALL', x: 1400, z: 0, owner: 1, pad: { x: 1400, z: 0, r: 8 } },
    { name: 'ENEMY', x: 900, z: 900, r: 200, owner: 2, pad: { x: 900, z: 900, r: 10 }, structs: [] },
  ];
  const mk = (id, type, side, p, yaw, att, dims) => ({ id, type, side, p, yaw, att, dims, parts: {}, v: { x: 0, y: 0, z: 0 } });
  const ALB = mk(1, 'carrier', 1, { x: -700, y: 0, z: 300 }, 0.4, { heave: 0.3, pitch: 0.01, roll: -0.02 }, CARRIER);
  const KRK = mk(2, 'carrier', 2, { x: -700, y: 0, z: -100 }, -0.2, undefined, CARRIER);
  const BS = mk(3, 'battleship', 2, { x: -560, y: 0, z: 620 }, 1.0, { heave: -0.1, pitch: 0, roll: 0.03 }, { L: 80, DECK: 6, TOWER_X: 0, TOWER_Z: 0 });
  const FR = mk(4, 'freighter', 1, { x: -520, y: 0, z: -420 }, 2.0, undefined, { L: 60, DECK: 5, TOWER_X: 0, TOWER_Z: 0 });
  const AIR = { id: 5, type: 'heli', side: 1, p: { x: 10, y: 3, z: 10 }, yaw: 0 };
  const units = [ALB, KRK, BS, FR, AIR];
  const lift = { y: 8 };
  if (kind === 'interior') {
    // interiors/shipint.js stand-in, in the ship frame (x starboard, y up from the waterline, z aft)
    const inHangar = (x, z) => Math.abs(x) < 10 && z > -30 && z < 30;
    const inIsland = (x, z) => x > 8 && x < 13 && z > -3 && z < 15;
    ALB.interior = {
      zoneOf: (x, y, z) => inHangar(x, z) && y > 1 && y < 7.9 ? 'hangar' : inIsland(x, z) && y > 8 && y < 30 ? 'island' : null,
      floorAt: (x, y, z) => {
        if (Math.abs(x) < 1 && z > 20 && z < 22 && y < 7.9) return -Infinity;   // the open lift well
        if (inHangar(x, z) && y < 7.5) return 1.5;
        if (inIsland(x, z) && y >= 8) return 8 + 3 * Math.min(4, Math.floor((y - 8) / 3));
        return undefined;
      },
      stairAt: (x, y, z) => inIsland(x, z) && z > 12 && y > 8,
      boxes: () => [[8, 13, -3, -2.8, 8, 30], [8, 8.2, -3, 15, 8, 30], [12.8, 13, -3, 15, 8, 30], [-10, 10, 29.8, 30, 1.5, 7.9], [-10.2, -10, -30, 30, 1.5, 7.9]],
      laddersOpen: () => [{ name: 'BRIDGE LADDER', lx: 10, lz: 5, yaw: 0, y0: 11, y1: 14, w: 0.8, top: [0, -0.8] }],
    };
  } else {
    ALB.parts = {
      islandFloor: (tx, tz) => Math.abs(tx) < 3 && Math.abs(tz) < 9 ? 17 - (tz > 0 ? 4 : 0) : null,
      islandBoxes: [[-3, 3, -9, 9, 0, 17], [-1, 1, -2, 2, 17, 25]],
      liftY: (lx, lz) => lx > 12 && lz > -10 && lz < 0 ? lift.y : null,
      localDeck: (lx, lz) => lx > 8 && lx < 11 && lz > -22 && lz < -16 ? 10 : 8,
      ladders: [{ ship: 'carrier', name: 'MODEL LADDER', lx: -12, lz: 30, yaw: Math.PI, y0: -1, y1: 8, w: 1, top: [0, 0.9] }],
      boxes: () => [{ lx: 13.5, lz: -5, hw: 0.1, hl: 5, y0: lift.y, y1: lift.y + 1.1 }, { lx: 12.5, lz: -10, hw: 1, hl: 0.1, y0: lift.y, y1: lift.y + 1.1 }],
    };
  }
  const alive = u => units.includes(u);
  const toL = (u, x, z) => { const dx = x - u.p.x, dz = z - u.p.z, c = Math.cos(u.yaw), s = Math.sin(u.yaw); return [dx * c - dz * s, dx * s + dz * c]; };
  const hullOf = u => u.type === 'carrier' ? 14 : 6;
  const war = {
    units, carrier: ALB,
    deckY(x, z) {
      for (const u of units) {
        if (!u.dims || u.sinking > 4) continue;
        const [lx, lz] = toL(u, x, z);
        if (Math.abs(lx) < hullOf(u) && Math.abs(lz) < u.dims.L / 2) {
          let h = u.dims.DECK;
          if (u.type === 'carrier' && Math.abs(lx - u.dims.TOWER_X) < 3 && Math.abs(lz - u.dims.TOWER_Z) < 9) h = u.dims.DECK + 17;
          return u.att ? shipPointY(u.p.y, u.att.heave, u.att.pitch, u.att.roll, lx, h, lz) : u.p.y + h;
        }
      }
      return -1e9;
    },
    shipAt(x, z) {
      for (const u of units) { if (!u.dims || u.sinking > 4) continue; const [lx, lz] = toL(u, x, z); if (Math.abs(lx) < hullOf(u) && Math.abs(lz) < u.dims.L / 2) return u; }
      return null;
    },
    surfVel(x, z) { const u = war.shipAt(x, z); return u ? { vx: 3 * u.id, vy: 0.1, vz: -1, w: 0.01 * u.id, cx: u.p.x, cz: u.p.z } : null; },
  };
  const CRAFTS = kind === 'interior' ? [
    { x: 30, z: 60, yaw: 0.7, hl: 2.2, hw: 1.0, y0: terrainH(30, 60), y1: terrainH(30, 60) + 2, def: { id: 11 } },
    { x: -15, z: -25, yaw: -1.2, hl: 4, hw: 1.6, y0: terrainH(-15, -25), y1: terrainH(-15, -25) + 3, def: { id: 12 } },
    { x: 0, z: 0, yaw: 0, hl: 6, hw: 1.3, y0: 0, y1: 4, def: { id: 13 } },
  ] : [];
  for (const c of CRAFTS) R.crafts.push(c);
  const crafts = kind === 'interior' ? { bounds: skip => CRAFTS.filter(b => b.def.id !== skip) } : undefined;
  const trees = [];
  for (let k = 0; k < 260; k++) { const x = R.range(-150, 150), z = R.range(-150, 150); trees.push({ x, z, y: terrainH(x, z), r: R.range(0.3, 0.9) }); }
  const GR = createGround({ war, terrainH, holeOf, PADS, ISLANDS, CARRIER, trees, crafts, inZone, zoneGround: kind === 'interior' ? (x, z) => z > 100 ? 'mud' : 'dirt' : undefined });
  if (kind === 'interior') {
    GR.addSurface((x, z, t) => Math.abs(z - 50) < 4 && t > 0 ? 'road' : null);
    GR.addSurface((x, z, t) => x > 100 && x < 110 ? 'dirt' : null);
    GR.addFloor((x, z, y, step) => x > 480 && x < 520 && Math.abs(z) < 3 && 2.0 <= y + step ? 2.0 : null);
    GR.addFloor((x, z, y, step) => x > 500 && x < 505 && Math.abs(z) < 2 && 3.5 <= y + step ? 3.5 : null);
    const SRC = [
      { x: 50, z: 80, yaw: 0.2, hl: 5, hw: 0.3, y0: terrainH(50, 80), y1: terrainH(50, 80) + 2, soft: true },
      { x: 70, z: 80, yaw: -0.4, hl: 4, hw: 3, y0: terrainH(70, 80), y1: terrainH(70, 80) + 6 },
      { x: 60, z: 95, r: 0.4, y0: terrainH(60, 95), y1: terrainH(60, 95) + 5 },
      { x: 62, z: 70, r: 1.2 },
    ];
    GR.addColliderSource((x, z, r) => SRC.filter(c => Math.abs(c.x - x) < r + 10 && Math.abs(c.z - z) < r + 10));
    GR.addColliderSource((x, z, r) => x > 80 ? [{ x: 90, z: 60, yaw: 0, hl: 2, hw: 2, y0: -100, y1: 100 }] : []);
    GR.addStairs((x, z, y) => x > 30 && x < 32 && z > 0 && z < 4 && y < 5);
    GR.roadAt = (x, z) => Math.abs(z - 50) < 4 ? { hw: 4 } : null;
    R.extra.push(GR.addCollider({ x: 15, z: 15, r: 1 }));
    R.extra.push(GR.addCollider({ x: -20, z: 30, yaw: 0.3, hl: 3, hw: 1.5, y0: 0, y1: 20 }));
    R.extra.push(GR.addCollider({ x: 5, z: -40, r: 0.8, y0: 2, y1: 3 }));
  }
  return { GR, war, units, ISLANDS, trees, lift, kind };
}

export const shipOut = u => ({ id: u.id, type: u.type, side: u.side, p: [u.p.x, u.p.y, u.p.z], yaw: u.yaw, att: u.att ? [u.att.heave, u.att.pitch, u.att.roll] : null, dims: u.dims ? [u.dims.L, u.dims.DECK, u.dims.TOWER_X, u.dims.TOWER_Z] : null, sinking: u.sinking ?? null, interior: !!u.interior });
