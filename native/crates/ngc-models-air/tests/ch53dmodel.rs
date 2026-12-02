//! The CH-53D (a native unit, no JS source: findings/native-roster-air2.md): its dimensions against the US Navy's fact
//! file, NASA TM-81238 table 1 and Sikorsky SER 651195 (the cabin's section), the faces' winding, the levels, the
//! stations published as data, the cabin and its loads, the ramp and the markings. The three-view fit is pinned in
//! tests/fit.rs.
use ngc_models_air::ch53dmodel::{
    CABIN, CABIN_SECTION, Ch53dLook, HULL_END, Hull, LOADS, PILOT_EYE, Trace, build_ch53d, ch53d as C, fits, hull_rows,
    stations,
};
use ngc_models_air::loftsurf::Surface;
use ngc_models_air::measure::Soup;
use std::f64::consts::PI;

const FT: f64 = 0.3048;
const IN: f64 = 0.0254;

fn close(what: &str, got: f64, want: f64, tol: f64) {
    println!("{what:52} {got:8.3} m  (document {want:.3} m, {:+.1} %)", 100.0 * (got - want) / want);
    assert!((got - want).abs() <= tol, "{what}: {got:.3} against {want:.3} (tolerance {tol})");
}

#[test]
fn principal_dimensions() {
    let mut a = build_ch53d();
    let all = Soup::of(&mut a.model, &|p: &str| p.contains("nearLOD"));
    let b = |k: &str| all.filter(&|p: &str| p.contains(k)).bounds();
    // the main blades' tips: the largest radius from the (tilted) shaft, in the disc's plane
    let r = all
        .filter(&|p: &str| p.contains("rotorHub/blade"))
        .tris
        .iter()
        .flat_map(|t| t.p)
        .map(|p| {
            let y = p.y - C::HUB[1];
            let (c, s) = (C::SHAFT_TILT.cos(), C::SHAFT_TILT.sin());
            // undo the shaft's tilt (about x): the radial distance in the rotor's own plane
            let zz = p.z * c + y * s;
            (p.x * p.x + zz * zz).sqrt()
        })
        .fold(0.0, f64::max);
    close("main rotor diameter (72 ft 3 in, fact file)", 2.0 * r, 72.0 * FT + 3.0 * IN, 0.10);
    let tr = b("tailRotorBlade");
    close("tail rotor diameter (16 ft, TM-81238)", tr.max.y - tr.min.y, 16.0 * FT, 0.06);
    close("height to the tail rotor's top (24 ft 11 in, fact file)", tr.max.y - C::GROUND, 24.0 * FT + 11.0 * IN, 0.06);
    let hull = b("/hull");
    let aft = b("pylon").max.z.max(b("trGearbox").max.z).max(hull.max.z);
    close("fuselage length (67 ft 2.5 in, nose to the pylon's aft end)", aft - hull.min.z, 67.0 * FT + 2.5 * IN, 0.30);
    close("overall, rotors turning (88 ft 3 in, fact file)", C::TR_HUB[2] + C::TR_R + C::R, 88.0 * FT + 3.0 * IN, 0.35);
    close("cabin length FS 162-522 (30 ft, fact file)", C::CABIN[1] - C::CABIN[0], 30.0 * FT, 0.01);
    close("cabin width, outside (BL 53 x 2, SER)", hull.max.x - hull.min.x, 106.0 * IN, 0.02);
    close("keel above the ground (SER WL 87)", hull.min.y, C::KEEL, 0.02);
    let hub = b("hubParts");
    close("rotor hub centre (TM-81238 WL 257.0)", (hub.max.y + hub.min.y) / 2.0, C::HUB[1], 0.12);
    let sp = b("sponson");
    close("sponsons' span (drawn, front view)", sp.max.x - sp.min.x, 2.0 * C::SPONSON[4], 0.04);
    let gear = b("gear");
    assert!(gear.min.y.abs() < 0.01, "the wheels stand on the ground: {:.3}", gear.min.y);
    close("wheelbase (drawn: nose FS 124.6, main FS 409.6)", C::MAIN_WHEEL[2] - C::NOSE_WHEEL[1], 7.24, 0.01);
    let stab = b("stabilizer");
    assert!(stab.min.x > 0.0, "the stabilizer is on the right of the pylon");
    let trb = b("tailRotorBlade");
    assert!(trb.max.x < 0.0, "the tail rotor is on the left of the pylon (TM-81238: 2.8 ft left)");
}

/// SER 651195's stringers lie on the built cabin section (each within 1 cm), between FS 162 and FS 522.
#[test]
fn cabin_section_is_sikorskys() {
    let tr = Trace::new();
    let zs: Vec<f64> = (0..=40).map(|i| C::NOSE_Z - 0.01 + i as f64 * (HULL_END - C::NOSE_Z + 0.01) / 40.0).collect();
    let hull = Hull::new(&hull_rows(&tr, &zs));
    for z in [C::CABIN[0] + 0.3, 0.0, C::CABIN[1] - 0.3] {
        let pts: Vec<[f64; 3]> = (0..=400).map(|j| hull.at(z, PI * j as f64 / 400.0)).collect();
        let mut worst = 0.0f64;
        for &(bl, wl) in CABIN_SECTION.iter() {
            let (x, y) = (bl * IN, C::wl(wl));
            let d = pts.iter().map(|p| ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt()).fold(f64::MAX, f64::min);
            worst = worst.max(d);
        }
        println!("z {z:6.2}: the stringers' worst distance from the section {worst:.4} m");
        assert!(worst < 0.01, "z {z}: {worst}");
    }
}

/// Every lofted face looks outward (its winding agrees with its normal), so that nothing is culled from outside.
#[test]
fn lofts_face_outward() {
    let mut a = build_ch53d();
    let s = Soup::of(&mut a.model, &|p: &str| {
        ["/hull", "doghouse", "dorsalFairing", "engine", "sponson", "pylon"].iter().any(|k| p.ends_with(k))
    });
    let mut per: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for t in &s.tris {
        let (e1, e2) = (t.p[1].sub(t.p[0]), t.p[2].sub(t.p[0]));
        let gn = e1.cross(e2);
        if gn.length() < 1e-9 {
            continue;
        }
        let c = t.p[0].add(t.p[1]).add(t.p[2]).multiply_scalar(1.0 / 3.0);
        let path = s.names[t.obj].clone();
        let axis = if path.ends_with("engine") {
            ngc_core::three::Vector3::new(C::ENGINE[4] * c.x.signum(), C::ENGINE[2], c.z)
        } else if path.ends_with("sponson") {
            ngc_core::three::Vector3::new(1.84 * c.x.signum(), 1.11, c.z)
        } else if path.ends_with("pylon") {
            let (le, te) = ngc_models_air::ch53dmodel::pylon_edges(c.y);
            ngc_core::three::Vector3::new(0.0, c.y, le + (te - le) * 0.35)
        } else if path.ends_with("hull") {
            ngc_core::three::Vector3::new(0.0, c.y, c.z)
        } else {
            ngc_core::three::Vector3::new(0.0, c.y, c.z)
        };
        let e = per.entry(path).or_default();
        e.1 += 1;
        if gn.dot(c.sub(axis)) >= 0.0 {
            e.0 += 1;
        }
    }
    for (p, (g, k)) in &per {
        println!("{p:40} {g} of {k}");
        assert!(*g as f64 / *k as f64 > 0.95, "{p}: {g} of {k} faces look outward");
    }
}

#[test]
fn levels_and_counts() {
    let mut a = build_ch53d();
    let authored: Vec<_> = a.lods.iter().filter(|l| !l.detail).collect();
    assert_eq!(authored.len(), 1);
    assert_eq!(authored[0].levels.len(), 2);
    assert_eq!(authored[0].levels[0].far, C::FAR_AT);
    assert!(a.lods.iter().filter(|l| l.detail).all(|l| l.levels.iter().all(|v| v.far <= C::FAR_AT)));
    let near = Soup::of(&mut a.model, &|p: &str| p.contains("nearLOD")).tris.len();
    let far_id = a.far;
    let far: usize = a
        .model
        .meshes()
        .iter()
        .filter(|(id, _)| a.model.graph[*id].parent() == Some(far_id))
        .map(|(_, mp)| mp.geometry.index.as_ref().map_or(mp.geometry.position().count() / 3, |i| i.count() / 3))
        .sum();
    println!("triangles: near level {near}, far level {far}");
    assert!(near > 30_000 && near < 160_000, "{near}");
    assert!(far > 500 && far < 6_000, "{far}");
}

/// The crew's and the troops' stations: 3 + 37 (the fact file), each inside the hull, the eyes under the roof.
#[test]
fn stations_inside_the_hull() {
    let st = stations();
    assert_eq!(st.len(), 40);
    assert_eq!(st.iter().filter(|s| s.name.starts_with("troop")).count(), 37);
    let tr = Trace::new();
    let zs: Vec<f64> = (0..=60).map(|i| C::NOSE_Z - 0.01 + i as f64 * (HULL_END - C::NOSE_Z + 0.01) / 60.0).collect();
    let hull = Hull::new(&hull_rows(&tr, &zs));
    for s in &st {
        let [x, y, z] = s.pos;
        let r = hull.row(z);
        let half = ngc_models_air::ah1tmodel::side_x(&hull, z, y);
        assert!(y > r[1] && y < r[0] && x.abs() < half, "{}: ({x:.2}, {y:.2}, {z:.2}) outside the hull", s.name);
        if let Some(e) = s.eye {
            assert!(e[1] < hull.row(e[2])[0] - 0.08, "{}: the eye under the roof", s.name);
        }
        let f = s.facing;
        assert!(((f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt() - 1.0).abs() < 1e-9, "{}", s.name);
    }
    // the troops sit in the cabin (FS 162-522), on its floor
    for s in st.iter().filter(|s| s.name.starts_with("troop")) {
        assert!(s.pos[2] > C::CABIN[0] && s.pos[2] < C::CABIN[1], "{}", s.name);
        assert!((s.pos[1] - C::FLOOR - 0.40).abs() < 1e-9, "{}", s.name);
    }
    assert_eq!(PILOT_EYE, st[0].eye.unwrap());
}

#[test]
fn what_the_cabin_takes() {
    println!("cabin: {:.2} m long, floor {:.2} m wide, {:.2} m high", CABIN[1] - CABIN[0], 2.0 * CABIN[3], CABIN[4]);
    for (name, l, w, h, kg, _) in LOADS {
        let (ok, n) = fits(l, w, h);
        println!("{name:52} {l:.2} x {w:.2} x {h:.2} m, {kg:.0} kg: fits {ok}, {n} end to end");
    }
    assert_eq!(fits(LOADS[0].1, LOADS[0].2, LOADS[0].3), (true, 2), "two M151s, top down");
    assert_eq!(fits(LOADS[1].1, LOADS[1].2, LOADS[1].3), (true, 2), "two M151s, top up");
    assert!(fits(LOADS[2].1, LOADS[2].2, LOADS[2].3).0, "the M102");
    // the fact file's internal load (8,000 lb) carries both: two trucks or the howitzer
    assert!(2.0 * LOADS[0].4 < 8000.0 * 0.4536 && LOADS[2].4 < 8000.0 * 0.4536);
}

#[test]
fn ramp_lowers_to_the_ground_and_things_animate() {
    let mut a = build_ch53d();
    a.animate(&Ch53dLook { ramp: 1.0, door: 1.0, nr: Some(1.0), run: true }, 0.05, 0.0);
    let all = Soup::of(&mut a.model, &|p: &str| p.contains("rampPanel"));
    let rb = all.bounds();
    println!("ramp down: lowest {:.3} m, aft edge z {:.2}", rb.min.y, rb.max.z);
    assert!(rb.min.y.abs() < 0.08, "the lowered ramp's edge rests on the ground: {:.3}", rb.min.y);
    assert!(a.model.graph[a.main.disc].visible, "the blur disc shows at speed");
    let measure: ngc_canvas::Measure = std::sync::Arc::new(ngc_canvas::stub_measure);
    let names = a.canvas_names();
    assert_eq!(names.len(), 5);
    for n in &names {
        assert!(a.draw_canvas(n, &measure).is_some(), "{n}");
    }
    assert!(a.draw_canvas("nothing", &measure).is_none());
    assert_eq!(a.eyes().len(), 3);
}
