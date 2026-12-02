//! ngc-world's woods against the JS: native/golden/world/forest.json (exporter: tools/golden/world/forest.mjs).
//! The tiles run on one fresh Net in the golden's order (islandH and clearedAt generate the world lazily).

use ngc_golden::{Golden, Tol, compare, f64s, pairs};
use ngc_world::forest::{forest_tile, scrub_tile, tree_kind, zone_wood};
use ngc_world::net::Net;
use ngc_world::noise::forest_at;

#[test]
fn forest_matches() {
    let g = Golden::load("world/forest.json");
    let c = g.case("zoneWood");
    let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| zone_wood(p[0], p[1]) as u8 as f64).collect();
    compare("zoneWood", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    let c = g.case("forestAt");
    let got: Vec<f64> = c["input"]["xzhs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| {
            let q = f64s(q);
            forest_at(q[0], q[1], q[2], q[3]) as u8 as f64
        })
        .collect();
    compare("forestAt", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    let c = g.case("treeKind");
    let geos: Vec<String> =
        c["input"]["geos"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
    let got: Vec<f64> = c["input"]["xzyug"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| {
            let q = f64s(q);
            let geo = &geos[q[4] as usize];
            tree_kind(q[0], q[1], q[2], q[3], if geo.is_empty() { None } else { Some(geo) }) as f64
        })
        .collect();
    // a kind sits behind thresholds on sin(): allow none to flip, report the exact share
    compare("treeKind", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();

    let mut net = Net::new();
    let mut h = |n: &mut Net, x: f64, z: f64| n.island_h(x, z);
    for t in g.doc["tiles"].as_array().unwrap() {
        let t = f64s(t);
        let (x0, z0, size) = (t[0], t[1], t[2]);
        let c = g.case(&format!("forestTile/{x0}/{z0}"));
        let got = forest_tile(&mut net, x0, z0, size, &mut h);
        let want = f64s(&c["output"]["v"]);
        assert_eq!(got.len(), want.len(), "forestTile {x0} {z0}: {} trees, JS {}", got.len() / 4, want.len() / 4);
        compare(&format!("forestTile/{x0}/{z0}"), &got, &want, Tol::DEFAULT).assert_ok();
        let c = g.case(&format!("scrubTile/{x0}/{z0}"));
        let got = scrub_tile(&mut net, x0, z0, size, &mut h);
        let want = f64s(&c["output"]["v"]);
        assert_eq!(got.len(), want.len(), "scrubTile {x0} {z0}: {} bushes, JS {}", got.len() / 4, want.len() / 4);
        compare(&format!("scrubTile/{x0}/{z0}"), &got, &want, Tol::DEFAULT).assert_ok();
    }
}
