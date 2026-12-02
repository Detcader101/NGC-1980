//! tools/wheeleddmgbench.mjs ported whole: the wheeled vehicles' component damage on the vehicle sim (the steering
//! gear, the brake lines, the gearbox, the radiator, a tyre, the motor-pool repair), each hit by a round through its
//! place and its effect checked. The bench's dice are sim/damagecore.js `seeded(5)` (mulberry32): the same here, so
//! the printed numbers are Node's.
#![recursion_limit = "512"]

mod common;

use common::{Bench, FnEnv, fx, put};
use ngc_core::jsmath;
use ngc_ground::wheeled::damage::Damage;
use ngc_ground::wheeled::driver::{Driver, Input, Mode};
use ngc_ground::wheeled::spec::{self, Spec};
use ngc_ground::wheeled::vehiclefm::{Ctl, ResetOpts, SimOpts, VehicleSim, seeded_rnd};
use std::rc::Rc;

const G: f64 = 9.80665;
const DT: f64 = 1.0 / 120.0;

struct V {
    s: VehicleSim,
    d: Driver,
    env: FnEnv,
}
fn make(sp: &Rc<Spec>) -> V {
    // createVehicleSim's own Math.random is never drawn here (no water); the damage model gets seeded(5)
    let mut s = VehicleSim::new(sp.clone(), SimOpts::default(), seeded_rnd(1));
    let mut d = Driver::new(sp.clone(), Mode::Auto);
    s.reset([0.0; 3], 0.0, &ResetOpts { running: Some(true), ..ResetOpts::default() });
    s.dmg = Some(Box::new(Damage::new(sp.clone(), seeded_rnd(5))));
    d.reset(&s);
    V { s, d, env: FnEnv::new(G, |_x, _z, o| put(o, 0.0, 0.0, 1.0, 0.0, 0)) }
}
enum In {
    Raw(Ctl),
    D(Input),
}
fn run(v: &mut V, t: f64, mut input: impl FnMut(&VehicleSim) -> In, mut probe: impl FnMut(&VehicleSim) -> bool) {
    let n = jsmath::round(t / DT) as i64;
    for _ in 0..n {
        let c = match input(&v.s) {
            In::Raw(c) => c,
            In::D(i) => v.d.update(&v.s, &i, DT).clone(),
        };
        v.s.step(DT, &c, &mut v.env);
        if !probe(&v.s) {
            break;
        }
    }
}
fn go(_: &VehicleSim) -> bool {
    true
}
fn brake0() -> In {
    In::D(Input::default())
}
/// a round straight through a box's centre from the left (model frame)
fn through(b: &[f64; 6]) -> ([f64; 3], [f64; 3]) {
    let c = [(b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0, (b[2] + b[5]) / 2.0];
    ([-3.0, c[1], c[2]], [1.0, 0.0, 0.0])
}
fn comps_of(sp: &Spec) -> ([f64; 6], [f64; 6]) {
    let e = sp.components.iter().find(|(n, _)| *n == "engine").unwrap().1.unwrap();
    (
        [e[0] - 0.12, e[1] - 0.05, e[2], e[0] + 0.2, e[1] + 0.25, e[2] + 0.3],
        [e[0] - 0.05, e[1], e[5] - 0.05, e[0] + 0.25, e[1] + 0.3, e[5] + 0.25],
    )
}

#[test]
fn wheeleddmgbench() {
    let mut b = Bench::new();
    for (sp, nm) in [(Rc::new(spec::m151()), "M151A2"), (Rc::new(spec::m35()), "M35A2")] {
        println!("\n--- {nm} ---");
        let (steering, brakes) = comps_of(&sp);
        {
            let mut v = make(&sp);
            run(&mut v, 1.0, |_| brake0(), go);
            let mut hits = Vec::new();
            let mut i = 0;
            while i < 4 && v.s.dmg.as_ref().unwrap().state.steering > 0.6 {
                let (p, d) = through(&steering);
                hits = v.s.with_dmg(|dm, s| dm.hit(s, &p, &d, "hmg")).unwrap();
                i += 1;
            }
            let st = v.s.dmg.as_ref().unwrap().state.steering;
            b.check(
                &format!("{nm}: a .50 through the steering gear damages it"),
                st < 0.9,
                &format!("steering {}  ({})", fx(st, 2), hits.join(",")),
                "",
            );
            {
                let d = v.s.dmg.as_mut().unwrap();
                d.state.steering = 0.2;
                d.state.pull = 0.12;
            }
            run(&mut v, 0.2, |_| brake0(), go);
            let (ms, mp) = (v.s.mods.steer.unwrap(), v.s.mods.pull);
            b.check(
                &format!("{nm}: steering at 20 %: less lock and a pull (mods)"),
                ms < 0.6 && mp.abs() > 0.05,
                &format!("steer x{}, pull {}", fx(ms, 2), fx(mp, 2)),
                "",
            );
            let mut a = make(&sp);
            let mut bb = make(&sp);
            {
                let d = bb.s.dmg.as_mut().unwrap();
                d.state.steering = 0.2;
                d.state.pull = 0.12;
            }
            for v in [&mut a, &mut bb] {
                run(
                    v,
                    12.0,
                    |s| In::D(Input { throttle: if s.kmh < 30.0 { 0.5 } else { 0.1 }, steer: 0.0, ..Input::default() }),
                    go,
                );
            }
            b.check(
                &format!("{nm}: hands off with a damaged steering gear she wanders off line"),
                bb.s.pos[0].abs() > a.s.pos[0].abs() + 1.0,
                &format!("lateral {} m vs {} m", fx(bb.s.pos[0], 1), fx(a.s.pos[0], 1)),
                "",
            );
        }
        {
            let mut v = make(&sp);
            run(&mut v, 0.5, |_| brake0(), go);
            let (p, d) = through(&brakes);
            v.s.with_dmg(|dm, s| dm.hit(s, &p, &d, "cannon"));
            let leak = v.s.dmg.as_ref().unwrap().state.brake_leak;
            b.check(
                &format!("{nm}: a 20 mm round through the master cylinder: the brakes leak"),
                leak > 0.0,
                &format!("leak {}/s", fx(leak, 3)),
                "",
            );
            run(&mut v, 40.0, |_| brake0(), go);
            b.check(
                &format!("{nm}: 40 s later: NO BRAKES (mods.brake <= 0.45)"),
                v.s.mods.brake <= 0.45,
                &format!("brake x{}", ngc_core::jsutil::js_num_str(v.s.mods.brake)),
                "",
            );
            let stop = |brakes: Option<f64>| {
                let mut v = make(&sp);
                if let Some(x) = brakes {
                    v.s.dmg.as_mut().unwrap().state.brakes = x;
                }
                run(
                    &mut v,
                    10.0,
                    |s| In::D(Input { throttle: if s.kmh < 40.0 { 0.8 } else { 0.2 }, ..Input::default() }),
                    go,
                );
                let z0 = v.s.pos[2];
                run(
                    &mut v,
                    20.0,
                    |_| {
                        In::Raw(Ctl {
                            throttle: 0.0,
                            brake: 1.0,
                            clutch: Some(1.0),
                            gear: 0.0,
                            steer: 0.0,
                            ..Ctl::default()
                        })
                    },
                    |s| s.speed.abs() > 0.1,
                );
                (v.s.pos[2] - z0).abs()
            };
            let (d0, d1) = (stop(None), stop(Some(0.3)));
            b.check(
                &format!("{nm}: one circuit left: stopping distance from ~40 km/h grows"),
                d1 > d0 * 1.25,
                &format!("{} m -> {} m", fx(d0, 1), fx(d1, 1)),
                "",
            );
        }
        {
            let mut v = make(&sp);
            v.s.dmg.as_mut().unwrap().state.gearbox = 0.0;
            run(&mut v, 8.0, |_| In::D(Input { throttle: 0.8, ..Input::default() }), go);
            b.check(
                &format!("{nm}: gearbox wrecked: the engine runs, nothing is driven"),
                v.s.kmh < 2.0 && v.s.eng.running,
                &format!("{} km/h", fx(v.s.kmh, 1)),
                "",
            );
        }
        {
            let mut v = make(&sp);
            let rad = sp.components.iter().find(|(n, _)| *n == "radiator").unwrap().1.unwrap();
            let (p, d) = through(&rad);
            v.s.with_dmg(|dm, s| dm.hit(s, &p, &d, "hmg"));
            v.s.with_dmg(|dm, s| dm.puncture(s, 0, 1.0));
            let st = &v.s.dmg.as_ref().unwrap().state;
            b.check(
                &format!("{nm}: radiator holed -> coolant leak; a tyre blown"),
                st.cool_leak > 0.0 && st.tyres[0].blown,
                "",
                "",
            );
            {
                let d = v.s.dmg.as_mut().unwrap();
                d.state.steering = 0.1;
                d.state.brakes = 0.1;
                d.state.brake_leak = 0.05;
            }
            v.s.with_dmg(|dm, s| dm.repair(s, "all"));
            let st = &v.s.dmg.as_ref().unwrap().state;
            b.check(
                &format!("{nm}: motor pool repair: steering, brakes, coolant, tyres back"),
                st.steering == 1.0
                    && st.brakes == 1.0
                    && st.brake_leak == 0.0
                    && !st.tyres[0].blown
                    && st.cool_leak == 0.0,
                "",
                "",
            );
        }
    }
    b.done();
}
