//! ngc-world's air base and rawH against the JS: native/golden/world/airbase.json (exporter:
//! tools/golden/world/airbase.mjs), and the ground checks of tools/airbasebench.mjs.

use ngc_golden::{Golden, Tol, Value, compare, f64s, pairs};
use ngc_world::airbase::{AB_SLOTS, Airbase, Site, ab, make_layout, plan_airbase};
use ngc_world::{BOUND, airbase, raw_h, wild_h};

fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

/// The layout's tables against the JS. Search and layout use only `+ - * /`, sqrt and round except the glide path's
/// tan and the yaw's atan2: everything is expected bit-identical (EXACT); endObst and yaw get the default tolerance.
fn check_site(tag: &str, l: &Airbase, o: &Value) {
    let ex = |name: &str, got: f64, want: &Value| {
        compare(&format!("{tag}.{name}"), &[got], &[want.as_f64().unwrap()], Tol::EXACT).assert_ok();
    };
    ex("x", l.x, &o["x"]);
    ex("z", l.z, &o["z"]);
    ex("ax", l.ax, &o["ax"]);
    ex("az", l.az, &o["az"]);
    ex("nx", l.nx, &o["nx"]);
    ex("nz", l.nz, &o["nz"]);
    ex("E", l.e, &o["E"]);
    compare(&format!("{tag}.yaw"), &[l.yaw], &[o["yaw"].as_f64().unwrap()], Tol::DEFAULT).assert_ok();
    assert_eq!(l.label, o["label"].as_str().unwrap(), "{tag}: label");
    if !o["edge"].as_str().unwrap().is_empty() {
        // the score has the approach (tan inside) in it
        compare(&format!("{tag}.score"), &[l.site.score], &[o["score"].as_f64().unwrap()], Tol::DEFAULT).assert_ok();
        assert_eq!(l.site.edge.to_string(), o["edge"].as_str().unwrap());
        assert_eq!(l.site.perp, o["perp"].as_bool().unwrap());
        ex("d", l.site.d, &o["d"]);
        ex("t", l.site.t, &o["t"]);
        compare(&format!("{tag}.endObst"), &l.site.end_obst.unwrap(), &f64s(&o["endObst"]), Tol::DEFAULT).assert_ok();
    }
    let paved: Vec<f64> = l.paved.iter().flat_map(|p| [p.1, p.2, p.3, p.4]).collect();
    let want: Vec<f64> = o["paved"].as_array().unwrap().iter().flat_map(f64s).collect();
    compare(&format!("{tag}.paved"), &paved, &want, Tol::EXACT).assert_ok();
    let kinds: Vec<String> = l.paved.iter().map(|p| p.0.name().to_string()).collect();
    assert_eq!(kinds, strs(&o["pavedKind"]));
    compare(&format!("{tag}.connectors"), &l.connectors, &f64s(&o["connectors"]), Tol::EXACT).assert_ok();
    let ends: Vec<f64> = l.ends.iter().flat_map(|e| [e.dir, e.u, e.num as f64, e.obst]).collect();
    let want: Vec<f64> = o["ends"].as_array().unwrap().iter().flat_map(f64s).collect();
    compare(&format!("{tag}.ends"), &ends, &want, Tol::DEFAULT).assert_ok();
}

fn check_queries(tag: &str, l: &Airbase, c: &Value) {
    let i = &c["input"];
    let o = &c["output"];
    let pts = pairs(&i["xz"]);
    let (hs, ms, rs) = (f64s(&i["h"]), f64s(&i["m"]), f64s(&i["r"]));
    let got: Vec<f64> = pts.iter().zip(&hs).map(|(p, &h)| l.h(p[0], p[1], h)).collect();
    compare(&format!("{tag}.H"), &got, &f64s(&o["H"]), Tol::EXACT).assert_ok();
    let got: Vec<f64> = pts.iter().zip(&ms).map(|(p, &m)| l.keep(p[0], p[1], m) as u8 as f64).collect();
    compare(&format!("{tag}.keep"), &got, &f64s(&o["keep"]), Tol::EXACT).assert_ok();
    let got: Vec<f64> = pts
        .iter()
        .flat_map(|p| {
            let q = l.to_l(p[0], p[1]);
            [q.0, q.1]
        })
        .collect();
    let want: Vec<f64> = pairs(&o["toL"]).iter().flatten().copied().collect();
    compare(&format!("{tag}.toL"), &got, &want, Tol::EXACT).assert_ok();
    let loc = pairs(&o["toL"]);
    let got: Vec<f64> = loc
        .iter()
        .flat_map(|q| {
            let w = l.to_w(q[0], q[1]);
            [w.0, w.1]
        })
        .collect();
    let want: Vec<f64> = pairs(&o["toW"]).iter().flatten().copied().collect();
    compare(&format!("{tag}.toW"), &got, &want, Tol::EXACT).assert_ok();
    let got: Vec<f64> = pairs(&i["dir"]).iter().map(|d| l.yaw_of(d[0], d[1])).collect();
    compare(&format!("{tag}.yawOf"), &got, &f64s(&o["yawOf"]), Tol::DEFAULT).assert_ok();
    let got: Vec<String> =
        pts.iter().zip(&rs).map(|(p, &r)| l.on_pavement(p[0], p[1], r).map_or("", |k| k.name()).to_string()).collect();
    assert_eq!(got, strs(&o["onPavement"]), "{tag}: onPavement");
    let got: Vec<f64> = pts.iter().zip(&rs).map(|(p, &r)| l.on_runway(p[0], p[1], r) as u8 as f64).collect();
    compare(&format!("{tag}.onRunway"), &got, &f64s(&o["onRunway"]), Tol::EXACT).assert_ok();
    let got: Vec<String> =
        pts.iter().zip(&rs).map(|(p, &r)| l.hit_building(p[0], p[1], r).map_or("", |h| h.id()).to_string()).collect();
    assert_eq!(got, strs(&o["hitBuilding"]), "{tag}: hitBuilding");
    let mut got = Vec::new();
    let mut keys = Vec::new();
    for s in &AB_SLOTS {
        for (ramp, w) in [(false, "park"), (true, "ramp")] {
            let p = l.spot(s.key, ramp).unwrap();
            got.extend([p.x, p.z, p.y, p.yaw]);
            keys.push(format!("{}/{}", s.key, w));
        }
    }
    assert_eq!(keys, strs(&o["spotKey"]));
    let want: Vec<f64> = o["spot"].as_array().unwrap().iter().flat_map(f64s).collect();
    compare(&format!("{tag}.spot"), &got, &want, Tol::DEFAULT).assert_ok();
}

#[test]
fn airbase_matches() {
    let g = Golden::load("world/airbase.json");
    let a = airbase();
    check_site("AIRBASE", a, &g.case("AIRBASE")["output"]);
    check_queries("AIRBASE", a, g.case("queries/AIRBASE"));

    let east = plan_airbase(&wild_h, BOUND, (1690.0, -1450.0), "EASTGATE");
    check_site("east", &east, &g.case("plan/east")["output"]);
    check_queries("east", &east, g.case("queries/east"));

    let i = &g.case("layout/fixed")["input"];
    let f = |k: &str| i[k].as_f64().unwrap();
    let s = Site {
        x: f("x"),
        z: f("z"),
        ax: f("ax"),
        az: f("az"),
        nx: f("nx"),
        nz: f("nz"),
        e: f("E"),
        score: 0.0,
        edge: ' ',
        perp: false,
        d: 0.0,
        t: 0.0,
        end_obst: None,
    };
    let fixed = make_layout(s, "FIXED");
    check_site("fixed", &fixed, &g.case("layout/fixed")["output"]);
    check_queries("fixed", &fixed, g.case("queries/fixed"));

    let o = &g.case("AB")["output"];
    for (k, v) in [
        ("RWY_L", ab::RWY_L),
        ("RWY_W", ab::RWY_W),
        ("OVR", ab::OVR),
        ("TWY_W", ab::TWY_W),
        ("TWY_V", ab::TWY_V),
        ("APRON_V0", ab::APRON_V0),
        ("ALS", ab::ALS),
        ("EDGE_LT", ab::EDGE_LT),
    ] {
        assert_eq!(v.to_bits(), o[k].as_f64().unwrap().to_bits(), "AB.{k}");
    }
}

/// rawH: the zone grid (f32, bilinear) inside ZONE_E - 5, wildH with the field outside. wildH has sines in it.
#[test]
fn raw_h_matches() {
    let g = Golden::load("world/airbase.json");
    let c = g.case("rawH");
    let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| raw_h(p[0], p[1])).collect();
    compare("rawH", &got, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();
}

/// tools/airbasebench.mjs, the ground part (1. and the keep-out of 2. for what the ground decides): flat to the
/// centimetre on every paved surface, the natural ground past the blend, outside the zone, an approach clear.
#[test]
fn airbase_bench_ground() {
    let a = airbase();
    let mut worst: f64 = 0.0;
    for p in &a.paved {
        let (u0, u1, v0, v1) = (p.1, p.2, p.3, p.4);
        let mut u = u0;
        while u <= u1 {
            let mut v = v0;
            while v <= v1 {
                let (x, z) = a.to_w(u, v);
                worst = worst.max((raw_h(x, z) - a.e).abs());
                v += (v1 - v0) / 4.0;
            }
            u += (u1 - u0) / 20.0;
        }
    }
    assert!(worst < 0.01, "paved surfaces flat at {} m (worst {worst})", a.e);
    let (x, z) = a.to_w(ab::FLAT_U + ab::FLAT_BLEND + 10.0, 0.0);
    assert!((raw_h(x, z) - wild_h(x, z)).abs() < 1e-6, "past the blend the ground is the natural wild land");
    assert!(a.x.abs().max(a.z.abs()) - BOUND > 1500.0, "outside the control zone");
    assert!(a.ends[0].obst.min(a.ends[1].obst) < 0.0, "an approach is clear");
    for s in &AB_SLOTS {
        let sp = a.spot(s.key, false).unwrap();
        assert!(
            a.hit_building(sp.x, sp.z, 0.0).is_none() && a.on_pavement(sp.x, sp.z, 0.0).is_some(),
            "slot {}",
            s.key
        );
    }
}
