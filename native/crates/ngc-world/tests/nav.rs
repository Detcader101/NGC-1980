//! ngc-world's sea navigation, islandAt and fleetStart against the JS: native/golden/world/nav.json (exporter:
//! tools/golden/world/nav.mjs). No transcendental function anywhere: everything is compared EXACT.

use ngc_golden::{Golden, Tol, Value, compare, f64s, pairs};
use ngc_world::nav::{Nav, create_nav, create_nav_with};
use ngc_world::net::Net;
use ngc_world::{fleet_start, island_at};

fn check(tag: &str, nav: &Nav, g: &Golden) {
    let o = &g.case(&format!("{tag}/grid"))["output"];
    let want: Vec<f64> = f64s(&o["ok"]);
    let got: Vec<f64> = nav.ok.iter().map(|&v| v as f64).collect();
    compare(&format!("{tag}: grid"), &got, &want, Tol::EXACT).assert_ok();

    let c = g.case(&format!("{tag}/points"));
    let pts = pairs(&c["input"]["xz"]);
    let got: Vec<f64> = pts.iter().map(|p| nav.wet(p[0], p[1]) as u8 as f64).collect();
    compare(&format!("{tag}: wet"), &got, &f64s(&c["output"]["wet"]), Tol::EXACT).assert_ok();
    let got: Vec<f64> = pts
        .iter()
        .flat_map(|p| {
            let w = nav.nearest_water(p[0], p[1]);
            [w.0, w.1]
        })
        .collect();
    let want: Vec<f64> = pairs(&c["output"]["nearestWater"]).iter().flatten().copied().collect();
    compare(&format!("{tag}: nearestWater"), &got, &want, Tol::EXACT).assert_ok();

    let c = g.case(&format!("{tag}/lineClear"));
    let got: Vec<f64> = c["input"]["segs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let s = f64s(s);
            nav.line_clear(s[0], s[1], s[2], s[3]) as u8 as f64
        })
        .collect();
    compare(&format!("{tag}: lineClear"), &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();

    let c = g.case(&format!("{tag}/path"));
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (p, w) in c["input"]["pairs"].as_array().unwrap().iter().zip(c["output"]["paths"].as_array().unwrap()) {
        let p = f64s(p);
        let path = nav.path(p[0], p[1], p[2], p[3]);
        let wp = pairs(w);
        assert_eq!(path.len(), wp.len(), "{tag}: path {p:?} has {} waypoints, JS {}", path.len(), wp.len());
        got.extend(path.iter().flat_map(|q| [q.0, q.1]));
        want.extend(wp.iter().flatten());
    }
    compare(&format!("{tag}: path"), &got, &want, Tol::EXACT).assert_ok();
}

#[test]
fn nav_matches() {
    let g = Golden::load("world/nav.json");
    let mut net = Net::new();
    let nav = create_nav(&mut |x, z| net.island_h(x, z));
    check("islandH", &nav, &g);
    let isl = [[0.0, 0.0, 700.0], [-1500.0, 900.0, 400.0], [1300.0, -1200.0, 500.0], [900.0, 1500.0, 260.0]];
    let mut h = |x: f64, z: f64| {
        let mut v: f64 = -30.0;
        for [cx, cz, r] in isl {
            v = ngc_core::jsmath::max(v, 40.0 - 70.0 * ngc_core::jsmath::hypot2(x - cx, z - cz) / r);
        }
        v
    };
    let nav = create_nav_with(&mut h, 80.0, -5.0, 20.0);
    check("synthetic", &nav, &g);
}

#[test]
fn island_at_and_fleet_start_match() {
    let g = Golden::load("world/nav.json");
    let c = g.case("islandAt");
    let got: Vec<f64> = c["input"]["xzp"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p: &Value| {
            let p = f64s(p);
            island_at(p[0], p[1], p[2]).map_or(-1.0, |i| i.id as f64)
        })
        .collect();
    compare("islandAt", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    let w = &g.case("fleetStart")["output"]["v"];
    compare("fleetStart", &[fleet_start(1), fleet_start(2)].concat(), &[f64s(&w[0]), f64s(&w[1])].concat(), Tol::EXACT)
        .assert_ok();
}
