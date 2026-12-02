//! The AH-1T SeaCobra model (`ngc_air::ah1t`, a native unit): its figures against the model crate's, the engine's
//! start and an engine failure, and the validation bench's pass count (examples/validate/ah1t.rs; findings/
//! native-dyn.md).
#[path = "../examples/validate/table.rs"]
#[allow(dead_code)]
mod table;
pub use table::{Row, Tol};
#[path = "../examples/validate/ah1t.rs"]
#[allow(dead_code)]
mod bench;

use ngc_air::ah1t::{Ah1tSim, Stores, Tune, fig as U};
use ngc_air::huey::{Air, Ctl, Env};
use ngc_core::three::Vector3;
use ngc_models_air::ah1tmodel::ah1t as M;

#[test]
fn figures_are_the_models() {
    assert_eq!(U::R, M::R);
    assert_eq!(U::CHORD, M::CHORD);
    assert_eq!(U::OMEGA, M::OMEGA);
    // the tail rotor hub: the model frame (x right, y up, z aft) about the CG, in FRD
    let fr = [-(M::TR_HUB[2] - U::CG_MODEL[2]), M::TR_HUB[0] - U::CG_MODEL[0], -(M::TR_HUB[1] - U::CG_MODEL[1])];
    for i in 0..3 {
        assert!((fr[i] - U::TR_HUB[i]).abs() < 0.01, "TR_HUB[{i}] {} vs {}", U::TR_HUB[i], fr[i]);
    }
    assert!((-(M::HUB_Y - U::CG_MODEL[1]) - U::HUB[2]).abs() < 0.01);
    assert!((U::TR_R - M::TR_R).abs() < 1e-12);
    // the skids under the CG: the model's ground line
    assert!((-(M::GROUND - U::CG_MODEL[1]) - U::SKID_Z).abs() < 0.01);
}

fn ground() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: &|_, _| false, surf_vel: None, mods: None, fuel: None, ext: None }
}

/// Cold and dark on the ground: starter, light-off, both sections governing 100 % Nr; collective down, she stays
/// down.
#[test]
fn cold_start_to_governed() {
    let mut h = Ah1tSim::new(9.81, Tune::new(Air::standard(0.0, 0.0), Stores::Rockets));
    h.reset(Vector3::new(0.0, U::SKID_Z, 0.0), 0.0, true, -1.0);
    let env = ground();
    let mut c = Ctl { coll: 0.0, throttle: 0.15, starter: true, ..Ctl::default() };
    let mut lit = 0;
    for i in 0..(120 * 60) {
        if i == 40 * 60 {
            c.starter = false;
            c.throttle = 1.0;
        }
        h.step(1.0 / 60.0, &c, &env);
        lit += h.events.iter().filter(|e| e.e == ngc_air::huey::EventKind::Lightoff).count();
    }
    assert_eq!(lit, 2, "both sections light");
    assert!((h.rpm() - 1.0).abs() < 0.02, "governed: {}", h.rpm());
    assert!(h.landed && h.pos.y < U::SKID_Z + 0.1, "on the ground");
    assert!(h.run == [true, true]);
}

/// At 70 KTAS (the bottom of the power curve), 11,000 lb, engine 2 fails: engine 1 takes the load on its own (its
/// gauge past the 35 % single-engine continuous figure of fig. 11-5), the rotor stays governed. (One section cannot
/// hold her in the hover at these weights: fig. 11-17.)
#[test]
fn one_engine_carries_the_bucket() {
    let v = 70.0 / 1.94384;
    let mut h = bench::sim(0.0, 15.0, Stores::Tow8, 11000.0, v);
    let mut p = bench::Pilot::new(v, bench::Coll::Vz(0.0));
    let r0 = bench::fly(&mut h, &mut p, 20.0, true);
    h.engine_fail[1] = true;
    let r1 = bench::fly(&mut h, &mut p, 30.0, true);
    assert!(!h.run[1] && h.run[0]);
    assert!((r1.rpm - 1.0).abs() < 0.03, "rpm {}", r1.rpm);
    assert!((r1.torque - r0.torque).abs() < 0.08 * r0.torque, "the same torque {} -> {}", r0.torque, r1.torque);
    assert!(h.torque_sec[0] > 35.0 && h.torque_sec[1] == 0.0, "{:?}", h.torque_sec);
}

/// The SCAS damps: a pitch-rate disturbance in the hover dies faster with it on.
#[test]
fn scas_damps_pitch() {
    let peak = |on: bool| {
        let mut h = bench::sim(0.0, 15.0, Stores::Tow8, 11000.0, 0.0);
        let mut p = bench::Pilot::new(0.0, bench::Coll::Vz(0.0));
        let _ = bench::fly(&mut h, &mut p, 20.0, true);
        h.scas.on = [on; 3];
        let c = p.ctl;
        h.w.x += 0.3;
        let env = bench::sea();
        let mut s = 0.0;
        for _ in 0..120 {
            h.step(1.0 / 60.0, &c, &env);
            s += h.w.x.abs();
        }
        s
    };
    assert!(peak(true) < peak(false), "SCAS on {} off {}", peak(true), peak(false));
}

/// The bench's rows (examples/validate/ah1t.rs): 37 of 40 pass at head (the three failures are in the findings).
#[test]
fn validation_rows() {
    let rows = bench::rows();
    let pass = rows.iter().filter(|r| r.pass()).count();
    for r in &rows {
        if !r.pass() {
            eprintln!("FAIL {} {} publ {} model {:?}", r.id, r.cond, r.publ, r.model);
        }
    }
    assert_eq!(rows.len(), 40);
    assert!(pass >= 37, "{pass} / {} pass", rows.len());
    for id in
        ["hov.oge.4000", "lvl.mcp.cl.0", "lvl.mcp.cl.8000", "lvl.br.4000", "lvl.end.4000", "se.min", "clb.ceiling"]
    {
        assert!(rows.iter().any(|r| r.id == id && r.pass()), "{id}");
    }
}
