#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::humanfig::HumanFigures;
use serde_json::json;
#[test]
fn original_facebench_marine_budgets_and_kneel() {
    let mut f = HumanFigures::new();
    for lod in ["hero", "near", "crew", "mid", "crowd", "far"] {
        for face in 0..5 {
            let g=f.marine_geometry(&json!({"lod":lod,"face":face,"helmet":true,"vest":true,"sleeves":"down","hands":"grip","frags":0,"camo":"og107"}));
            let limit = match lod {
                "hero" => Some(75912),
                "near" => Some(22620),
                "crew" => Some(14600),
                _ => None,
            };
            if let Some(limit) = limit {
                assert!(g.index.as_ref().unwrap().count() / 3 <= limit, "{lod} face {face}: Marine budget {limit}");
            }
        }
    }
    let g = f.person_geometry("marine", &json!({"lod":"crew","hands":"grip"}));
    let cp = ngc_infantry::humanfig::crew_pose("kneel", None, &json!({}));
    let mut g = ngc_infantry::humanfig::baked_person(&g, &cp.pose, Some(cp.pelvis));
    g.compute_bounding_box();
    let min_y = g.bounding_box.unwrap().min.y;
    assert!(min_y > -0.03 && min_y < 0.04, "kneel: lowest point {min_y} m (expected on the floor)");
    println!("PASS original facebench Marine budgets, kneel lowest point {min_y}m");
}
#[test]
fn source_marine_assembly_and_lids() {
    let mut figures = HumanFigures::new();
    let mut tally = geometry::Tally::default();
    let mut lids = Acc::new("Marine source eyelid float32 target", Tol::F32);
    for c in Golden::load("infantry/marine-figures.reference.json").cases() {
        let o = &c["input"]["args"][0];
        let g = figures.marine_geometry(o);
        tally.add(geometry::check_geometry(c["name"].as_str().unwrap(), &g, &c["output"]["geometry"], false));
        let targets = figures.marine_lids(o).map(|a| vec![a.array.to_f64()]).unwrap_or_default();
        lids.json(&json!(targets), &c["output"]["lids"], c["name"].as_str().unwrap());
    }
    println!("{}", tally.summary("Marine source geometry"));
    assert!(lids.report());
}
