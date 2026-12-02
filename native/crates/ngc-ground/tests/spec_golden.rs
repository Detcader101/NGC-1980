//! The wheeled vehicle tables and prepareSpec against the JS: native/golden/ground/specs.json
//! (exporter: tools/golden/ground/specs.mjs). Only `+ - * / sqrt` here, so EXACT, except the spring rates
//! (`(2 * Math.PI * freq) ** 2`: pow) and what follows from them.
#![recursion_limit = "256"]

mod common;

use common::compare_tree;
use ngc_golden::{Acc, Golden, Tol, Value};
use ngc_ground::wheeled::spec::{self, Diff, Driven, Front, Park, Spec};
use ngc_ground::wheeled::vehiclefm::prepare_spec;
use serde_json::json;

fn on(x: Option<f64>) -> Value {
    x.map_or(Value::Null, Value::from)
}

fn spec_json(s: &Spec) -> Value {
    let e = &s.engine;
    json!({
        "mass": s.mass, "cg": s.cg,
        "dims": { "L": s.dims.l, "W": s.dims.w, "H": s.dims.h, "wheelbase": s.dims.wheelbase, "track": s.dims.track, "clearance": s.dims.clearance, "box": s.dims.box_ },
        "axles": s.axles.iter().map(|a| json!({ "z": a.z, "wheels": a.wheels, "solid": a.solid, "freq": a.freq, "bump": a.bump, "droop": a.droop, "zeta": a.zeta,
            "rc": a.rc, "camber0": on(a.camber0), "camberGain": on(a.camber_gain), "toeGain": on(a.toe_gain), "arb": on(a.arb),
            "driven": a.driven.map(|d| if d == Driven::F { "F" } else { "R" }), "final": if a.final_.is_nan() { Value::Null } else { Value::from(a.final_) },
            "diff": a.diff.map(|d| match d { Diff::Open => "open", Diff::Locked => "locked", Diff::Lockable => "lockable" }), "bogie": a.bogie })).collect::<Vec<_>>(),
        "bogiePairs": s.bogie_pairs,
        "wheels": s.wheels.iter().map(|w| json!({ "id": w.id, "x": w.x, "z": w.z, "axle": w.axle, "tyre": w.tyre, "steer": w.steer, "front": w.front, "dual": w.dual })).collect::<Vec<_>>(),
        "steer": { "max": s.steer_max, "ackermann": on(s.steer_ackermann), "zRef": s.steer_zref, "turns": s.steer_turns },
        "engine": { "diesel": e.diesel, "curve": e.curve, "installed": on(e.installed),
            "turbo": e.turbo.as_ref().map(|t| json!({ "rpm0": t.rpm0, "rpm1": t.rpm1, "lag": t.lag, "na": t.na })), "governor": e.governor,
            "fric": e.fric, "inertia": e.inertia, "idle": e.idle, "stall": e.stall, "redline": e.redline, "idleThr": e.idle_thr, "idleGain": e.idle_gain, "idleMax": e.idle_max,
            "starter": { "torque": e.starter.torque, "rpm": e.starter.rpm, "catch": e.starter.catch, "crankTime": on(e.starter.crank_time) },
            "clutchCap": e.clutch_cap, "etaInd": e.eta_ind, "oilPsi": e.oil_psi, "oilRpm": e.oil_rpm },
        "gearbox": { "ratios": s.gearbox.ratios, "reverse": s.gearbox.reverse, "synchro": s.gearbox.synchro },
        "transfer": { "high": s.transfer.high, "low": on(s.transfer.low),
            "front": match s.transfer.front { Front::PartTime => "parttime", Front::Full => "full", Front::Sprag => "sprag", Front::None => "none" }, "lowLocks": s.transfer.low_locks },
        "drive": { "gbI": s.drive.gb_i, "propI": s.drive.prop_i, "loss": on(s.drive.loss), "spinLoss": s.drive.spin_loss, "spragLead": on(s.drive.sprag_lead) },
        "brakes": { "front": s.brakes.front, "rear": s.brakes.rear, "park": if s.brakes.park == Park::Rear { "rear" } else { "prop" }, "parkT": s.brakes.park_t,
            "air": s.brakes.air.as_ref().map(|a| json!({ "max": a.max, "warn": a.warn, "fill": a.fill, "use": a.use_ })) },
        "cda": s.cda, "fuel": { "capacity": s.fuel_capacity, "diesel": s.diesel_fuel }, "volts": on(s.volts),
        "cooling": s.cooling.as_ref().map(|c| json!({ "thermostat": c.thermostat, "heatFrac": c.heat_frac, "UA": c.ua, "heatCap": c.heat_cap })),
        "water": { "ford": s.water.ford, "kit": s.water.kit, "kitFord": if s.water.kit_ford.is_nan() { Value::Null } else { Value::from(s.water.kit_ford) }, "sealed": s.water.sealed,
            "intake": s.water.intake, "kitIntake": if s.water.kit_intake[0].is_nan() { Value::Null } else { json!(s.water.kit_intake) }, "ignition": s.water.ignition,
            "points": s.water.points, "vol": s.water.vol, "hullH": s.water.hull_h, "area": s.water.area },
        "hull": s.hull, "collide": s.collide,
        "seats": s.seats.iter().map(|x| json!({ "id": x.id, "role": x.role, "at": x.at, "eye": x.eye })).collect::<Vec<_>>(),
        "components": s.components.iter().map(|(n, b)| json!({ "name": n, "box": b })).collect::<Vec<_>>(),
        "cargoAt": s.cargo_at, "payloadXc": on(s.payload_xc),
        "published": { "vmax": s.published.vmax, "range": on(s.published.range), "turnCircle": on(s.published.turn_circle), "ford": s.published.ford },
    })
}

#[test]
fn spec_golden() {
    let g = Golden::load("ground/specs.json");
    let mut tables = Acc::new("m151.js / m35.js / civilian.js tables", Tol::EXACT);
    let mut prep = Acc::new("vehiclefm.js prepareSpec", Tol::DEFAULT);
    for c in g.cases() {
        let id = c["name"].as_str().unwrap();
        let s = spec::by_id(id);
        compare_tree(&mut tables, &spec_json(&s), &c["output"]["spec"], id, &[]);
        let p = prepare_spec(&s);
        let got = json!({ "axleLoad": p.axle_load, "wheelLoad": p.wheel_load, "mUns": p.m_uns, "cgS": p.cg_s, "I": p.i, "nNodes": p.n_nodes,
            "wk": p.wk.iter().map(|k| json!({ "k": k.k, "travel": k.travel, "s0": k.s0, "sFree": k.s_free, "cb": k.cb, "cr": k.cr, "kbs": k.kbs, "cbs": k.cbs,
                "mu": k.mu, "kt": k.kt, "ct": k.ct, "penMax": k.pen_max, "pen0": k.pen0, "r": k.r, "yTop": k.y_top, "arb": k.arb,
                "T": { "kz": k.t.kz, "Fz0": k.t.fz0, "I": k.t.i, "w": k.t.w } })).collect::<Vec<_>>() });
        compare_tree(&mut prep, &got, &c["output"]["prep"], id, &[]);
    }
    let ok = [tables.report(), prep.report()];
    assert!(ok.iter().all(|&b| b));
}
