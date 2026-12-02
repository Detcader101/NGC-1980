//! ngc_geo::gamemats against game/js/renderkit/gamemats.js (tools/golden/models/gamemats.mjs).

mod common;

use common::{Count, TexMap, check_material, same_patch};
use ngc_core::three::Color;
use ngc_geo::gamemats::{self as gm, Detail, DetailSpec, GlassOpts, Opts, Rk};
use ngc_geo::{Material, MaterialKind, Side};
use ngc_golden::{Golden, Value};

fn side(v: &Value) -> Side {
    match v.as_str().unwrap() {
        "front" => Side::Front,
        "back" => Side::Back,
        "double" => Side::Double,
        s => panic!("side {s}"),
    }
}

fn detail_of(v: &Value) -> Detail {
    let mut d = gm::detail(v["preset"].as_str().unwrap()).unwrap();
    for (k, x) in v["with"].as_object().unwrap() {
        let f = x.as_f64().unwrap();
        d = match k.as_str() {
            "dust" => d.dust(f),
            "wear" => d.wear(f),
            "streak" => d.streak(f),
            "panel" => d.panel(f),
            "scale" => d.scale(f),
            "wetness" => d.wetness(f),
            "camouflage" => d.camouflage(f),
            "camoColor" => d.camo_color(f as u32),
            _ => panic!("detail key {k}"),
        };
    }
    d
}

fn opts(o: &Value) -> Opts<'_> {
    let mut r = Opts::default();
    let Some(o) = o.as_object() else { return r };
    for (k, v) in o {
        let f = || v.as_f64().unwrap();
        let b = || v.as_bool().unwrap();
        let s = || Some(v.as_str().unwrap().to_string());
        match k.as_str() {
            "rk" => {
                r.rk = match v {
                    Value::Bool(false) => Rk::Off,
                    Value::String(s) => Rk::Role(s),
                    Value::Object(spec) => Rk::Spec {
                        role: spec.get("role").and_then(|x| x.as_str()),
                        detail: match spec.get("detail") {
                            None | Some(Value::Null) | Some(Value::Bool(false)) => DetailSpec::None,
                            Some(Value::Bool(true)) => DetailSpec::Base,
                            Some(d) => DetailSpec::Preset(detail_of(d)),
                        },
                    },
                    _ => panic!("rk {v}"),
                }
            }
            "shininess" => r.shininess = Some(f()),
            "specular" | "role" | "detail" => {}
            "color" => r.color = Some(f() as u32),
            "emissive" => r.emissive = Some(f() as u32),
            "emissiveIntensity" => r.emissive_intensity = Some(f()),
            "roughness" => r.roughness = Some(f()),
            "metalness" => r.metalness = Some(f()),
            "side" => r.side = Some(side(v)),
            "transparent" => r.transparent = Some(b()),
            "opacity" => r.opacity = Some(f()),
            "depthWrite" => r.depth_write = Some(b()),
            "vertexColors" => r.vertex_colors = Some(b()),
            "polygonOffset" => r.polygon_offset = Some(b()),
            "polygonOffsetFactor" => r.polygon_offset_factor = Some(f()),
            "polygonOffsetUnits" => r.polygon_offset_units = Some(f()),
            "map" => r.map = s(),
            "bumpMap" => r.bump_map = s(),
            "bumpScale" => r.bump_scale = Some(f()),
            "roughnessMap" => r.roughness_map = s(),
            "alphaMap" => r.alpha_map = s(),
            "alphaTest" => r.alpha_test = Some(f()),
            _ => panic!("option {k}"),
        }
    }
    r
}

/// The kit's legacy Phong factory `(c, o) => new MeshPhongMaterial({ color: c, flatShading?, shininess, ...o })`.
fn phong(c: u32, shininess: f64, flat: bool, o: &Value) -> Material {
    let mut m = Material {
        kind: MaterialKind::Phong,
        color: Color::from_hex(c as f64),
        flat_shading: flat,
        shininess,
        roughness: 1.0,
        ..Material::default()
    };
    if let Some(s) = o.get("side") {
        m.side = side(s);
    }
    m
}

#[test]
fn gamemats_against_the_js() {
    let g = Golden::load("models/gamemats.json");
    let mut total = Count::default();
    let mut n = 0;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let inp = &case["input"];
        let o = opts(&inp["o"]);
        let bd = inp.get("baseDetail").and_then(|v| v.as_str()).map(|p| gm::detail(p).unwrap());
        let m = match inp["fn"].as_str().unwrap() {
            "pbr" => gm::pbr(
                Material::default,
                inp["color"].as_u64().map(|c| c as u32),
                &o,
                inp["base"].as_str().unwrap(),
                bd.as_ref(),
            ),
            "wrap" => {
                let (sh, flat) = match inp["legacy"].as_str().unwrap() {
                    "phong14" => (14.0, true),
                    "phong22" => (22.0, false),
                    l => panic!("legacy {l}"),
                };
                let raw = &inp["o"];
                let f = gm::wrap_factory(move |c, _o| phong(c, sh, flat, raw), inp["base"].as_str().unwrap(), bd);
                f(inp["color"].as_u64().unwrap() as u32, &o)
            }
            "glass" => {
                let raw = &inp["o"];
                let mut go = GlassOpts::default();
                let mut rest = Opts::default();
                for (k, v) in raw.as_object().unwrap() {
                    match k.as_str() {
                        "color" => go.color = v.as_u64().unwrap() as u32,
                        "opacity" => go.opacity = v.as_f64().unwrap(),
                        "side" => go.side = side(v),
                        "roughness" => go.roughness = v.as_f64().unwrap(),
                        "alphaMap" => rest.alpha_map = Some(v.as_str().unwrap().to_string()),
                        "alphaTest" => rest.alpha_test = v.as_f64(),
                        "depthWrite" => rest.depth_write = v.as_bool(),
                        _ => panic!("glass option {k}"),
                    }
                }
                go.rest = rest;
                gm::glass(&go)
            }
            "decal" => {
                let raw = inp["o"].as_object().unwrap();
                let map = raw.get("map").and_then(|v| v.as_str());
                let mut o = o.clone();
                o.map = None;
                gm::decal(map, &o)
            }
            "world" => {
                let raw = &inp["o"];
                gm::world_surface(
                    raw.get("side").map(side).unwrap_or(Side::Front),
                    raw.get("role").and_then(|v| v.as_str()).unwrap_or("concrete"),
                    raw.get("detail").and_then(|v| v.as_bool()).unwrap_or(true),
                )
            }
            f => panic!("fn {f}"),
        };
        let mut tex = TexMap::default();
        tex.same_names = true;
        total.add(check_material(name, &m, &case["output"], &mut tex, &same_patch));
        n += 1;
    }
    println!("gamemats: {n} materials, {}", total.share());
}
