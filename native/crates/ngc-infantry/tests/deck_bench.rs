//! Original peoplebench crowd contracts and figurequalitybench deck tape/coat assertions, unchanged bounds.
use ngc_core::three::{Color, Vector3};
use ngc_geo::BufferGeometry;
use ngc_infantry::{figinst, humanfig::HumanFigures};
use serde_json::json;
fn point(g: &BufferGeometry, i: usize) -> Vector3 {
    let p = g.position();
    Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i))
}
// three r170 Triangle.closestPointToPoint, as used by the source bench (private test helper).
fn closest(p: Vector3, a: Vector3, b: Vector3, c: Vector3) -> Vector3 {
    let ab = b.sub(a);
    let ac = c.sub(a);
    let ap = p.sub(a);
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p.sub(b);
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a.add_scaled_vector(ab, d1 / (d1 - d3));
    }
    let cp = p.sub(c);
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a.add_scaled_vector(ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b.add_scaled_vector(c.sub(b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a.add_scaled_vector(ab, vb * denom).add_scaled_vector(ac, vc * denom)
}
fn triangles(g: &BufferGeometry, torso_only: bool) -> Vec<[Vector3; 3]> {
    let a = g.attribute("aPaint").unwrap();
    let p = g.position();
    g.index
        .as_ref()
        .unwrap()
        .array
        .to_f64()
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|ids| {
            let ids: [usize; 3] = std::array::from_fn(|i| ids[i] as usize);
            if ids.iter().all(|i| a.get_x(*i) > 0.5)
                && (!torso_only || ids.iter().any(|i| p.get_y(*i) > 1.0 && p.get_y(*i) < 1.45))
            {
                Some(ids.map(|i| point(g, i)))
            } else {
                None
            }
        })
        .collect()
}
fn colour(g: &BufferGeometry, i: usize, c: Color) -> bool {
    let a = g.attribute("color").unwrap();
    ngc_core::jsmath::max(
        (a.get_x(i) - c.r).abs(),
        ngc_core::jsmath::max((a.get_y(i) - c.g).abs(), (a.get_z(i) - c.b).abs()),
    ) < 1e-6
}
fn gap(p: Vector3, host: &[[Vector3; 3]]) -> f64 {
    host.iter().fold(f64::INFINITY, |d, t| ngc_core::jsmath::min(d, closest(p, t[0], t[1], t[2]).distance_to(p)))
}
#[test]
fn original_production_deck_reflective_bands_and_baked_coat_fit() {
    let mut figures = HumanFigures::new();
    for lod in ["mid", "crowd", "far"] {
        let g = figures.deck_person_geometry(lod, 0, "open");
        let host = triangles(&g, true);
        let p = g.position();
        let c = Color::from_hex(0xb4b6a9 as f64);
        let mut max_gap = 0.0;
        let mut bands = vec![];
        for y in [1.11, 1.33] {
            for side in [-1.0, 1.0] {
                let mut count = 0;
                for i in 0..p.count() {
                    let x = p.get_x(i);
                    if (p.get_y(i) - y).abs() < 0.02
                        && x * side > 0.02
                        && x * side < 0.18
                        && p.get_z(i) < 0.0
                        && colour(&g, i, c)
                    {
                        count += 1;
                        max_gap = ngc_core::jsmath::max(max_gap, gap(point(&g, i), &host));
                    }
                }
                assert!(count >= 3, "{lod}: reflective float-coat patch survives on side{side}, height{y}");
                bands.push(count);
            }
        }
        assert!(max_gap < 0.0025, "{lod}: tape follows actual coat surface, maximum gap{max_gap}");
        println!("PASS production deck reflective bands {lod} bands{bands:?} maxGap{max_gap}");
        for pose in ["stand", "seated", "kneel"] {
            let g = figures.deck_crew_person(pose, &json!({"detail":lod,"face":0,"arms":"point"}));
            let host = triangles(&g, false);
            let a = g.attribute("aPaint").unwrap();
            for hex in [0xb4b6a9, 0x30342a] {
                let c = Color::from_hex(hex as f64);
                let mut max_gap = 0.0;
                let mut count = 0;
                for i in 0..g.position().count() {
                    if a.get_x(i) == 0.0 && colour(&g, i, c) {
                        count += 1;
                        max_gap = ngc_core::jsmath::max(max_gap, gap(point(&g, i), &host));
                    }
                }
                assert!(count >= 3 && max_gap < 0.0025, "{lod}/{pose}: sewn patch{hex} follows the coat, gap{max_gap}");
                println!("PASS baked float-coat fit {lod}/{pose} patch{hex} count{count} maxGap{max_gap}");
            }
        }
    }
}
#[test]
fn original_instanced_crowd_contract() {
    let mut f = HumanFigures::new();
    let g = figinst::rest_deck_person(&mut f, "crowd");
    let again = figinst::rest_deck_person(&mut f, "crowd");
    assert_eq!(g, again);
    for a in ["aLimb", "aFig", "aRM"] {
        assert_eq!(g.attribute(a).unwrap().count(), g.position().count());
    }
    assert!(!g.has_attribute("skinIndex") && !g.has_attribute("skinWeight"));
    let w = g.attribute("aLimb").unwrap();
    for i in 0..w.count() {
        assert!(w.get_x(i) + w.get_y(i) + w.get_z(i) + w.get_w(i) <= 1.00001);
    }
}
