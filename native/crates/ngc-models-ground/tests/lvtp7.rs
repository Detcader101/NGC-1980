//! The LVTP-7 (a native unit, lvtp7model.rs) against its drawings: the three-view fit against ARBRL-TR-02083 figs. 6-8
//! (the traced envelopes), the dimensions pinned from the report's solid table, the seats published as data.
//! `NGC_FIT_PNG=<dir> cargo test -p ngc-models-ground --test lvtp7 -- --nocapture` also writes the overlays.
#[path = "common/measure.rs"]
#[allow(dead_code)]
mod measure;

use measure::{Fit, Soup, View, front_spans, mask_for, side_spans, top_spans};
use ngc_models_ground::lvtp7model::{SeatKind, build_lvtp7, lv, seats, traced_extents};
use ngc_models_ground::lvtp7trace as trace;

/// Pixels per metre of the masks (the drawings were traced at 262-266 px/m).
const S: f64 = 100.0;
const LEN: f64 = 7.975;

fn fits() -> Vec<(&'static str, Fit)> {
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    let leave_out = ["Glow", "glow", "decal", "Decal", "bowRail"];
    let soup = Soup::of(&mut v.model, &|p: &str| !leave_out.iter().any(|x| p.contains(x)));
    let side = side_spans(&trace::SIDE);
    let top = top_spans(&trace::TOP);
    let front = front_spans(&trace::FRONT);
    let png = std::env::var("NGC_FIT_PNG").ok();
    let mut out = vec![];
    for (name, view, spans, keep) in [
        ("side", View::Side, &side, (|_: f64| true) as fn(f64) -> bool),
        ("top", View::Top, &top, |_: f64| true),
        // the front: the tracks' rows (under the sponsons) are the envelope of both tracks: compared too
        ("front", View::FrontRows, &front, |y: f64| y > 0.03),
    ] {
        let mask = mask_for(&soup, view, spans, S, 0.5);
        let fit = mask.fit(spans, &keep, false);
        if let Some(dir) = &png {
            let _ = std::fs::write(format!("{dir}/lvtp7-{name}.png"), mask.overlay_spans_png(spans));
        }
        println!(
            "lvtp7 {name:6} n {:5} IoU {:.4}  max gap {:.3} m ({:.2} %) at {:.2} {}  mean {:.3}  worst {}",
            fit.n,
            fit.iou,
            fit.max_gap,
            100.0 * fit.max_gap / LEN,
            fit.at,
            fit.edge,
            fit.mean_gap,
            fit.worst.iter().map(|w| format!("{:.2}:{:.3}{}", w.0, w.1, &w.2[..1])).collect::<Vec<_>>().join(" ")
        );
        out.push((name, fit));
    }
    out
}

#[test]
fn three_view_fit() {
    for (name, f) in fits() {
        assert!(f.n > 300, "{name}: {} stations", f.n);
        assert!(f.iou >= 0.97, "{name}: IoU {:.4} under 0.97", f.iou);
    }
}

#[test]
fn dimensions_from_the_solid_table() {
    let (len, width, height) = traced_extents();
    // the traced envelope: 7.975 m long (bow plate to the ramp's top edge), 3.326 m wide over the hull (the median
    // over its after half), 3.17 m over the turret's stub
    assert!((len - 7.975).abs() < 0.01, "length {len}");
    assert!((width - 3.326).abs() < 0.005, "width {width}");
    assert!((height - 3.17).abs() < 0.01, "height {height}");
    // the running gear where the solid table puts it
    assert_eq!(lv::SPROCKET.0, -2.7);
    let z1 = -lv::WHEELS_L_MM[0] / 1000.0 - lv::Z_OFF;
    assert!((z1 + 1.98964).abs() < 1e-9);
    assert!((lv::IDLER.0 - 2.83595).abs() < 1e-9);
    // the turret on the right, the driver and the troop commander on the left
    const { assert!(lv::TURRET[0] > 1.0 && lv::DRIVER_HATCH[0] < -0.9 && lv::CMDR_HATCH[0] < -1.1) };
    let v = build_lvtp7(8.3, 1.0, "D10");
    let near = v.model.graph.subtree(v.near).len();
    assert!(near > 50, "{near} objects");
}

#[test]
fn seats_as_data() {
    let s = seats();
    let n = |k| s.iter().filter(|x| x.kind == k).count();
    assert_eq!(n(SeatKind::Troop), 25);
    assert_eq!((n(SeatKind::Driver), n(SeatKind::Commander), n(SeatKind::Gunner)), (1, 1, 1));
    for x in &s {
        // inside the hull: between the sides, over the belly, under the roof, between the bow and the ramp
        assert!(x.hip[0].abs() < 1.6 && x.hip[1] > 0.9 && x.eye[1] < 2.9, "{x:?}");
        assert!(x.hip[2] > lv::BOW && x.hip[2] < lv::RAMP_HINGE[2], "{x:?}");
        let f = x.facing;
        assert!((f[0] * f[0] + f[1] * f[1] + f[2] * f[2] - 1.0).abs() < 1e-12);
    }
    // the troops face inward from the side benches and outward from the centre one
    for x in s.iter().filter(|x| x.kind == SeatKind::Troop) {
        assert!(x.facing[0] * x.hip[0] < 0.0 || x.hip[0].abs() < 0.2, "{x:?}");
    }
}

#[test]
#[ignore]
fn debug_front_rows() {
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    let soup = Soup::of(&mut v.model, &|_: &str| true);
    let front = front_spans(&trace::FRONT);
    let mask = mask_for(&soup, View::FrontRows, &front, S, 0.5);
    for &(y, lo, hi) in front.iter().filter(|r| r.0 > 0.85 && r.0 < 1.1) {
        let i = ((y - mask.u0) * mask.s).floor() as usize;
        println!("{y:.4} trace {lo:.3} {hi:.3} model {:?}", mask.column(i));
    }
    let tris = |o| {
        let mut n = 0;
        for m in v.model.graph.subtree(o) {
            if let Some(mesh) = v.model.scene.meshes.get(&m) {
                let g = &mesh.geometry;
                let t = g.index.as_ref().map_or(g.position().count(), |i| i.count()) / 3;
                let k = v.model.instances.iter().find(|(i, _)| *i == m).map_or(1, |(_, l)| l.len());
                n += t * k;
            }
        }
        n
    };
    println!("triangles: near {} far {}", tris(v.near), tris(v.far));
}

#[test]
#[ignore]
fn debug_bow() {
    use measure::{Bounds, Soup};
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    let soup = Soup::of(&mut v.model, &|p: &str| p.contains("shell"));
    for z0 in [-4.44, -4.3, -4.0, -3.6, -3.2] {
        let mut b = Bounds::EMPTY;
        for t in &soup.tris {
            for p in t.p {
                if (p.z - z0).abs() < 0.03 {
                    b.add(p);
                }
            }
        }
        println!("z {z0}: y {:.3}..{:.3} x {:.3}..{:.3}", b.min.y, b.max.y, b.min.x, b.max.x);
    }
}

/// The nearest hit of a ray: (distance, point, mesh path, whether the hit face faces the ray's origin).
fn hit(soup: &Soup, o: [f64; 3], d: [f64; 3]) -> Option<(f64, [f64; 3], String, bool)> {
    use ngc_core::three::Vector3;
    let origin = Vector3::new(o[0], o[1], o[2]);
    let dir = Vector3::new(d[0], d[1], d[2]).normalize();
    let mut best: Option<(f64, usize)> = None;
    for (k, t) in soup.tris.iter().enumerate() {
        let e1 = t.p[1].sub(t.p[0]);
        let e2 = t.p[2].sub(t.p[0]);
        let h = dir.cross(e2);
        let a = e1.dot(h);
        if a.abs() < 1e-12 {
            continue;
        }
        let f = 1.0 / a;
        let s = origin.sub(t.p[0]);
        let u = f * s.dot(h);
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = s.cross(e1);
        let v = f * dir.dot(q);
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let dist = f * e2.dot(q);
        if dist > 1e-6 && best.is_none_or(|(b, _)| dist < b) {
            best = Some((dist, k));
        }
    }
    best.map(|(dist, k)| {
        let t = &soup.tris[k];
        let n = t.p[1].sub(t.p[0]).cross(t.p[2].sub(t.p[0]));
        let p = origin.add_scaled_vector(dir, dist);
        (dist, [p.x, p.y, p.z], soup.names[t.obj].clone(), n.dot(dir) < 0.0)
    })
}

#[test]
fn interior_from_every_seat() {
    use ngc_models_ground::lvtp7interior::{crew_figures, exit_point, seat_exits};
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    let soup = Soup::of(&mut v.model, &|_: &str| true);
    for (i, s) in seats().iter().enumerate() {
        // under every troop seat a bench's cushion at the hips; under every crew seat its station
        // (a troop's eye is 0.08 m ahead of his head: look down from his hips; a crew seat's hip is estimated: from the eye)
        let o = if s.kind == SeatKind::Troop { [s.hip[0], s.hip[1] + 0.05, s.hip[2]] } else { s.eye };
        let (dd, p, path, front) = hit(&soup, o, [0.0, -1.0, 0.0]).expect("nothing under a seat");
        assert!(front, "seat {i}: the face under it faces away ({path})");
        if s.kind == SeatKind::Troop {
            assert!(path.contains("cushions") && (p[1] - s.hip[1]).abs() < 0.03, "seat {i}: {path} at {p:?} {s:?}");
        } else {
            assert!(path.contains("interior") || path.contains("basket"), "crew seat {i}: {path}");
            assert!(dd < 1.3, "crew seat {i}: {dd} m to its station");
        }
        // looking forward and up: open space, then an inner face seen from the front
        for d in [s.facing, [0.0, 1.0, 0.0]] {
            let (dd, p, path, front) = hit(&soup, s.eye, d).expect("a seat looking out of the vehicle");
            assert!(front, "seat {i} looking {d:?}: the face it sees faces away ({path} at {p:?})");
            // (the gunner's published eye is at the ring's centre, 0.21 m ahead of the report's head: the raised front's
            // back is 0.08 m ahead of it)
            let near = if s.kind == SeatKind::Gunner { 0.05 } else { 0.2 };
            assert!(dd > near, "seat {i} looking {d:?}: {dd} m to {path}");
        }
    }
    assert_eq!(seat_exits().len(), seats().len());
    assert!(exit_point(seat_exits()[5])[2] > 3.0);
    // the report's crew figures sit on their seats
    for c in crew_figures() {
        let (dd, _, path, _) = hit(&soup, [c.hip[0], c.hip[1] + 0.02, c.hip[2]], [0.0, -1.0, 0.0]).unwrap();
        assert!(dd < 0.05 && (path.contains("cushions") || path.contains("basketSeat")), "{c:?}: {dd} {path}");
    }
}

#[test]
fn the_open_ramp_shows_the_compartment() {
    use ngc_models_ground::lvtp7model::Lvtp7Look;
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    let soup = Soup::of(&mut v.model, &|_: &str| true);
    let (_, p, path, _) = hit(&soup, [0.3, 1.5, 7.0], [0.0, 0.0, -1.0]).unwrap();
    assert!(path.contains("ramp") && p[2] > 3.2, "ramp up: {path} at {p:?}");
    v.animate(&Lvtp7Look { ramp: 1.0, ..Default::default() });
    let soup = Soup::of(&mut v.model, &|_: &str| true);
    for (x, y) in [(0.3, 1.5), (-0.5, 1.2), (0.6, 2.0), (0.0, 0.9)] {
        let (_, p, path, front) = hit(&soup, [x, y, 7.0], [0.0, 0.0, -1.0]).unwrap();
        assert!(front && p[2] < 3.0 && path.contains("interior"), "ramp down at ({x}, {y}): {path} at {p:?}");
    }
}

#[test]
fn the_hull_is_faceted() {
    use ngc_models_ground::lvtp7model::fv;
    // the bow section's sloped plate: the roof's edge well inboard of the side, the knuckle under the roof; aft the
    // roof runs out to the sides
    assert!(fv::ROOF_EDGE.iter().all(|p| p.1 < 1.0) && fv::KNUCKLE.iter().all(|p| p.1 < 1.7 && p.1 > 1.3));
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    let soup = Soup::of(&mut v.model, &|p: &str| p.contains("shell"));
    // a ray down at z -3.0 just inboard of the side meets the sloped plate well under the roof
    let (_, p, _, _) = hit(&soup, [1.4, 3.5, -3.0], [0.0, -1.0, 0.0]).unwrap();
    assert!(p[1] < 2.1 && p[1] > 1.5, "the sloped plate at x 1.4, z -3.0: {p:?}");
    let (_, p, _, _) = hit(&soup, [1.4, 3.5, 1.0], [0.0, -1.0, 0.0]).unwrap();
    assert!(p[1] > 2.4, "aft the roof reaches x 1.4: {p:?}");
}

#[test]
#[ignore]
fn debug_interior_triangles() {
    let v = build_lvtp7(8.3, 1.0, "D10");
    let mut n = 0;
    for m in v.model.graph.subtree(v.interior).into_iter().chain(v.model.graph.subtree(v.basket)) {
        if let Some(mesh) = v.model.scene.meshes.get(&m) {
            let g = &mesh.geometry;
            n += g.index.as_ref().map_or(g.position().count(), |i| i.count()) / 3;
        }
    }
    println!("interior triangles {n}");
}
