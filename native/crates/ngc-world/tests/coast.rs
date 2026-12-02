//! ngc-world's coasts against the JS: native/golden/world/coast.json (exporter: tools/golden/world/coast.mjs); then
//! tools/visibilitybench.mjs's checks that need no other domain (the landing hards and the zone nav are sim/zone.js).

use ngc_golden::{Golden, Tol, compare, f64s, pairs};
use ngc_world::coast::{beaches, geology_of, island_info, shore_at, zone_surf};
use ngc_world::forest::forest_tile;
use ngc_world::net::Net;
use ngc_world::visibility::{draw_distance, lod_weights};
use ngc_world::{BOUND, ISLANDS};

#[test]
fn coast_matches() {
    let g = Golden::load("world/coast.json");
    for (i, w) in ISLANDS.iter().zip(g.case("islandInfo")["output"]["v"].as_array().unwrap()) {
        let info = island_info(i);
        assert_eq!(info.name, w[0].as_str().unwrap());
        assert_eq!(info.geology, w[1].as_str().unwrap(), "{} geology", i.name);
        assert_eq!(info.plateau, w[2].as_f64().unwrap(), "{} plateau", i.name);
        assert_eq!(info.coast.map_or("", |c| c.0), w[3].as_str().unwrap(), "{} coast", i.name);
        compare(
            &format!("{} coast.s", i.name),
            &[info.coast.map_or(0.0, |c| c.1)],
            &[w[4].as_f64().unwrap()],
            Tol::F32,
        )
        .assert_ok();
    }
    let c = g.case("shoreAt");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (p, w) in c["input"]["xzr"].as_array().unwrap().iter().zip(c["output"]["v"].as_array().unwrap()) {
        let p = f64s(p);
        let s = shore_at(p[0], p[1], p[2]);
        assert_eq!(s.is_some(), !w.is_null(), "shoreAt {p:?}");
        if let Some(s) = s {
            assert_eq!(s.island.id as f64, w[0].as_f64().unwrap());
            assert_eq!(s.kind, w[3].as_str().unwrap());
            got.extend([s.s, s.beach]);
            want.extend([w[1].as_f64().unwrap(), w[2].as_f64().unwrap()]);
        }
    }
    compare("shoreAt (s, beach)", &got, &want, Tol::F32).assert_ok();
    let c = g.case("zoneSurf");
    for (p, w) in pairs(&c["input"]["xz"]).iter().zip(c["output"]["v"].as_array().unwrap()) {
        assert_eq!(zone_surf(p[0], p[1]), w.as_str().unwrap());
    }
    let wb = g.case("beaches")["output"]["v"].as_array().unwrap().clone();
    let bs = beaches();
    assert_eq!(bs.len(), wb.len(), "beaches");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (b, w) in bs.iter().zip(&wb) {
        assert_eq!(b.name, w["name"].as_str().unwrap());
        assert_eq!(b.main, w["main"].as_bool().unwrap());
        assert_eq!(b.i as f64, w["i"].as_f64().unwrap());
        let at = b.at(5.0, 2.0);
        got.extend([
            b.x,
            b.z,
            b.fx,
            b.fz,
            b.grade,
            b.u0,
            b.w,
            b.u1,
            b.run_in,
            b.yaw,
            b.bx0,
            b.bx1,
            b.bz0,
            b.bz1,
            b.y(10.0),
            at.0,
            at.1,
        ]);
        for k in ["x", "z", "fx", "fz", "grade", "u0", "w", "u1", "runIn", "yaw", "bx0", "bx1", "bz0", "bz1", "y10"] {
            want.push(w[k].as_f64().unwrap());
        }
        want.extend(f64s(&w["at"]));
    }
    compare("beaches", &got, &want, Tol::F32).assert_ok();
}

/// tools/visibilitybench.mjs: the zone and its sites; land masses, reefs, geologies, beaches; the distance haze;
/// repeatable forest tiles.
#[test]
fn visibilitybench() {
    assert_eq!(BOUND, 2560.0);
    assert_eq!(ISLANDS.len(), 17);
    for i in ISLANDS.iter() {
        assert!(i.x.abs() + i.r * 1.25 < BOUND && i.z.abs() + i.r * 1.25 < BOUND, "{}", i.name);
    }
    let mut net = Net::new();
    let mut areas = Vec::new();
    for i in ISLANDS.iter() {
        let (mut dry, mut wet, mut mn, mut mx) = (0u32, 0u32, f64::INFINITY, f64::NEG_INFINITY);
        let mut z = i.z - i.r * 1.3;
        while z < i.z + i.r * 1.3 {
            let mut x = i.x - i.r * 1.3;
            while x < i.x + i.r * 1.3 {
                let h = net.island_h(x, z);
                assert!(h.is_finite());
                if h > 0.0 {
                    dry += 1;
                } else {
                    wet += 1;
                }
                mn = mn.min(h);
                mx = mx.max(h);
                x += 5.0;
            }
            z += 5.0;
        }
        areas.push((i.name, geology_of(i), dry as f64 * 25.0, wet as f64 / (dry + wet) as f64, mn, mx));
    }
    let geos: std::collections::HashSet<&str> = areas.iter().map(|a| a.1).collect();
    assert_eq!(geos.len(), 4, "four geologies");
    let land_max = areas.iter().map(|a| a.2).fold(0.0, f64::max);
    let land_min = areas.iter().map(|a| a.2).fold(f64::INFINITY, f64::min);
    assert!(land_max / land_min > 8.0, "large land masses and small reefs");
    assert!(areas.iter().any(|a| a.5 > 25.0) && areas.iter().any(|a| a.5 < 8.0), "varied heights");
    let bch = beaches();
    let beachless: Vec<&str> = ISLANDS.iter().filter(|i| !bch.iter().any(|b| b.i == i.id)).map(|i| i.name).collect();
    assert!(bch.len() >= 9, "beaches: {}", bch.len());
    assert_eq!(beachless, ["NORTH ROCK", "CITADEL", "ANVIL", "LOOKOUT", "CINDER", "WELLSPRING", "DRIFTWOOD", "SPIRE"]);
    // KILN as the JS bench prints it: 144,400 m2 of land, no water, heights 7.83..17.76
    let kiln = areas.iter().find(|a| a.0 == "KILN").unwrap();
    assert_eq!((kiln.2, kiln.3), (144400.0, 0.0));
    assert!((kiln.4 - 7.82764520645143).abs() < 1e-9 && (kiln.5 - 17.761973648071304).abs() < 1e-9, "{kiln:?}");

    // distance haze changes smoothly with altitude and has no control-zone discontinuity
    let mut previous = draw_distance(0.0, false);
    for h in 1..2200 {
        let d = draw_distance(h as f64, false);
        assert!(d >= previous && d - previous <= 1.601 && d <= 2600.0);
        previous = d;
    }
    for d in 0..3000 {
        let w = lod_weights(d as f64);
        assert!((w.near + w.far - 1.0).abs() < 1e-12);
        assert!(w.detail >= 0.0 && w.detail <= 1.0);
        if d > 0 {
            assert!((w.near - lod_weights(d as f64 - 1.0).near).abs() < 0.01);
        }
    }
    // forest tiles are repeatable and hold no cross-tile duplicates; the sampled wild area has a forest
    let mut unique = std::collections::HashSet::new();
    let mut trees = 0;
    let mut h = |n: &mut Net, x: f64, z: f64| n.island_h(x, z);
    for (x, z) in [(3200.0, 1600.0), (3600.0, 1600.0), (4000.0, 1600.0), (3200.0, 2000.0)] {
        let a = forest_tile(&mut net, x, z, 400.0, &mut h);
        assert_eq!(a, forest_tile(&mut net, x, z, 400.0, &mut h), "forest tile {x},{z} is repeatable");
        for t in a.chunks(4) {
            assert!(t[0] >= x && t[0] < x + 400.0 && t[2] >= z && t[2] < z + 400.0);
            assert!(unique.insert((t[0].to_bits(), t[2].to_bits())), "no cross-tile duplicates");
            trees += 1;
        }
    }
    assert!(trees > 100, "the sampled wild area contains a forest ({trees})");
}
