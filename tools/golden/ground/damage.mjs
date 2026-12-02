#!/usr/bin/env node
// Golden traces for the wheeled vehicles' component damage: game/js/units/wheeled/vehicledamage.js, called directly
// (hit, blast, puncture, extinguish, repair, setOccupant, the sim's onEvent callbacks and the per-frame update) on a
// vehicle sim. Rust side: native/crates/ngc-ground/src/wheeled/damage.rs, test tests/damage_golden.rs.
//
//   node tools/golden/ground/damage.mjs
//
// Each record is one call from a recorded state (the damage model's, and the part of the sim it reads and writes),
// with the events it raised (between steps they wait in the sim's list) and the dice it drew. Scripts of random calls
// on the M151 (petrol, open), the M35 (diesel, duals, troops), the Beetle (no radiator) and the Lada: rounds of every
// kind through every component box, the wheels and the seats from random sides; blasts near and far; leaks, fires,
// overheating, oil starvation, over-revving, drowning a fire, wrecks; crashes and rollovers through onEvent.
import { writeGolden, report, sampler } from '../lib.mjs';
import { FM, DM, SPECS, recordDice } from './_support/wheeled.mjs';

const dice = recordDice(0xda3a);
const R = sampler(0xda3a);
const cases = [];
const KINDS = ['rifle', 'hmg', 'cannon', 'frag', 'other'];
const simState = S => ({
  eng: { running: S.eng.running, seized: S.eng.seized, hydrolock: S.eng.hydrolock, temp: S.eng.temp, oilP: S.eng.oilP, rpm: S.eng.rpm },
  fuelL: S.fuelL, battery: S.battery, inWater: S.inWater, t: S._t, evCool: { ...S._evCool },
  mods: { power: S.mods.power, brake: S.mods.brake, steer: S.mods.steer ?? null, pull: S.mods.pull ?? null, drive: S.mods.drive ?? null },
  wheels: S.wheels.map(W => ({ omega: W.omega, flat: W.ts.flat })),
});
const dmgState = D => { const s = D.state; return { ...s, tyres: s.tyres.map(t => ({ ...t })), seats: s.seats.map(x => ({ ...x })) }; };
const snap = (S, D) => ({ sim: simState(S), dmg: dmgState(D) });

for (const id of ['m151', 'm35', 'beetle', 'lada']) {
  const spec = SPECS[id];
  for (let run = 0; run < 3; run++) {
    const S = FM.createVehicleSim(spec), D = DM.createDamage(spec, S); S.dmg = D;
    const c = { name: `${id}/${run}`, input: { spec: id }, steps: [] }; cases.push(c);
    const call = (name, args, fn) => {
      const before = snap(S, D); dice.take(); S._between.length = 0;
      const ret = fn(); const draws = dice.take();
      c.steps.push({ call: name, args, before, after: snap(S, D), between: S._between.map(e => JSON.parse(JSON.stringify(e))), ret: ret === undefined ? null : ret, draws });
    };
    const comps = Object.entries(D.state && spec.components).filter(([, b]) => b);
    for (let i = 0; i < 70; i++) {
      // the sim side moves on between calls (time, temperature, revs, water, wheel speeds)
      S._t += R.range(0, 3); S.eng.temp = R() < 0.3 ? R.range(90, 135) : R.range(20, 100); S.eng.running = R() < 0.8; S.eng.oilP = R.range(0, 50); S.eng.rpm = R.range(0, 6000);
      S.inWater = R() < 0.1 ? R.range(0.5, 1) : 0; for (const W of S.wheels) W.omega = R.range(-60, 60);
      const k = R();
      if (k < 0.35) {   // a round: at a component, a wheel, a seat or anywhere, from a random side
        const t = R(), tgt = t < 0.5 && comps.length ? (() => { const b = R.pick(comps)[1]; return [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2]; })()
          : t < 0.7 ? (() => { const w = R.pick(spec.wheels); return [w.x, 0.4, w.z]; })() : t < 0.85 ? R.pick(spec.seats).at : [R.range(-1, 1), R.range(0, 2), R.range(-3, 3)];
        const dir = [R.range(-1, 1), R.range(-0.5, 0.5), R.range(-1, 1)], p = [tgt[0] - dir[0] * 3, tgt[1] - dir[1] * 3, tgt[2] - dir[2] * 3];
        if (R() < 0.05) { dir[0] = 0; dir[1] = 0; dir[2] = 1; }
        const kind = R.pick(KINDS);
        call('hit', { p, dir, kind }, () => D.hit(p, dir, kind));
      } else if (k < 0.45) {
        const p = [R.range(-4, 4), R.range(0, 1), R.range(-5, 5)], radius = R.range(2, 8), power = R.range(0.3, 2.5);
        call('blast', { p, radius, power }, () => { D.blast(p, radius, power); });
      } else if (k < 0.5) {
        const i = R.int(0, spec.wheels.length - 1), rate = R.pick([1, 0.04, R.range(0, 0.2)]);
        call('puncture', { i, rate }, () => { D.puncture(i, rate); });
      } else if (k < 0.55) {
        if (R() < 0.5) D.state.fire = R.range(0, 1.2);
        call('extinguish', {}, () => D.extinguish());
      } else if (k < 0.58) {
        const what = R.pick(['all', 'tyres', 'engine']);
        call('repair', { what }, () => { D.repair(what); });
      } else if (k < 0.62) {
        const sid = R.pick(spec.seats).id, on = R() < 0.8;
        call('setOccupant', { id: sid, on }, () => { D.setOccupant(sid, on); });
      } else if (k < 0.72) {   // the sim's own events through onEvent
        const e = R.pick(['impact', 'impact', 'rollover', 'hydrolock', 'scrape']);
        const x = e === 'impact' ? { speed: R.range(0, 30), at: [0, 0, 0], n: [1, 0, 0], id: 'wall', local: R.pick(spec.collide).slice(0, 3) } : e === 'rollover' ? { speed: R.range(0, 20) } : e === 'scrape' ? { speed: 4, at: [0, 0, 0] } : null;
        call('onEvent', { e, x }, () => { S.ev(e, x); });
      } else {   // the per-frame update, with leaks and fires about
        if (R() < 0.3) D.state.fuelLeak = R.range(0, 0.3); if (R() < 0.2) D.state.oilLeak = R.range(0, 0.05); if (R() < 0.2) D.state.coolLeak = R.range(0, 0.05);
        if (R() < 0.15) D.state.fire = R.range(0, 1.45); if (R() < 0.1) D.state.fireT = R.range(0, 80); if (R() < 0.1) D.state.brakeLeak = R.range(0, 0.05);
        if (R() < 0.1) D.state.battery = R.range(0, 0.5); if (R() < 0.05) D.state.engine = R.range(0, 0.05);
        const dt = R.pick([1 / 60, 1 / 30, 0.1, 0.5, 2]);
        call('update', { dt }, () => { D.update(S, dt, {}); });
      }
    }
  }
}
report(writeGolden('ground/damage.json', { module: 'game/js/units/wheeled/vehicledamage.js', seed: 0xda3a, cases }));
