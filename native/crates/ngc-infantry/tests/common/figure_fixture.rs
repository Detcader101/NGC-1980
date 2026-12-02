#![allow(dead_code)]
use ngc_infantry::sdfmesh::*;
pub fn fixture(kind: &str) -> SdfKit {
    let mut k = SdfKit::new();
    let mut mat = Material::new(0x668855);
    mat.erdl = 0.7;
    mat.rough = 0.8.into();
    mat.fold = 0.3.into();
    let o = Options { material: Some(mat), skin: Some("root".into()), k: 0.015, ..Options::default() };
    match kind {
        "sphere" => {
            k.sphere([0.0; 3], 0.1, o);
        }
        "capsule" => {
            k.capsule([0.0; 3], [0.0, 0.2, 0.0], 0.06, 0.035, o);
        }
        "box" => {
            k.rbox([0.0; 3], [0.1, 0.08, 0.06], 0.01, Some(&[0.1, 0.2, -0.1]), o);
        }
        _ => {
            k.ellip([0.0; 3], [0.1, 0.16, 0.08], Some(&[0.1, 0.2, 0.3]), o.clone());
            k.capsule([0.0; 3], [0.15, 0.1, 0.0], 0.045, 0.025, o.clone());
            k.torus([0.0, -0.1, 0.0], 0.08, 0.015, Some(&[0.2, 0.0, 0.0]), o.clone(), 1.0, 1.0);
            k.ecyl([0.0, 0.12, 0.0], 0.05, 0.06, 0.06, 0.006, None, o.clone());
            k.band([0.0, 0.05, 0.0], 0.08, 0.09, 0.02, 0.008, None, o.clone(), 0.002);
            k.sphere([0.0, 0.05, 0.08], 0.025, Options { sub: true, ..o });
            k.plane(
                [0.0, -0.145, 0.0],
                [0.0, -1.0, 0.0],
                [-0.2, -0.3, -0.2, 0.2, -0.1, 0.2],
                Options { k: 0.002, ..Options::default() },
            );
        }
    }
    k
}
pub fn snapshot(s: &Surface) -> serde_json::Value {
    use serde_json::{Value, json};
    json!({"pos":s.pos,"nor":s.nor,"col":s.col,"fig":s.fig,"rm":s.rm,"pt":s.pt,"skinAcc":s.skin_acc.iter().map(|a|Value::Object(a.iter().map(|(k,v)|(k.clone(),(*v).into())).collect())).collect::<Vec<_>>(),"index":s.index,"tris":s.tris,"verts":s.verts,"cell":s.cell})
}
