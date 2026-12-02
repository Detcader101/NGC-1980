#!/usr/bin/env node
// Golden for the wheeled vehicle tables: game/js/units/wheeled/m151.js, m35.js, civilian.js (every number the sims and
// the damage model read) and vehiclefm.js prepareSpec (axle and wheel loads, springs, dampers, unsprung masses, the
// sprung CG, inertia). Rust side: native/crates/ngc-ground/src/wheeled/spec.rs, test tests/spec_golden.rs.
//
//   node tools/golden/ground/specs.mjs
import { writeGolden, report } from '../lib.mjs';
import { FM, SPECS } from './_support/wheeled.mjs';

const cases = [];
for (const [id, s] of Object.entries(SPECS)) {
  FM.prepareSpec(s);
  const P = s._prep, E = s.engine;
  const spec = {
    mass: s.mass, cg: s.cg, dims: { L: s.dims.L, W: s.dims.W, H: s.dims.H, wheelbase: s.dims.wheelbase, track: s.dims.track, clearance: s.dims.clearance, box: s.dims.box },
    axles: s.axles.map(a => ({ z: a.z, wheels: a.wheels, solid: !!a.solid, freq: a.freq, bump: a.bump, droop: a.droop, zeta: a.zeta, rc: a.rc, camber0: a.camber0 ?? null, camberGain: a.camberGain ?? null,
      toeGain: a.toeGain ?? null, arb: a.arb ?? null, driven: a.driven ?? null, final: a.final ?? null, diff: a.diff ?? null, bogie: a.bogie ?? null })),
    bogiePairs: s.bogiePairs ?? [],
    wheels: s.wheels.map(w => ({ id: w.id, x: w.x, z: w.z, axle: w.axle, tyre: w.tyre, steer: !!w.steer, front: !!w.front, dual: !!w.dual })),
    steer: { max: s.steer.max, ackermann: s.steer.ackermann ?? null, zRef: s.steer.zRef, turns: s.steer.turns },
    engine: { diesel: !!E.diesel, curve: E.curve, installed: E.installed ?? null, turbo: E.turbo ?? null, governor: E.governor ?? null, fric: E.fric, inertia: E.inertia, idle: E.idle, stall: E.stall,
      redline: E.redline, idleThr: E.idleThr, idleGain: E.idleGain, idleMax: E.idleMax, starter: { torque: E.starter.torque, rpm: E.starter.rpm, catch: E.starter.catch, crankTime: E.starter.crankTime ?? null },
      clutchCap: E.clutchCap, etaInd: E.etaInd, oilPsi: E.oilPsi, oilRpm: E.oilRpm },
    gearbox: { ratios: s.gearbox.ratios, reverse: s.gearbox.reverse, synchro: s.gearbox.synchro },
    transfer: { high: s.transfer.high, low: s.transfer.low ?? null, front: s.transfer.front, lowLocks: !!s.transfer.lowLocks },
    drive: { gbI: s.drive.gbI, propI: s.drive.propI, loss: s.drive.loss ?? null, spinLoss: s.drive.spinLoss, spragLead: s.drive.spragLead ?? null },
    brakes: { front: s.brakes.front, rear: s.brakes.rear, park: s.brakes.park, parkT: s.brakes.parkT, air: s.brakes.air ?? null },
    cda: s.aero.CdA, fuel: { capacity: s.fuel.capacity, diesel: s.fuel.type === 'diesel' }, volts: s.electrics?.volts ?? null, cooling: s.cooling ?? null,
    water: { ford: s.water.ford, kit: !!s.water.kit, kitFord: s.water.kitFord ?? null, sealed: !!s.water.sealed, intake: s.water.intake, kitIntake: s.water.kitIntake ?? null, ignition: s.water.ignition,
      points: s.water.points, vol: s.water.vol, hullH: s.water.hullH, area: s.water.area },
    hull: s.hull, collide: s.collide, seats: s.seats.map(x => ({ id: x.id, role: x.role, at: x.at, eye: x.eye })),
    components: Object.entries(s.components).map(([k, b]) => ({ name: k, box: b })),
    cargoAt: s.cargoAt ?? null, payloadXc: s.payload?.xc ?? null,
    published: { vmax: s.published.vmax, range: s.published.range ?? null, turnCircle: s.published.turnCircle ?? null, ford: s.published.ford },
  };
  const prep = { axleLoad: P.axleLoad, wheelLoad: P.wheelLoad, mUns: P.mUns, cgS: P.cgS, I: P.I, nNodes: P.nNodes,
    wk: P.wk.map(k => ({ k: k.k, travel: k.travel, s0: k.s0, sFree: k.sFree, cb: k.cb, cr: k.cr, kbs: k.kbs, cbs: k.cbs, mu: k.mu, kt: k.kt, ct: k.ct, penMax: k.penMax, pen0: k.pen0,
      r: k.r, yTop: k.yTop, arb: k.arb, T: { kz: k.T.kz, Fz0: k.T.Fz0, I: k.T.I, w: k.T.w } })) };
  cases.push({ name: id, input: { id }, output: { spec, prep } });
}
report(writeGolden('ground/specs.json', { module: 'game/js/units/wheeled/{m151,m35,civilian}.js + vehiclefm.js prepareSpec', cases }));
