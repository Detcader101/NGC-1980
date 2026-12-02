//! m151model.js against tools/golden/models/ground-m151model.mjs: the build (tree, every geometry, the handles,
//! M151_DIMS), the variants and the animation in sequence (one state placed in the world: the arms' lookAt defect),
//! charModel on and off, every material.

mod common;

use common::{Count, check_build_case, check_materials_case, check_state, look_of, totals};
use ngc_golden::{Golden, f64s};
use ngc_models_ground::m151model::{build_m151_mesh, m151_dims};
use ngc_models_ground::modelkit::reset_caches;

#[test]
fn m151_against_the_js() {
    reset_caches();
    let g = Golden::load("models/ground-m151model.json");
    let mut api = build_m151_mesh(|_| {});
    let b = &g.case("build")["output"];
    // M151_DIMS
    let d = m151_dims();
    let dw = &b["dims"];
    for (k, v) in [
        ("ZF", d.zf),
        ("ZR", d.zr),
        ("XT", d.xt),
        ("R", d.r),
        ("L", d.l),
        ("W", d.w),
        ("FRONT", d.front),
        ("REAR", d.rear),
        ("BELT", d.belt),
        ("HOOD", d.hood),
        ("COWL", d.cowl),
        ("FLOOR", d.floor),
        ("SILL", d.sill),
        ("ROCK", d.rock),
        ("FENDER", d.fender),
        ("XS", d.xs),
        ("XF", d.xf),
        ("XH", d.xh),
        ("BUMPER", d.bumper),
    ] {
        assert_eq!(v, dw[k].as_f64().unwrap(), "M151_DIMS.{k}");
    }
    let h = &b["handles"];
    let ix = |k: &str| h[k].as_u64().unwrap();
    let mut hs = vec![
        (ix("screen"), api.screen),
        (ix("top"), api.top),
        (ix("mount"), api.mount),
        (ix("gun"), api.gun),
        (ix("star"), api.star),
        (ix("spare"), api.spare),
    ];
    for (j, o) in f64s(&h["shell"]).iter().zip(&api.shell) {
        hs.push((*j as u64, *o));
    }
    for (w, ww) in api.wheels.iter().zip(h["wheels"].as_array().unwrap()) {
        for (k, o) in [("corner", w.corner), ("steer", w.steer_g), ("wm", w.wm), ("arm", w.arm), ("spring", w.spring)] {
            hs.push((ww[k].as_u64().unwrap(), o));
        }
        assert_eq!(w.side, ww["side"].as_f64().unwrap());
    }
    let (mut pairing, _) = check_build_case("m151 build", &mut api.model, b, &hs);
    println!("m151 totals: {}", totals(&api.model, &[]));
    let mut c = Count::default();
    for k in 0.. {
        let Some(case) = g.cases().find(|x| x["name"] == format!("anim-{k}")) else { break };
        let s = &case["input"];
        if let Some(v) = s.get("variant") {
            api.set_variant(|o| {
                for (key, val) in v.as_object().unwrap() {
                    let val = val.as_str().unwrap().to_string();
                    match key.as_str() {
                        "screen" => o.screen = val,
                        "top" => o.top = val,
                        "mount" => o.mount = val,
                        _ => panic!("variant {key}"),
                    }
                }
            });
        }
        if let Some(p) = s.get("place") {
            let p = f64s(p);
            let root = api.model.root;
            api.model.graph[root].position = ngc_core::three::Vector3::new(p[0], p[1], p[2]);
            ngc_models_ground_rot_y(&mut api.model, root, p[3]);
        }
        if let Some(l) = s.get("look") {
            api.animate(&look_of(l));
        }
        if let Some(on) = s.get("char").and_then(|v| v.as_bool()) {
            api.char_model(on);
        }
        check_state(&format!("m151 anim-{k}"), &mut api.model, &case["output"], &mut pairing, &mut c);
    }
    println!("m151 animation: {}", c.share());
    let canv: Vec<(String, u32, u32)> = api.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
    check_materials_case("m151", &api.model, &pairing, &g.case("materials")["output"], &canv);
}

fn ngc_models_ground_rot_y(md: &mut ngc_geo::Model, o: ngc_core::three::ObjId, y: f64) {
    let mut e = md.graph[o].rotation();
    e.y = y;
    md.graph[o].set_rotation(e);
}
