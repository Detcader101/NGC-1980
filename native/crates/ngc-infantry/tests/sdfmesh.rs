use ngc_golden::{Acc, Golden, Tol, f64s};
use ngc_infantry::sdfmesh::*;
use serde_json::{Value, json};
#[path = "common/figure_fixture.rs"]
mod fixtures;
use fixtures::fixture;
fn skin(v: &Value) -> Skin {
    if let Some(s) = v.as_str() {
        return s.into();
    }
    Skin::Chain {
        bones: v["bones"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect(),
        joints: v["joints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|j| Joint {
                p: f64s(&j["p"]).try_into().unwrap(),
                ax: f64s(&j["ax"]).try_into().unwrap(),
                r: j["r"].as_f64().unwrap(),
            })
            .collect(),
    }
}
fn obj(a: Vec<(String, f64)>) -> Value {
    Value::Object(a.into_iter().map(|(k, v)| (k, v.into())).collect())
}
pub fn snapshot(s: &Surface) -> Value {
    json!({"pos":s.pos,"nor":s.nor,"col":s.col,"fig":s.fig,"rm":s.rm,"pt":s.pt,"skinAcc":s.skin_acc.iter().map(|a|obj(a.clone())).collect::<Vec<_>>(),"index":s.index,"tris":s.tris,"verts":s.verts,"cell":s.cell})
}
#[test]
fn original_surface_and_weight_goldens() {
    let mut acc = Acc::new("SDF mesh", Tol::DEFAULT);
    let mut exact = Acc::new("SDF weight arithmetic", Tol::EXACT);
    for c in Golden::load("infantry/sdfmesh.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        let a = &c["input"]["args"];
        match c["input"]["fn"].as_str().unwrap() {
            "SdfKit.mesh" => {
                let k = fixture(name.split('/').next().unwrap());
                let s = k.mesh(a[1].as_f64().unwrap(), &MeshOptions::default()).unwrap();
                acc.json(&snapshot(&s), &c["output"], name);
            }
            "chainWeights" => {
                let mut out = vec![];
                chain_weights(
                    &skin(&a[0]),
                    a[1].as_f64().unwrap(),
                    a[2].as_f64().unwrap(),
                    a[3].as_f64().unwrap(),
                    &mut out,
                );
                exact.json(&obj(out), &c["output"], name);
            }
            "top4" => {
                let weights =
                    a[0].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap())).collect::<Vec<_>>();
                let bones = a[1]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_u64().unwrap() as usize))
                    .collect::<Vec<_>>();
                let (i, w) = top4(&weights, &bones);
                exact.json(&json!({"indices":i,"weights":w}), &c["output"], name);
            }
            _ => unreachable!(),
        }
    }
    assert!(acc.report());
    assert!(exact.report());
}
fn more(kind: &str, cell: f64, iters: usize) -> Surface {
    use ngc_core::jsmath as m;
    use std::rc::Rc;
    let mut k = SdfKit::new();
    let skin = Skin::Chain {
        bones: vec!["pelvis".into(), "chest".into(), "head".into()],
        joints: vec![
            Joint { p: [0.0; 3], ax: [0.0, 1.0, 0.0], r: 0.04 },
            Joint { p: [0.0, 0.12, 0.0], ax: [0.0, 1.0, 0.0], r: 0.03 },
        ],
    };
    let mut mat = Material::new(0x778855);
    mat.skin = 0.6;
    mat.paint = 0.2;
    mat.fold = Scalar::Function(Rc::new(|x, y, _| 0.2 + 0.1 * m::sin(x * 3.0 + y * 2.0)));
    mat.rough = Scalar::Function(Rc::new(|_, _, z| 0.6 + 0.1 * m::cos(z * 3.0)));
    let o = Options { k: 0.018, material: Some(mat), skin: Some(skin), ..Options::default() };
    k.ellip(
        [0.0; 3],
        [0.09, 0.14, 0.07],
        Some(&[0.1, -0.2, 0.05]),
        Options {
            disp: Some(Rc::new(|x, y, z| 0.002 * m::sin(y * 31.0 + x * 8.0) * m::exp(-m::pow(z / 0.08, 2.0)))),
            disp_max: 0.002,
            ..o.clone()
        },
    );
    let mut mat = Material::new(0xbbaa88);
    mat.skin = 1.0;
    mat.fold = 0.1.into();
    mat.rough = 0.5.into();
    k.capsule([0.0, 0.06, 0.0], [0.12, 0.16, 0.01], 0.04, 0.024, Options { material: Some(mat), ..o.clone() });
    if kind == "field" {
        k.field(
            Rc::new(|x, y, z| m::hypot3(x + 0.08, y + 0.04, z) - 0.055),
            [-0.15, -0.12, -0.07, -0.01, 0.03, 0.07],
            Options { k: 0.012, ..o.clone() },
        );
    }
    if kind == "fold" {
        k.rbox([0.0, 0.03, -0.03], [0.04, 0.02, 0.04], 0.007, Some(&[0.0, 0.1, 0.0]), Options { sub: true, ..o });
    }
    let mut opts = MeshOptions { iters, ..MeshOptions::default() };
    if kind == "band" {
        opts.band = Some(1.6);
    }
    if kind == "clip" {
        opts.clip = Some([-0.11, -0.12, -0.08, 0.16, 0.2, 0.08]);
        opts.clip_fn = Some(Rc::new(|_, _, z| z - 0.035));
    }
    if kind == "paint" {
        opts.paint = Some(Rc::new(|_, y, _, _, ny, _| if ny < -0.2 && y < 0.02 { Some(0x242828) } else { None }));
    }
    k.mesh(cell, &opts).unwrap()
}
#[test]
fn custom_fields_displacement_paint_clip_band_and_projection() {
    let mut a = Acc::new("SDF custom callbacks", Tol::DEFAULT);
    for c in Golden::load("infantry/sdfmesh-more.reference.json").cases() {
        let args = &c["input"]["args"];
        let s = more(args[0].as_str().unwrap(), args[1].as_f64().unwrap(), args[2].as_u64().unwrap() as usize);
        a.json(&snapshot(&s), &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
