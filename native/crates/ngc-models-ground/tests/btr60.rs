//! The BTR-60PB (a native unit, btr60model.rs) against its drawings: the side and top fit against USAREUR Pam 30-60-1
//! Vol. IV pp. 102-103 (the traced envelopes), the dimensions pinned from the pamphlet's data table, the seats and their
//! ways out as data. `NGC_FIT_PNG=<dir> cargo test -p ngc-models-ground --test btr60 -- --nocapture` also writes the
//! overlays.
#[path = "common/measure.rs"]
#[allow(dead_code)]
mod measure;

use measure::{Fit, Soup, View, mask_for, side_spans, top_spans};
use ngc_core::three::Vector3;
use ngc_models_ground::btr60model::{
    BOW, Btr60Look, STERN, bt, build_btr60, exit_points, seats, section, traced_extents,
};
use ngc_models_ground::btr60trace as trace;
use ngc_models_ground::lvtp7model::SeatKind;

/// Pixels per metre of the masks (the drawings were traced at 343-359 px/m).
const S: f64 = 100.0;

/// The drawn turret (z -1.50 .. 0.20 in the flank) stands 0.52 m over the roof where the table's height puts its top at
/// 2.31 m: those columns are left out of the fit (the model's turret is built to the table: the findings' dimension
/// table).
fn turret_col(z: f64) -> bool {
    // (and the first and last column: the bow's and the stern's faces)
    z > -1.50 && z < 0.20
}

fn fits() -> Vec<(&'static str, Fit, f64)> {
    let mut v = build_btr60(4.1, 0.6, "245");
    let soup = Soup::of(&mut v.model, &|p: &str| !p.contains("antenna"));
    let side = side_spans(&trace::SIDE);
    let top = top_spans(&trace::TOP);
    let (len, _, _) = traced_extents();
    let png = std::env::var("NGC_FIT_PNG").ok();
    let mut out = vec![];
    for (name, view, spans, keep) in [
        ("side", View::Side, &side, (|z: f64| !turret_col(z)) as fn(f64) -> bool),
        ("top", View::Top, &top, |z: f64| z > BOW + 0.005 && z < STERN - 0.005),
    ] {
        let mask = mask_for(&soup, view, spans, S, 0.5);
        let fit = mask.fit(spans, &keep, false);
        if let Some(dir) = &png {
            let _ = std::fs::write(format!("{dir}/btr60-{name}.png"), mask.overlay_spans_png(spans));
        }
        println!(
            "btr60 {name:5} n {:5} IoU {:.4}  max gap {:.3} m ({:.2} %) at {:.2} {}  mean {:.3}  worst {}",
            fit.n,
            fit.iou,
            fit.max_gap,
            100.0 * fit.max_gap / len,
            fit.at,
            fit.edge,
            fit.mean_gap,
            fit.worst.iter().map(|w| format!("{:.2}:{:.3}{}", w.0, w.1, &w.2[..1])).collect::<Vec<_>>().join(" ")
        );
        out.push((name, fit, len));
    }
    out
}

#[test]
fn two_view_fit() {
    for (name, f, _) in fits() {
        assert!(f.n > 500, "{name}: {} stations", f.n);
        assert!(f.iou >= 0.97, "{name}: IoU {:.4} under 0.97", f.iou);
    }
}

#[test]
fn dimensions_from_the_data_table() {
    let (len, width, height) = traced_extents();
    // the traced drawing: 7.007 m bow tip to stern (the table's 7.560: see SOURCES.md), 2.825 m wide (the top view is
    // scaled across to the table), 2.638 m over the drawn turret
    assert!((len - 7.007).abs() < 0.01, "length {len}");
    assert!((width - 2.825).abs() < 0.02, "width {width}");
    assert!((height - 2.638).abs() < 0.01, "height {height}");
    // the table's running gear
    assert!((bt::AXLES[1] - bt::AXLES[0] - 1.35).abs() < 1e-12);
    assert!((bt::AXLES[2] - bt::AXLES[1] - 1.525).abs() < 1e-12);
    assert_eq!(2.0 * bt::TRACK_HALF, 2.37);
    // the model: its height over the turret is the table's, its length and width the drawing's
    let mut v = build_btr60(4.1, 0.6, "245");
    // (the sight's head stands 7 cm over the turret's roof: the table's height is the roof's)
    let soup = Soup::of(&mut v.model, &|p: &str| !p.contains("antenna") && !p.contains("guns") && !p.contains("sight"));
    let b = soup.bounds();
    let sz = b.size();
    println!("btr60 model bounds: x {:.3} y {:.3} z {:.3} (min y {:.3})", sz.x, sz.y, sz.z, b.min.y);
    assert!((b.max.y - bt::TURRET_TOP).abs() < 0.03, "height {:.3}", b.max.y);
    // the water jet's cover stands 5 cm proud of the stern
    assert!((sz.z - 7.007).abs() < 0.06, "length {:.3}", sz.z);
    assert!(sz.x < 2.90 && sz.x > 2.78, "width {:.3}", sz.x);
    assert!(b.min.y.abs() < 0.01, "on the ground: {:.3}", b.min.y);
    // the bore's axis at the table's 2130 mm
    let guns = Soup::of(&mut v.model, &|p: &str| p.contains("guns"));
    let gb = guns.bounds();
    assert!(((gb.min.y + gb.max.y) / 2.0 - bt::BORE_Y).abs() < 0.03, "bore {:.3}", (gb.min.y + gb.max.y) / 2.0);
}

#[test]
fn the_hull_is_plates() {
    // the section amidships: roof, the upper plates leaning in, the ledge, the lower plates in to the chines
    let s = section(0.0);
    assert!(s.rw < s.kw - 0.4, "roof {:.3} knuckle {:.3}", s.rw, s.kw);
    assert!(s.cw < s.kw - 0.3 && s.cw < bt::TRACK_HALF - bt::TYRE_W / 2.0, "chine {:.3}", s.cw);
    assert!((s.kyt - bt::LEDGE_TOP).abs() < 1e-9);
    // the bow narrows to the tip and the stern's corners are cut
    assert!(section(BOW).kw < 0.7 && section(STERN - 0.05).kw < 1.1);
}

#[test]
fn seats_inside_and_ways_out() {
    let mut v = build_btr60(4.1, 0.6, "245");
    let soup = Soup::of(&mut v.model, &|p: &str| !p.contains("antenna"));
    let s = seats();
    assert_eq!(s.len(), 11);
    assert_eq!(s.iter().filter(|x| x.kind == SeatKind::Troop).count(), 8);
    let ex = exit_points();
    assert_eq!(ex.len(), s.len());
    for (i, st) in s.iter().enumerate() {
        // inside the hull's section at the seat's station, the eye under the roof (the gunner's under the turret's top)
        let sec = section(st.hip[2]);
        let roof = if st.kind == SeatKind::Gunner { bt::TURRET_TOP } else { sec.top };
        assert!(st.eye[1] < roof - 0.05, "seat {i}: eye {:.2} roof {:.2}", st.eye[1], roof);
        assert!(st.hip[1] > bt::FLOOR_Y + 0.25, "seat {i}: hip {:.2}", st.hip[1]);
        assert!(st.hip[0].abs() < sec.kw - 0.3, "seat {i}: x {:.2}", st.hip[0]);
        // something to sit on under the hip (a cushion within 15 cm)
        let hit = soup.ray(Vector3::new(st.hip[0], st.hip[1] + 0.02, st.hip[2]), Vector3::new(0.0, -1.0, 0.0));
        assert!(hit.is_some_and(|h| h.0 < 0.15), "seat {i}: nothing under the hip ({hit:?})");
        // looking forward from the eye: open space for 0.3 m, then a wall seen from inside
        let fwd = soup.ray(Vector3::new(st.eye[0], st.eye[1], st.eye[2]), Vector3::new(0.0, 0.0, -1.0));
        assert!(fwd.is_some_and(|h| h.0 > 0.25), "seat {i}: forward {fwd:?}");
        // the way out is a hatch on the roof, near enough to reach
        let e = ex[i];
        assert!(e[1] > 1.9 && (e[2] - st.hip[2]).abs() < 1.6, "seat {i}: exit {e:?}");
    }
    // the hatches open
    v.animate(&Btr60Look { crew_hatch: [1.0, 1.0], troop_hatch: [1.0, 1.0], visors_shut: 1.0, ..Default::default() });
}

#[test]
fn triangles_per_level() {
    let v = build_btr60(4.1, 0.6, "245");
    let tris = |o| {
        let mut n = 0;
        for m in v.model.graph.subtree(o) {
            if let Some(mesh) = v.model.scene.meshes.get(&m) {
                let g = &mesh.geometry;
                n += g.index.as_ref().map_or(g.position().count(), |i| i.count()) / 3;
            }
        }
        n
    };
    let (near, far) = (tris(v.near), tris(v.far));
    println!("btr60 triangles: near {near} far {far}");
    assert!(near < 120_000 && far < 1_500, "near {near} far {far}");
}

/// The wheel arches are closed: a ray from the side over each tyre stops on the near side (the plate, the arch's shell or
/// its inner wall), never passing through the hull.
#[test]
fn the_arches_are_closed() {
    let mut v = build_btr60(4.1, 0.6, "245");
    let soup = Soup::of(&mut v.model, &|p: &str| !p.contains("antenna"));
    for &a in &bt::AXLES {
        for y in [0.80, 1.0, 1.10, 1.15, 1.2, 1.25] {
            for dz in [-0.6, -0.3, 0.0, 0.3, 0.6] {
                for s in [-1.0, 1.0] {
                    let h = soup.ray(Vector3::new(s * 3.0, y, a + dz), Vector3::new(-s, 0.0, 0.0));
                    assert!(h.as_ref().is_some_and(|h| h.1.x * s > 0.5), "axle {a} y {y} dz {dz} side {s}: {h:?}");
                }
            }
        }
    }
}

/// The visor covers lie on the glacis over the windows when shut; up, the driver and the commander see out through the
/// windows.
#[test]
fn visors_cover_the_windows() {
    let x = (bt::WINDOW_X[0] + bt::WINDOW_X[1]) / 2.0;
    let z = (bt::WINDOW_Z[0] + bt::WINDOW_Z[1]) / 2.0;
    let y = section(z).top;
    let mut v = build_btr60(4.1, 0.6, "245");
    v.animate(&Btr60Look { visors_shut: 1.0, ..Default::default() });
    let soup = Soup::of(&mut v.model, &|_| true);
    for s in [-1.0, 1.0] {
        let h = soup.ray(Vector3::new(s * x, y + 1.0, z), Vector3::new(0.0, -1.0, 0.0)).unwrap();
        assert!(
            h.2.ends_with("visorCover") && (h.1.y - y).abs() < 0.08,
            "shut: {} at {:.3}, the glacis {y:.3}",
            h.2,
            h.1.y
        );
    }
    v.animate(&Btr60Look::default());
    let soup = Soup::of(&mut v.model, &|_| true);
    for st in &seats()[..2] {
        let e = Vector3::new(st.eye[0], st.eye[1], st.eye[2]);
        let d = Vector3::new(st.eye[0], y - 0.03, z).sub(e).normalize();
        let h = soup.ray(e, d).unwrap();
        println!("{:?}: looks out through {} at {:.2} m", st.kind, h.2, h.0);
        assert!(h.2.ends_with("window"), "{:?}: {}", st.kind, h.2);
    }
}
