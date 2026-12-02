use ngc_golden::{Acc, Golden, Tol, f64s};
use ngc_infantry::{headcodec::Surface, sdfsimplify::*};
use serde_json::{Value, json};
fn surface(s: &Value) -> Surface {
    Surface {
        pos: f64s(&s["pos"]),
        nor: f64s(&s["nor"]),
        col: f64s(&s["col"]),
        fig: f64s(&s["fig"]),
        rm: f64s(&s["rm"]),
        pt: if s["pt"].is_null() { vec![] } else { f64s(&s["pt"]) },
        skin_acc: s["skinAcc"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap())).collect())
            .collect(),
        index: s["index"].as_array().unwrap().iter().map(|i| i.as_u64().unwrap() as usize).collect(),
        verts: s["verts"].as_u64().unwrap() as usize,
        tris: s["tris"].as_u64().unwrap() as usize,
        cell: s["cell"].as_f64().unwrap(),
    }
}
fn snapshot(s: &Surface) -> Value {
    json!({"pos":s.pos,"nor":s.nor,"col":s.col,"fig":s.fig,"rm":s.rm,"pt":s.pt,"skinAcc":s.skin_acc.iter().map(|a|Value::Object(a.iter().map(|(k,v)|(k.clone(),(*v).into())).collect())).collect::<Vec<_>>(),"index":s.index,"tris":s.tris,"verts":s.verts,"cell":s.cell})
}
#[test]
fn original_surface_simplification_and_cuts() {
    let mut a = Acc::new("SDF simplification/cuts", Tol::EXACT);
    for c in Golden::load("infantry/sdfsimplify.reference.json").cases() {
        let args = &c["input"]["args"];
        let s = surface(&args[0]);
        let next = match c["input"]["fn"].as_str().unwrap() {
            "simplifySurface" => simplify_surface(&s, args[1].as_u64().unwrap() as usize, None),
            "cutSurface" => cut_surface(&s, |_, y, _| y > 0.0),
            _ => unreachable!(),
        };
        a.json(&snapshot(&next), &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
