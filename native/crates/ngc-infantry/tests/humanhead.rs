#[path = "common/figure_fixture.rs"]
mod fixtures;
use ngc_golden::{Acc, Golden, Tol, f64s};
use ngc_infantry::{
    humanfig::{self, HumanFigures},
    humanhead,
    sdfmesh::MeshOptions,
};
#[test]
fn all_head_shapes_material_masks_and_fine_fallback() {
    let mut attrs = Acc::new("head float32 surface arrays", Tol::F32);
    let mut skin = Acc::new("head unrounded skin weights", Tol::DEFAULT);
    let mut exact = Acc::new("head topology and metadata", Tol::EXACT);
    let mut pure = Acc::new("head curves and face selection", Tol::EXACT);
    let mut figures = HumanFigures::new();
    for c in Golden::load("infantry/humanhead.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        let a = &c["input"]["args"];
        let op = c["input"]["fn"].as_str().unwrap();
        if op == "faceFor" {
            pure.val(
                humanfig::face_for(a[0].as_u64().unwrap() as usize, a[1].as_u64().map(|v| v as u32), a[2] == true)
                    as f64,
                &c["output"],
                || name.to_owned(),
            );
            continue;
        }
        if op.starts_with("__golden") {
            let knots: Vec<[f64; 2]> = a[0].as_array().unwrap().iter().map(|v| f64s(v).try_into().unwrap()).collect();
            let y = a[1].as_f64().unwrap();
            let got =
                if op == "__goldenCurve" { humanhead::Curve::new(&knots).at(y) } else { humanhead::spline(&knots, y) };
            pure.val(got, &c["output"], || name.to_owned());
            continue;
        }
        let opts = &a[3];
        let s = match op {
            "headSurfaceFor" => {
                figures.head_surface_for(a[0].as_u64().unwrap() as usize, a[1].as_str().unwrap(), a[2].as_f64())
            }
            "headTop" => humanhead::head_top(a[0].as_u64().unwrap() as usize, a[1] == true),
            "headSdf" => {
                humanhead::head_sdf(a[0].as_u64().unwrap() as usize, a[1]["low"] == true, a[1]["noHair"] == true)
                    .mesh(
                        a[2].as_f64().unwrap(),
                        &MeshOptions {
                            band: opts["band"].as_f64(),
                            iters: opts["iters"].as_u64().unwrap_or(3) as usize,
                            clip: opts["clip"].as_array().map(|_| f64s(&opts["clip"]).try_into().unwrap()),
                            ..Default::default()
                        },
                    )
                    .unwrap()
            }
            _ => panic!("unknown {op}"),
        };
        let mut out = fixtures::snapshot(&s);
        let mut want = c["output"].clone();
        for k in ["pos", "nor", "col", "fig", "rm", "pt"] {
            attrs.json(&out[k], &want[k], &format!("{name}/{k}"));
            out.as_object_mut().unwrap().remove(k);
            want.as_object_mut().unwrap().remove(k);
        }
        skin.json(&out["skinAcc"], &want["skinAcc"], name);
        out.as_object_mut().unwrap().remove("skinAcc");
        want.as_object_mut().unwrap().remove("skinAcc");
        exact.json(&out, &want, name);
    }
    let ok = attrs.report() & skin.report() & exact.report() & pure.report();
    assert!(ok);
}

#[test]
fn original_facebench_head_bank_and_head_budgets() {
    let d = humanfig::data();
    assert_eq!(d["headKey"], d["headBankKey"], "head bank is stale: run node tools/facebake.mjs");
    let mut figures = HumanFigures::new();
    for lod in ["hero", "near", "crew", "mid", "crowd", "far"] {
        for face in 0..d["FACES"].as_array().unwrap().len() {
            let surface = figures.head_surface_for(face, lod, None);
            let limit = match lod {
                "hero" => Some(18840),
                "near" => Some(4668),
                "crew" => Some(2860),
                _ => None,
            };
            if let Some(limit) = limit {
                assert!(surface.tris <= limit + 40, "{lod} face {face}: head {} > {limit}", surface.tris);
            }
        }
    }
}
