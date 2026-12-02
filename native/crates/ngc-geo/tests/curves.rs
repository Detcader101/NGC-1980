//! The curves against three.js r170 itself: native/golden/geo/curves.json (exporter: tools/golden/geo/curves.mjs).
//! Cases without a transcendental inside must give three's bits; the others (ellipses, arcs, centripetal / chordal
//! Catmull-Rom, every Frenet frame) are compared at Tol::DEFAULT with the bit-identical share printed.

mod common;

use common::shapes::{AnyCurve, make_curve};
use ngc_core::three::{Vector2, Vector3};
use ngc_geo::curves::{Curve, Point, compute_frenet_frames};
use ngc_golden::{Golden, Stats, Tol, compare, f64_of, f64s};

const US: [f64; 7] = [0.0, 0.1, 0.25, 0.5, 0.77, 0.999, 1.0];

fn flat<P: Point>(v: &[P]) -> Vec<f64> {
    v.iter().flat_map(|p| p.comps()[..P::DIM].to_vec()).collect()
}

/// Every query of the exporter, in its order, as (field, values).
fn queries<P: Point>(k: &dyn Curve<P>, n: usize, spaced: usize) -> Vec<(&'static str, Vec<f64>)> {
    let mut out = Vec::new();
    out.push(("points", flat(&k.get_points(n))));
    out.push(("spaced", flat(&k.get_spaced_points(spaced))));
    let length = k.get_length();
    out.push(("length", vec![length]));
    out.push(("lengths", k.get_lengths(16)));
    out.push(("length2", vec![k.get_length()]));
    out.push(("at", flat(&US.iter().map(|&u| k.get_point_at(u)).collect::<Vec<_>>())));
    out.push(("point", flat(&US.iter().map(|&u| k.get_point(u)).collect::<Vec<_>>())));
    out.push(("tangent", flat(&US.iter().map(|&u| k.get_tangent(u)).collect::<Vec<_>>())));
    out.push(("tangentAt", flat(&US.iter().map(|&u| k.get_tangent_at(u)).collect::<Vec<_>>())));
    out.push(("utot", US.iter().map(|&u| k.get_u_to_t_mapping(u, None)).collect()));
    out.push(("utotDist", [0.3, 0.9].iter().map(|f| k.get_u_to_t_mapping(0.0, Some(f * length))).collect()));
    out
}

#[derive(Default)]
struct Tot {
    n: usize,
    exact: usize,
    worst: f64,
    worst_abs: f64,
}
impl Tot {
    fn add(&mut self, s: &Stats, got: &[f64], want: &[f64]) {
        self.n += s.n;
        self.exact += s.exact;
        for (g, w) in got.iter().zip(want) {
            let d = (g - w).abs();
            self.worst_abs = self.worst_abs.max(d);
            // relative error only where it means something (above the 1e-12 absolute floor)
            if g.abs().max(w.abs()) > 1e-12 {
                self.worst = self.worst.max(d / g.abs().max(w.abs()));
            }
        }
    }
    fn print(&self, label: &str) {
        println!(
            "{label}: {} values, {} bit-identical ({:.3} %), worst rel err {:.3e} (values above 1e-12), worst abs err {:.3e}",
            self.n,
            self.exact,
            100.0 * self.exact as f64 / self.n.max(1) as f64,
            self.worst,
            self.worst_abs
        );
    }
}

#[test]
fn curves_match_three() {
    let gold = Golden::load("geo/curves.json");
    let (mut ex, mut tr, mut fr) = (Tot::default(), Tot::default(), Tot::default());
    for c in gold.cases() {
        let name = c["name"].as_str().unwrap();
        let input = &c["input"];
        let exact = input["exact"].as_bool().unwrap();
        let n = input["n"].as_u64().unwrap() as usize;
        let spaced = input["spaced"].as_u64().unwrap() as usize;
        let frames = input["frames"].as_u64().unwrap() as usize;
        let curve = make_curve(&input["curve"]);
        let got = match &curve {
            AnyCurve::D2(k) => queries::<Vector2>(k.as_ref(), n, spaced),
            AnyCurve::D3(k) => queries::<Vector3>(k.as_ref(), n, spaced),
        };
        let tol = if exact { Tol::EXACT } else { Tol::DEFAULT };
        for (field, vals) in got {
            let want = &c["output"][field];
            let w = if want.is_array() { f64s(want) } else { vec![f64_of(want)] };
            let st = compare(&format!("{name}.{field}"), &vals, &w, tol);
            assert!(st.bad == 0, "{}", st.summary());
            if exact { ex.add(&st, &vals, &w) } else { tr.add(&st, &vals, &w) }
        }
        if frames > 0 {
            let AnyCurve::D3(k) = &curve else { panic!("frames on a 2D curve") };
            for (closed, key) in [(false, "frames"), (true, "framesClosed")] {
                let f = compute_frenet_frames(k.as_ref(), frames, closed);
                let w = &c["output"][key];
                for (part, v) in [("tangents", &f.tangents), ("normals", &f.normals), ("binormals", &f.binormals)] {
                    let (g, wv) = (flat(v), f64s(&w[part]));
                    let st = compare(&format!("{name}.{key}.{part}"), &g, &wv, Tol::DEFAULT);
                    assert!(st.bad == 0, "{}", st.summary());
                    fr.add(&st, &g, &wv);
                }
            }
        }
    }
    ex.print("curves without a transcendental (EXACT)");
    tr.print("ellipses, arcs, centripetal / chordal Catmull-Rom (DEFAULT)");
    fr.print("Frenet frames (DEFAULT)");
}

/// The arc-length cache goes stale as three's does: move a point after a length query and the length stays until
/// `update_arc_lengths`.
#[test]
fn arc_length_cache_is_kept_like_three() {
    let mut l = ngc_geo::curves::LineCurve::new(Vector2::new(0.0, 0.0), Vector2::new(3.0, 4.0));
    let a = l.get_length();
    assert!((a - 5.0).abs() < 1e-12);
    l.v2 = Vector2::new(6.0, 8.0);
    assert_eq!(l.get_length(), a);
    l.update_arc_lengths();
    assert!((l.get_length() - 10.0).abs() < 1e-12);
}
