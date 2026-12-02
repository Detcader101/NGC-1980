//! modelkit.js's scene half against tools/golden/models/ground-modelkit.mjs: `mat` over the option sets the models
//! use, `wheelMesh` for every wheel key (with the process cache), `decal`.

mod common;

use common::{Count, TexMap, check_geometry, check_material, same_patch};
use ngc_geo::{Model, Side};
use ngc_golden::{Golden, Value};
use ngc_models_ground::modelkit::{self as mk, MatOpts, WheelKey};

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/ground-modelkit.json"))
}

fn mat_opts(o: &Value) -> MatOpts {
    MatOpts {
        vc: o.get("vc").and_then(Value::as_bool),
        emissive: o.get("emissive").and_then(Value::as_u64).map(|v| v as u32),
        emissive_intensity: o.get("emissiveIntensity").and_then(Value::as_f64),
        transparent: o.get("transparent").and_then(Value::as_bool),
        opacity: o.get("opacity").and_then(Value::as_f64),
        depth_write: o.get("depthWrite").and_then(Value::as_bool),
        side: o.get("side").and_then(Value::as_str).map(|s| match s {
            "double" => Side::Double,
            "back" => Side::Back,
            _ => Side::Front,
        }),
    }
}

fn st(s: &str) -> &'static str {
    match s {
        "mil" => "mil",
        "truck" => "truck",
        "car" => "car",
        "beetle" => "beetle",
        "lr" => "lr",
        "ndt" => "ndt",
        "road" => "road",
        "xc" => "xc",
        _ => panic!("{s}"),
    }
}

pub fn wheel_key(o: &Value) -> WheelKey {
    WheelKey {
        r: o["r"].as_f64().unwrap(),
        w: o["w"].as_f64().unwrap(),
        rim: o.get("rim").and_then(Value::as_str).map(st),
        tread: o.get("tread").and_then(Value::as_str).map(st),
        rim_r: o.get("rimR").and_then(Value::as_f64),
        studs: o.get("studs").and_then(Value::as_u64).map(|v| v as usize),
    }
}

#[test]
fn modelkit_against_the_js() {
    mk::reset_caches();
    let g = golden();
    let mut c = Count::default();
    let mut tex = TexMap::default();
    let (mut nm, mut nw, mut buffers, mut equal) = (0, 0, 0, 0);
    let mut diffs = Vec::new();
    for case in g.cases() {
        let (name, input, out) = (case["name"].as_str().unwrap(), &case["input"], &case["output"]);
        if let Some(rest) = name.strip_prefix("mat/") {
            if rest == "cache" {
                continue;
            }
            let m = mk::mat_material(input["color"].as_u64().unwrap() as u32, &mat_opts(&input["o"]));
            c.add(check_material(name, &m, out, &mut tex, &same_patch));
            nm += 1;
        } else if name.starts_with("wheel/") {
            let mut md = Model::new();
            let k = wheel_key(&input["o"]);
            let tyre = mk::mat(&mut md, input["tyre"].as_u64().unwrap() as u32, &MatOpts::default());
            let rim = mk::mat(&mut md, input["rim"].as_u64().unwrap() as u32, &MatOpts::default());
            let root = md.root;
            let w = mk::wheel_mesh(&mut md, root, &k, input["side"].as_f64().unwrap(), &tyre, &rim);
            let ch = md.graph[w].children().to_vec();
            if let Some(names) = out.get("names") {
                let got: Vec<&str> = [w, ch[0], ch[1]].iter().map(|o| md.graph[*o].name.as_str()).collect::<Vec<_>>();
                let want: Vec<&str> = names.as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
                assert_eq!(got, want, "{name}: names");
            }
            for (o, kk) in [(ch[0], "tyre"), (ch[1], "rim")] {
                let (n, e) =
                    check_geometry(&format!("{name}.{kk}"), &md.scene.meshes[&o].geometry, &out[kk], &mut diffs);
                buffers += n;
                equal += e;
            }
            nw += 1;
        } else if name.starts_with("decal/") {
            let mut md = Model::new();
            let mut cv = Vec::new();
            let tex_c = match name {
                "decal/star" => mk::star_tex(false),
                "decal/starRing" => mk::star_tex(true),
                "decal/stencil" => mk::stencil("U.S. ARMY"),
                _ => mk::stencil_tex("HQ-4", 256, 64, "#1c1c18"),
            };
            let size = (tex_c.width as f64, tex_c.height as f64);
            let root = md.root;
            let d = mk::decal(
                &mut md,
                &mut cv,
                root,
                tex_c,
                input["w"].as_f64().unwrap(),
                input["h"].as_f64().unwrap(),
                input["opacity"].as_f64().unwrap(),
            );
            let p = &md.scene.meshes[&d];
            let m = md.material(&p.material).unwrap().clone();
            let mut t = TexMap::default();
            c.add(check_material(name, &m, &out["material"], &mut t, &|_, _| true));
            assert_eq!(t.js_of(m.map.as_deref().unwrap()).as_deref(), Some("canvas"));
            let cw = ngc_golden::f64s(&out["canvas"]);
            assert_eq!([size.0, size.1], [cw[0], cw[1]], "{name}: canvas size");
            let (n, e) = check_geometry(name, &p.geometry, &out["geo"], &mut diffs);
            buffers += n;
            equal += e;
        }
    }
    for d in &diffs {
        println!("DIFF {d}");
    }
    assert!(diffs.is_empty());
    println!("modelkit: {nm} materials {}; {nw} wheels; {buffers} buffers, {equal} hash-equal", c.share());
}
