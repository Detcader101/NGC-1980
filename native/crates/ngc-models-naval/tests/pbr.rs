//! The PBR Mk II (a native unit, pbrmodel.rs) against NAVSHIPS 0905-074-9010 fig. 2-1: the hull's profile (deck edge
//! to keel) and plan (half beam) fit, the hull's orientation (outward faces), Table 1-1's figures, the crew stations.
//! `NGC_FIT_PNG=<dir> cargo test -p ngc-models-naval --test pbr -- --nocapture` also writes the overlays.
#[path = "../../ngc-models-ground/tests/common/measure.rs"]
#[allow(dead_code)]
mod measure;

use measure::{Fit, Soup, View, mask_for, side_spans, top_spans};
use ngc_models_naval::pbrmodel::{CrewKind, build_pbr, pb, stations};
use ngc_models_naval::pbrtrace as trace;

const S: f64 = 100.0;

fn shell() -> Soup {
    let mut b = build_pbr();
    Soup::of(&mut b.model, &|p: &str| p.ends_with("/shell"))
}

fn fits() -> Vec<(&'static str, Fit)> {
    let soup = shell();
    // the profile's spans: keel to deck edge
    let side_cols: Vec<(f64, Option<f64>, Option<f64>)> = trace::SIDE.iter().map(|c| (c.0, c.1, c.3)).collect();
    let side = side_spans(&side_cols);
    let top = top_spans(&trace::TOP);
    let png = std::env::var("NGC_FIT_PNG").ok();
    let mut out = vec![];
    // aft of the step the profile's bottom is the jets' nozzles (not the shell): compared forward of it
    for (name, view, spans, keep) in [
        ("side", View::Side, &side, (|z: f64| z < pb::STEP_Z - 0.02) as fn(f64) -> bool),
        ("top", View::Top, &top, |_: f64| true),
    ] {
        let mask = mask_for(&soup, view, spans, S, 0.5);
        let fit = mask.fit(spans, &keep, false);
        if let Some(dir) = &png {
            let _ = std::fs::write(format!("{dir}/pbr-{name}.png"), mask.overlay_spans_png(spans));
        }
        println!(
            "pbr {name:5} n {:5} IoU {:.4}  max gap {:.3} m ({:.2} %) at {:.2} {}  mean {:.3}  worst {}",
            fit.n,
            fit.iou,
            fit.max_gap,
            100.0 * fit.max_gap / pb::LENGTH,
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
fn two_view_fit() {
    for (name, f) in fits() {
        assert!(f.n > 300, "{name}: {} stations", f.n);
        assert!(f.iou >= 0.97, "{name}: IoU {:.4} under 0.97", f.iou);
    }
}

#[test]
fn hull_faces_outward() {
    // the divergence theorem: a closed shell wound outward encloses a positive volume
    let soup = shell();
    let mut v = 0.0;
    for t in &soup.tris {
        let [a, b, c] = t.p;
        v += a.dot(b.cross(c)) / 6.0;
    }
    let mut b = build_pbr();
    let all = Soup::of(&mut b.model, &|_: &str| true);
    println!("pbr shell volume {v:.2} m3; triangles: shell {}, all {}", soup.tris.len(), all.tris.len());
    // the hull from keel to deck edge: about 9.7 x 3.5 x 1.5 m with a fine bow and a V bottom
    assert!(v > 20.0 && v < 45.0, "volume {v}");
}

#[test]
fn table_1_1() {
    let first = trace::SIDE.iter().find(|c| c.1.is_some()).unwrap().0;
    let last = trace::SIDE.iter().rev().find(|c| c.1.is_some()).unwrap().0;
    // the profile's hull is Table 1-1's 31 ft 11 in (the calibration), the canopy at its 9 ft 9 in
    assert!((last - first - pb::LENGTH).abs() < 0.03, "length {}", last - first);
    assert!((pb::CANOPY - 2.972).abs() < 1e-3);
    let mut b = build_pbr();
    let all = Soup::of(&mut b.model, &|_: &str| true);
    let mut top = f64::NEG_INFINITY;
    for t in &all.tris {
        for p in t.p {
            top = top.max(p.y);
        }
    }
    // the radio antenna's tip, sheet 2: 4.78 m over the baseline
    assert!((top - 4.78).abs() < 0.03, "top {top}");
}

#[test]
fn crew_stations() {
    let s = stations();
    assert_eq!(s.len(), 4);
    assert_eq!(s.iter().filter(|x| x.kind == CrewKind::Coxswain).count(), 1);
    for x in &s {
        assert!(x.feet[0].abs() < pb::BEAM / 2.0 && x.eye[1] > x.feet[1] && x.eye[1] < pb::CANOPY);
    }
}
