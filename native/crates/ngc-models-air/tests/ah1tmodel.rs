//! The AH-1T (a native unit, no JS source: findings/native-roster-air.md): its dimensions against NAVAIR 01-H1AAB-1
//! fig. 1-2 (the labels in feet and inches), the faces' winding, the levels, the crew stations, the store stations
//! and the markings. The three-view fit is pinned in tests/fit.rs.
use ngc_models_air::ah1tmodel::{Ah1tLook, Axis, Loft, SEATS, Trace, ah1t as C, body_rows, build_ah1t, stations};
use ngc_models_air::loftsurf::Surface;
use ngc_models_air::measure::Soup;

const FT: f64 = 0.3048;
const IN: f64 = 0.0254;

fn soup_of(keep: &dyn Fn(&str) -> bool) -> Soup {
    let mut a = build_ah1t();
    Soup::of(&mut a.model, keep)
}

fn close(what: &str, got: f64, want: f64, tol: f64) {
    println!("{what:44} {got:8.3} m  (fig. 1-2 {want:.3} m, {:+.1} %)", 100.0 * (got - want) / want);
    assert!((got - want).abs() <= tol, "{what}: {got:.3} against {want:.3} (tolerance {tol})");
}

#[test]
fn principal_dimensions() {
    let all = soup_of(&|_| true);
    let b = |k: &str| all.filter(&|p: &str| p.contains(k)).bounds();
    // the blades' tips: the largest radius from the shaft (the tip's trailing corner: 3 cm beyond the 24 ft radius)
    let r = all
        .filter(&|p: &str| p.contains("rotorHub/blade"))
        .tris
        .iter()
        .flat_map(|t| t.p)
        .map(|p| (p.x * p.x + p.z * p.z).sqrt())
        .fold(0.0, f64::max);
    close("main rotor diameter (48 ft)", 2.0 * r, 48.0 * FT, 0.06);
    let tr = b("tailRotorBlade");
    close("tail rotor diameter (9 ft 8 in)", tr.max.y - tr.min.y, 9.0 * FT + 8.0 * IN, 0.12);
    // the nose to the tail rotor's aft tip at its widest (49 ft 4 in): the disc's aft edge
    let nose = all.filter(&|p: &str| p.ends_with("/fuselage")).bounds().min.z;
    close("nose to tail rotor tip (49 ft 4 in)", C::TR_HUB[2] + C::TR_R - nose, 49.0 * FT + 4.0 * IN, 0.06);
    close("nose to main rotor shaft (15 ft 7 in)", -nose, 15.0 * FT + 7.0 * IN, 0.06);
    close("overall, rotors turning (58 ft)", C::TR_HUB[2] + C::TR_R + C::R, 58.0 * FT, 0.15);
    let hub = b("hubParts");
    close("ground to the top of the hub (13 ft 9 in)", hub.max.y - C::GROUND, 13.0 * FT + 9.0 * IN, 0.03);
    close("ground to the top of the tail rotor (14 ft 2 in)", tr.max.y - C::GROUND, 14.0 * FT + 2.0 * IN, 0.12);
    let sk = b("skids");
    close("skid track (7 ft, centre to centre)", sk.max.x - sk.min.x - 2.0 * C::SKID_R, 7.0 * FT, 0.03);
    assert!((sk.min.y - C::GROUND).abs() < 0.03, "the skids stand on the ground: {:.3}", sk.min.y);
    let tips = b("wingTip");
    close("stub wing span (10 ft 8 in)", tips.max.x - tips.min.x, 10.0 * FT + 8.0 * IN, 0.03);
    let el = b("elevator");
    close("elevator span (6 ft 11 in; drawn 2.18 m)", el.max.x - el.min.x, 6.0 * FT + 11.0 * IN, 0.09);
    let w = all.filter(&|p: &str| p.ends_with("/wing")).bounds();
    close("ground to the wing (5 ft 1 in)", w.max.y - C::GROUND, 5.0 * FT + 1.0 * IN, 0.06);
    let dog = b("doghouse");
    close("ground to the doghouse top (9 ft 11 in)", dog.max.y - C::GROUND, 9.0 * FT + 11.0 * IN, 0.06);
    let fus = b("/fuselage");
    close("fuselage width (top view, widest; drawn)", fus.max.x - fus.min.x, 2.0 * 0.6277, 0.03);
    let gun = b("m197");
    close("the muzzles ahead of the nose (1 ft 3 in drawn)", nose - gun.min.z, 1.0 * FT + 3.0 * IN, 0.06);
}

/// Every lofted face looks outward (its winding agrees with its normal), so that nothing is culled from outside.
#[test]
fn lofts_face_outward() {
    let mut a = build_ah1t();
    let s = Soup::of(&mut a.model, &|p: &str| {
        ["/fuselage", "doghouse", "fin", "/wing", "elevator", "intake"].iter().any(|k| p.contains(k))
            && !p.contains("Mouth")
            && !p.contains("wingTip")
    });
    let (mut good, mut n) = (0, 0);
    let mut per: std::collections::BTreeMap<(String, bool), (usize, usize)> = Default::default();
    for t in &s.tris {
        let (e1, e2) = (t.p[1].sub(t.p[0]), t.p[2].sub(t.p[0]));
        let gn = e1.cross(e2);
        if gn.length() < 1e-9 {
            continue;
        }
        n += 1;
        // the outward direction: from the part's own axis (the fuselage's station centre line, a wing's chord line)
        let c = t.p[0].add(t.p[1]).add(t.p[2]).multiply_scalar(1.0 / 3.0);
        let path = &s.names[t.obj];
        let axis_pt = if path.contains("fin") {
            ngc_core::three::Vector3::new(0.0, c.y, c.z)
        } else if path.contains("wing") || path.contains("elevator") {
            ngc_core::three::Vector3::new(c.x, if path.contains("wing") { C::WING_Y } else { C::ELEV_Y }, c.z)
        } else if path.contains("intake") {
            ngc_core::three::Vector3::new(0.56 * c.x.signum(), 0.54, c.z)
        } else {
            ngc_core::three::Vector3::new(0.0, c.y, c.z)
        };
        let out = c.sub(axis_pt);
        let e = per.entry((path.clone(), c.x > 0.0)).or_default();
        e.1 += 1;
        if gn.dot(out) >= 0.0 {
            good += 1;
            e.0 += 1;
        }
    }
    for ((p, right), (g, k)) in &per {
        println!("{p:40} {} {g} of {k}", if *right { "right" } else { "left " });
        assert!(
            *g as f64 / *k as f64 > 0.9,
            "{p} ({}): {g} of {k} faces look outward",
            if *right { "right" } else { "left" }
        );
    }
    let share = good as f64 / n as f64;
    println!("lofted faces looking outward: {good} of {n} ({:.2} %)", 100.0 * share);
    assert!(share > 0.97, "{share}");
}

#[test]
fn levels_and_counts() {
    let mut a = build_ah1t();
    // the authored levels (createLOD: near to FAR_AT, far beyond) and every near mesh dissolving by FAR_AT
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
    assert!(near > 20_000 && near < 120_000, "{near}");
    assert!(far > 300 && far < 4_000, "{far}");
}

#[test]
fn crew_stations_inside_the_canopy() {
    let tr = Trace::new();
    let zs: Vec<f64> = (0..=60).map(|i| -4.79 + i as f64 * 0.21).collect();
    let body = Loft::new(&body_rows(&tr, &zs), Axis::Body);
    for s in &SEATS {
        let [_, ey, ez] = s.eye;
        let roof = body.at(ez, 0.0)[1];
        let floor = body.at(ez, std::f64::consts::PI)[1];
        println!(
            "{}: eye y {ey:.2} at z {ez:.2}: the canopy roof {:.2} above it, the keel {floor:.2}",
            s.name,
            roof - ey
        );
        assert!(ey < roof - 0.10 && ey > floor + 0.9, "{}: the eye must sit under the canopy roof", s.name);
        assert!(s.seat[1] < ey - 0.6, "{}: the seat under the eye", s.name);
    }
    // the pilot sits behind and above the gunner (the tandem cockpit)
    assert!(SEATS[1].eye[2] > SEATS[0].eye[2] && SEATS[1].eye[1] > SEATS[0].eye[1]);
}

#[test]
fn store_stations_under_the_wings() {
    let st = stations();
    assert_eq!(st.len(), 4);
    for (name, p, store) in &st {
        assert!(p[0].abs() < C::WING_SPAN / 2.0 && p[1] < C::WING_Y, "{name}");
        assert!(store.starts_with("LAU-"), "{name}: {store}");
    }
}

#[test]
fn animates_and_draws_its_markings() {
    let mut a = build_ah1t();
    let before = a.model.graph[a.main.spin].rotation().y;
    a.animate(&Ah1tLook { nr: Some(1.0), turret: Some((0.3, -0.1)), run: true }, 0.05, 0.0);
    let after = a.model.graph[a.main.spin].rotation().y;
    assert!((after - before - C::OMEGA * 0.05).abs() < 1e-9, "the rotor turns at OMEGA");
    assert!(a.model.graph[a.main.disc].visible, "the blur disc shows at speed");
    let measure: ngc_canvas::Measure = std::sync::Arc::new(ngc_canvas::stub_measure);
    let names = a.canvas_names();
    assert_eq!(names.len(), 3);
    for n in &names {
        assert!(a.draw_canvas(n, &measure).is_some(), "{n}");
    }
    assert!(a.draw_canvas("nothing", &measure).is_none());
}
