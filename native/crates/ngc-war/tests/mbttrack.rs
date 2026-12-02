//! The seized MBTs' trackfm parameter sets and the road routes against the JS: native/golden/war/mbttrack.json
//! (tools/golden/war/mbttrack.mjs). Every field mbttrack.js sets or derives on the M60A3's clone; roadRoute and
//! routeTarget on the bench's T junction and random graphs. Only + - * / sqrt and one sine (the sprocket radius).
#![recursion_limit = "512"]
mod common;

use common::Acc;
use common::jsoncmp::cmp;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_ground::armor::params::TrackSpec;
use ngc_war::groundwar::mbttrack::{Node, Road, RouteOpts, road_route, route_target, track_params};
use serde_json::json;

fn spec_json(p: &TrackSpec) -> Value {
    let t = &p.track;
    let e = &p.engine;
    let tr = &p.trans;
    let h = &p.hull;
    let engine = json!({ "IDLE": e.idle, "GOV": e.gov, "CUTOFF": e.cutoff, "STALL_RPM": e.stall_rpm, "LIGHT_RPM": e.light_rpm,
        "CURVE": e.curve, "FRICTION": e.friction, "J": e.j, "KGOV": e.kgov, "TAU": e.tau, "STARTER": e.starter,
        "STARTER_RPM": e.starter_rpm, "CRANK_T": e.crank_t, "FAN_W": e.fan_w, "SFC": e.sfc, "IDLE_FUEL": e.idle_fuel,
        "FUEL_DENS": e.fuel_dens });
    let trans = json!({ "ranges": tr.ranges.iter().map(|r| json!([r.name, r.ratio, r.auto])).collect::<Vec<_>>(), "AUTO": tr.auto,
        "UP_RPM": tr.up_rpm, "DOWN_RPM": tr.down_rpm, "FINAL": tr.final_,
        "LOCKUP": tr.lockup.as_ref().map(|l| json!({ "ranges": l.ranges, "SR": l.sr, "ON_RPM": l.on_rpm, "OFF_RPM": l.off_rpm, "CAP": l.cap })),
        "J_TURBINE": tr.j_turbine, "TURB_DRAG": tr.turb_drag, "CLUTCH_CAP": tr.clutch_cap, "SHIFT_T": tr.shift_t, "BRAKE": tr.brake,
        "STEER": [tr.steer.ref_input, tr.steer.k, tr.steer.pivot, tr.steer.cap] });
    let hull = json!({ "CLEAR": h.clear, "K": h.k, "C": h.c, "INTAKE_Y": h.intake_y, "INTAKE_Z": h.intake_z, "DECK_Y": h.deck_y,
        "DECK_Z": h.deck_z,
        "PROBES": h.probes.iter().map(|q| json!([q.name, q.p[0], q.p[1], q.p[2], q.n[0], q.n[1], q.n[2], q.mu, q.k, q.c])).collect::<Vec<_>>(),
        "COLS": h.cols.iter().map(|c| json!([c.x, c.z, c.ax, c.az, c.y0, c.y1])).collect::<Vec<_>>() });
    json!({ "MASS": p.mass, "CG": p.cg, "I": p.i, "FUEL_L": p.fuel_l, "AERO_CDA": p.aero_cda,
        "TRACK": { "GAUGE": t.gauge, "WIDTH": t.width, "PITCH": t.pitch, "SHOES": t.shoes, "THICK": t.thick, "WHEEL_R": t.wheel_r,
            "CONTACT": t.contact, "WHEELS": t.wheels, "FRONT": [t.front.z, t.front.y, t.front.r], "REAR": [t.rear.z, t.rear.y, t.rear.r],
            "SPROCKET_R": t.sprocket_r, "J_SPROCKET": t.j_sprocket },
        "SUSP": { "K": p.susp.k, "C": p.susp.c, "LOADF": p.susp.loadf, "REBOUND": p.susp.rebound, "BUMP": p.susp.bump },
        "ENGINE": engine, "CONV": { "KF": p.conv.kf, "STALL_TR": p.conv.stall_tr, "COUPLING": p.conv.coupling, "OVERRUN": p.conv.overrun },
        "TRANS": trans, "HULL": hull, "SWIMS": p.water.swims })
}

fn graph_of(v: &Value) -> (Vec<Road>, Vec<Node>) {
    let roads = v["roads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Road {
            id: r["id"].as_f64().unwrap(),
            xs: f64s(&r["xs"]),
            zs: f64s(&r["zs"]),
            s: f64s(&r["s"]),
            len: r["len"].as_f64().unwrap(),
            junctions: r["junctions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|j| (j[0].as_f64().unwrap(), j[1].as_f64().unwrap(), j[2].as_bool().unwrap()))
                .collect(),
        })
        .collect();
    let nodes = v["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| Node {
            roads: n.as_array().unwrap().iter().map(|q| (q[0].as_f64().unwrap(), q[1].as_bool().unwrap())).collect(),
        })
        .collect();
    (roads, nodes)
}
fn route_json(r: Option<Vec<[f64; 2]>>) -> Value {
    r.map_or(Value::Null, |r| json!(r))
}

#[test]
fn specs_and_routes_match() {
    let g = Golden::load("war/mbttrack.json");
    let mut acc = Acc::new("mbttrack (parameter sets, road routes)", Tol::EXACT);
    let mut trig = Acc::new("mbttrack (downstream of sin: the sprocket radius)", Tol::DEFAULT);
    let specs = g.case("specs");
    for id in ["m1a2", "t90m"] {
        let mut got = spec_json(&track_params(id).unwrap());
        let mut want = specs["output"][id].clone();
        // (JS `SUSP.K` is one rate, read as `K[i] ?? K`; the port's spec lists it per station)
        let nw = want["TRACK"]["WHEELS"].as_array().unwrap().len();
        let k0 = want["SUSP"]["K"][0].clone();
        want["SUSP"]["K"] = Value::Array(vec![k0; nw]);
        let (gs, ws) = (got["TRACK"]["SPROCKET_R"].take(), want["TRACK"]["SPROCKET_R"].take());
        trig.val(gs.as_f64().unwrap(), &ws, || format!("{id} sprocket radius"));
        cmp(&mut acc, &got, &want, id);
    }
    let bench = g.case("bench");
    let (roads, nodes) = graph_of(&bench["input"]);
    let o = RouteOpts::default();
    cmp(
        &mut acc,
        &route_json(road_route(&roads, &nodes, -190.0, 15.0, 10.0, -195.0, o)),
        &bench["output"]["routes"][0],
        "bench 0",
    );
    cmp(
        &mut acc,
        &route_json(road_route(&roads, &nodes, -190.0, 300.0, 10.0, -195.0, o)),
        &bench["output"]["routes"][1],
        "bench 1",
    );
    for c in g.cases().filter(|c| c["name"] != "specs" && c["name"] != "bench") {
        let name = c["name"].as_str().unwrap();
        let (roads, nodes) = graph_of(&c["input"]);
        for (k, q) in c["output"]["routes"].as_array().unwrap().iter().enumerate() {
            let a = f64s(&q["a"]);
            let oo = &q["o"];
            let d = RouteOpts::default();
            let o = RouteOpts {
                max_off: oo["maxOff"].as_f64().unwrap_or(d.max_off),
                step: oo["step"].as_f64().unwrap_or(d.step),
                only_if_shorter: oo["onlyIfShorter"].as_bool().unwrap_or(false),
                detour: oo["detour"].as_f64().unwrap_or(d.detour),
            };
            let route = road_route(&roads, &nodes, a[0], a[1], a[2], a[3], o);
            cmp(&mut acc, &route_json(route.clone()), &q["route"], &format!("{name} {k} route"));
            if let Some(route) = route {
                let mut st = 0usize;
                for w in q["walk"].as_array().unwrap() {
                    let wv = f64s(w);
                    let t = route_target(&route, &mut st, wv[0], wv[1], wv[2]);
                    acc.eq(st, wv[3] as usize, || format!("{name} {k} walk index"));
                    acc.num(t[0], wv[4], || format!("{name} {k} walk"));
                    acc.num(t[1], wv[5], || format!("{name} {k} walk"));
                }
            }
        }
    }
    let ok = acc.report() & trig.report();
    assert!(ok);
}
