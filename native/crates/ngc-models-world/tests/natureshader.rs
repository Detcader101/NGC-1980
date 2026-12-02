//! The nature and outcrop shaders' formulas (src/natureshader.rs) against a hand transcription of the same GLSL in JS
//! (native/golden/models/nature-shader.json, exporter tools/golden/models/nature-shader.mjs): a transcription checked
//! against itself, at Tol::DEFAULT, on 200 seeded inputs per function. And NATURE_TERRAIN_GLSL verbatim.

use ngc_golden::{Acc, Golden, Tol, Value, sha256_hex};
use ngc_models_world::nature::MatKind;
use ngc_models_world::natureshader::*;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn v3(v: &Value) -> V3 {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}
fn v4(v: &Value) -> [f64; 4] {
    [f(&v[0]), f(&v[1]), f(&v[2]), f(&v[3])]
}
fn v2(v: &Value) -> [f64; 2] {
    [f(&v[0]), f(&v[1])]
}

#[test]
fn the_shader_formulas_match_the_transcription() {
    let gold = Golden::load("models/nature-shader.json");
    let mut acc = Acc::new("nature-shader", Tol::DEFAULT);
    let mut n = 0;
    for c in gold.case("natRot")["output"].as_array().unwrap() {
        let m = nat_rot(v4(&c["aR"]));
        for col in 0..3 {
            for row in 0..3 {
                acc.val(m[col][row], &c["m"][col][row], || format!("natRot {n}"));
            }
        }
        n += 1;
    }
    for (i, c) in gold.case("vertex")["output"].as_array().unwrap().iter().enumerate() {
        let w = &c["vin"];
        let vin = NatVertexIn {
            position: v3(&w["position"]),
            a_p: v4(&w["aP"]),
            a_r: v4(&w["aR"]),
            a_sway: f(&w["aSway"]),
            a_leaf: f(&w["aLeaf"]),
        };
        let eye = v3(&c["eye"]);
        let out = nat_vertex(&vin, c["clutter"].as_bool().unwrap(), f(&c["uClutR"]), f(&c["uWind"]), eye);
        for k in 0..3 {
            acc.val(out[k], &c["out"][k], || format!("vertex {i}"));
        }
        acc.val(clutter_shrink(vin.a_p, vin.a_r[3], f(&c["uClutR"]), eye), &c["shrink"], || format!("shrink {i}"));
        let wd = nat_wind(vin.position, vin.a_sway, f(&c["ph"]), vin.a_leaf, f(&c["uWind"]));
        acc.val(wd[0], &c["wind"][0], || format!("wind {i}"));
        acc.val(wd[1], &c["wind"][1], || format!("wind {i}"));
    }
    for (i, c) in gold.case("color")["output"].as_array().unwrap().iter().enumerate() {
        let (color, ac, gm) = (v3(&c["color"]), v3(&c["aC"]), v3(&c["gm"]));
        let nat = nat_color(color, ac, f(&c["gain"]));
        let gr = grass_color(color, gm, ac, f(&c["gain"]), f(&c["seed"]));
        for k in 0..3 {
            acc.val(nat[k], &c["nat"][k], || format!("color {i}"));
            acc.val(gr[k], &c["grass"][k], || format!("grass {i}"));
        }
    }
    let lod = v4(&gold.case("fragment")["input"]["lod"]);
    let mut kept = 0;
    for (i, c) in gold.case("fragment")["output"].as_array().unwrap().iter().enumerate() {
        let fc = v2(&c["f"]);
        let d = f(&c["d"]);
        acc.val(nat_door(fc), &c["door"], || format!("door {i}"));
        let (wd, wn) = nat_lod_weights(d, lod);
        acc.val(wd, &c["w"][0], || format!("wD {i}"));
        acc.val(wn, &c["w"][1], || format!("wN {i}"));
        let kind = match c["kind"].as_str().unwrap() {
            "detail" => MatKind::Detail,
            "mid" => MatKind::Mid,
            "far" => MatKind::Far,
            _ => MatKind::Clutter,
        };
        let keeps = nat_door_keeps(kind, d, fc, lod);
        acc.eq(keeps, c["keeps"].as_bool().unwrap(), || format!("keeps {i}"));
        kept += keeps as usize;
        let a = card_alpha(f(&c["ltA"]), f(&c["ts"]), f(&c["fw"]));
        acc.eq(a.is_none(), c["alpha"].is_null(), || format!("alpha discard {i}"));
        if let Some(a) = a {
            acc.val(a, &c["alpha"], || format!("alpha {i}"));
        }
        let card = f(&c["card"]);
        acc.val(leaf_mottle(v3(&c["world"]), card), &c["mottle"], || format!("mottle {i}"));
        let l = leaf_light(
            v3(&c["world"]),
            v3(&c["eye"]),
            v3(&c["nn"]),
            card,
            v3(&c["sun"]),
            v3(&c["sunCol"]),
            v3(&c["diffuse"]),
        );
        for k in 0..3 {
            acc.val(l[k], &c["light"][k], || format!("light {i}"));
        }
    }
    let mut oc_kept = 0;
    for (i, c) in gold.case("outcrop")["output"].as_array().unwrap().iter().enumerate() {
        let vtx = oc_vertex(v3(&c["position"]), v4(&c["aP"]), v4(&c["aR"]));
        let w = oc_tri_weights(v3(&c["n"]));
        let col = oc_colour(v3(&c["a"]), f(&c["ao"]), v3(&c["tint"]), f(&c["ayA"]), f(&c["n"][1]));
        let b = oc_bump(v2(&c["bx"]), v2(&c["by"]), v2(&c["bz"]), w);
        let nrm = oc_normal(v3(&c["n"]), b);
        for k in 0..3 {
            acc.val(vtx[k], &c["vertex"][k], || format!("oc vertex {i}"));
            acc.val(w[k], &c["w"][k], || format!("oc weights {i}"));
            acc.val(col[k], &c["colour"][k], || format!("oc colour {i}"));
            acc.val(b[k], &c["bump"][k], || format!("oc bump {i}"));
            acc.val(nrm[k], &c["normal"][k], || format!("oc normal {i}"));
        }
        acc.val(oc_tex_scale(f(&c["layer"]), f(&c["size"])), &c["scale"], || format!("oc scale {i}"));
        let keeps = oc_door_keeps(c["near"].as_bool().unwrap(), f(&c["d"]), f(&c["size"]), v2(&c["f"]), v4(&c["L"]));
        acc.eq(keeps, c["keeps"].as_bool().unwrap(), || format!("oc keeps {i}"));
        oc_kept += keeps as usize;
    }
    println!("nature-shader: {n} rotations; doors kept {kept} / 200 (nature), {oc_kept} / 200 (outcrops)");
    assert!(acc.report());
    let t = &gold.case("terrainGlsl")["output"];
    assert_eq!(NATURE_TERRAIN_GLSL.len() as u64, t["length"].as_u64().unwrap());
    assert_eq!(sha256_hex(NATURE_TERRAIN_GLSL.as_bytes()), t["sha"].as_str().unwrap(), "NATURE_TERRAIN_GLSL verbatim");
}
