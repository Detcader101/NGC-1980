//! armorstations.js against tools/golden/models/ground-armorstations.mjs: the stations on the M60A3 and M113A2
//! interiors (tree, geometry, materials), the hit boxes by role, the labels, the hover marker, the update scripts.

mod common;

use common::{
    Count, Pairing, TexMap, check_build_case, check_geometry, check_material, check_materials_case, check_state,
    same_patch,
};
use ngc_core::three::ObjId;
use ngc_geo::Model;
use ngc_golden::{Golden, Value, f64s};
use ngc_models_ground::armorstations::{InteriorRef, StationsIn, build_stations};
use ngc_models_ground::m113model::build_m113_mesh;
use ngc_models_ground::tankinterior::{build_m113_interior, build_tank_interior};
use ngc_models_ground::tankmodel::build_m60a3_mesh;

fn as_root<T>(md: &mut Model, root: ObjId, f: impl FnOnce(&mut Model) -> T) -> T {
    let keep = md.root;
    md.root = root;
    let r = f(md);
    md.root = keep;
    r
}

#[test]
fn stations_against_the_js() {
    let g = Golden::load("models/ground-armorstations.json");
    for ty in ["m60", "m113"] {
        let (mut ext, mut ti, mut mi) = if ty == "m60" {
            (build_m60a3_mesh(3.7, 1.0).model, Some(build_tank_interior()), None)
        } else {
            (build_m113_mesh(8.3, 1.0, false, ("2-41IN", "C-12")).model, None, Some(build_m113_interior()))
        };
        let st = match (&mut ti, &mut mi) {
            (Some(t), _) => build_stations(InteriorRef::M60(t), &mut ext),
            (_, Some(m)) => build_stations(InteriorRef::M113(m), &mut ext),
            _ => unreachable!(),
        };
        let (md, roots, canvases) = match (&mut ti, &mut mi) {
            (Some(t), _) => {
                let r = vec![("group", t.model.root), ("gunner", t.gunner), ("commander", t.commander)];
                (&mut t.model, r, t.canvases.clone())
            }
            (_, Some(m)) => {
                let r = vec![("group", m.model.root)];
                (&mut m.model, r, m.canvases.clone())
            }
            _ => unreachable!(),
        };
        let b = &g.case(&format!("{ty}-build"))["output"];
        let mut pairing = Pairing::default();
        let mut objs_of = Vec::new();
        for (k, r) in &roots {
            let (p, objs) = as_root(md, *r, |md| check_build_case(&format!("{ty} stations {k}"), md, &b[*k], &[]));
            for (js, rs) in p.mat {
                pairing.pair(ty, js, &rs);
            }
            objs_of.push((*k, objs));
        }
        // hits by role
        for (role, hw) in b["hits"].as_object().unwrap() {
            let got = st.hits_for(role);
            let hw = hw.as_array().unwrap();
            assert_eq!(got.len(), hw.len(), "{ty}: hits for {role}");
            for (h, w) in got.iter().zip(hw) {
                assert_eq!(h.id, w["id"].as_str().unwrap(), "{ty} {role}: id");
                assert_eq!(h.size.to_vec(), f64s(&w["size"]), "{ty} {role} {}: size", h.id);
                let (rk, ix) = (w["at"][0].as_str().unwrap(), w["at"][1].as_u64().unwrap() as usize);
                let objs = &objs_of.iter().find(|(k, _)| *k == rk).unwrap().1;
                assert_eq!(objs[ix], h.mesh, "{ty} {role} {}: object", h.id);
            }
        }
        for (id, l) in b["labels"].as_object().unwrap() {
            assert_eq!(st.label_of(id), l.as_str().unwrap(), "{ty}: label {id}");
        }
        // the hover marker
        let hv = &b["hover"];
        let root = ext.root;
        assert_eq!(ext.graph[root].children().len() as u64, hv["lastChild"].as_u64().unwrap());
        assert_eq!(*ext.graph[root].children().last().unwrap(), st.hover);
        assert_eq!(hv["type"], "LineSegments");
        assert_eq!(ext.graph[st.hover].visible, hv["visible"].as_bool().unwrap());
        assert_eq!(ext.graph[st.hover].matrix_auto_update, hv["matrixAutoUpdate"].as_bool().unwrap());
        let part = &ext.scene.meshes[&st.hover];
        assert_eq!(part.render_order, hv["renderOrder"].as_f64().unwrap());
        let mut diffs = Vec::new();
        let (n, e) = check_geometry("hover", &part.geometry, &hv["geo"], &mut diffs);
        assert_eq!(n, e, "hover geometry: {diffs:?}");
        let mut tex = TexMap::default();
        check_material("hover", ext.material(&part.material).unwrap(), &hv["material"], &mut tex, &same_patch);
        // the script
        let mut c = Count::default();
        for k in 0.. {
            let Some(case) = g.cases().find(|x| x["name"] == format!("{ty}-step-{k}")) else { break };
            let s = &case["input"];
            let b_ = |k: &str| s["IN"].get(k).and_then(Value::as_bool).unwrap_or(false);
            let ra = s.get("V").map(|v| v["racks"]["readyAmmo"].clone()).unwrap_or(Value::Null);
            let rc = |k: &str| ra.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let ci = s.get("crewIn").cloned().unwrap_or(Value::Null);
            let cf = |k: &str| match ci.get(k) {
                Some(Value::String(u)) if u == "up" => Some(true),
                Some(Value::Bool(true)) => Some(false),
                Some(Value::String(_)) => Some(false),
                _ => None,
            };
            let si = StationsIn {
                master: b_("master"),
                power: b_("power"),
                stab: b_("stab"),
                pumps: b_("pumps"),
                ramp: b_("ramp"),
                vane: b_("vane"),
                ready: [rc("M735"), rc("M456"), rc("M393")],
                crew_in: [cf("gunner"), cf("commander"), cf("loader")],
            };
            st.update(md, &si);
            let out = &case["output"];
            for (rk, r) in &roots {
                let mut o = Value::Object(Default::default());
                o["objects"] = out[*rk].clone();
                o["materials"] = out["materials"].clone();
                as_root(md, *r, |md| check_state(&format!("{ty} step-{k} {rk}"), md, &o, &mut pairing, &mut c));
            }
        }
        println!("{ty} stations script: {}", c.share());
        let mut canv: Vec<(String, u32, u32)> = canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
        canv.extend(st.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)));
        check_materials_case(
            &format!("{ty} stations"),
            md,
            &pairing,
            &g.case(&format!("{ty}-materials"))["output"],
            &canv,
        );
    }
}
