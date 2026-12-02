//! Shared by the ngc-models-ground golden tests (a copy of ngc-models-air's, without its LOD registry check): a material against its JS digest (tools/golden/models/_support/digest.mjs
//! matDigest), a geometry against its hashes (geoDigest), and the bit-identical tallies.
#![allow(dead_code)]

use ngc_core::three::Color;
use ngc_geo::{Blending, BufferGeometry, Material, MaterialKind, Side};
use ngc_golden::{Tol, Value, f64s, sha256_hex};
use std::collections::HashMap;

/// Values compared and how many were bit-identical.
#[derive(Default, Debug, Clone, Copy)]
pub struct Count {
    pub values: usize,
    pub identical: usize,
    pub worst_rel: f64,
    pub worst_abs: f64,
}

impl Count {
    pub fn num(&mut self, label: &str, got: f64, want: f64, tol: Tol) {
        self.values += 1;
        if got == want || (got.is_nan() && want.is_nan()) {
            self.identical += 1;
            return;
        }
        assert!(tol.ok(got, want), "{label}: got {got:e}, want {want:e} (tolerance {tol:?})");
        let rel = (got - want).abs() / want.abs().max(1e-300);
        self.worst_abs = self.worst_abs.max((got - want).abs());
        self.worst_rel = self.worst_rel.max(rel);
    }
    pub fn add(&mut self, o: Count) {
        self.values += o.values;
        self.identical += o.identical;
        self.worst_rel = self.worst_rel.max(o.worst_rel);
        self.worst_abs = self.worst_abs.max(o.worst_abs);
    }
    pub fn share(&self) -> String {
        format!(
            "{} values, {} bit-identical ({:.2} %), worst rel {:.2e}, worst abs {:.2e}",
            self.values,
            self.identical,
            if self.values == 0 { 100.0 } else { 100.0 * self.identical as f64 / self.values as f64 },
            self.worst_rel,
            self.worst_abs
        )
    }
}

pub fn kind_name(k: MaterialKind) -> &'static str {
    match k {
        MaterialKind::Basic => "MeshBasicMaterial",
        MaterialKind::Lambert => "MeshLambertMaterial",
        MaterialKind::Phong => "MeshPhongMaterial",
        MaterialKind::Standard => "MeshStandardMaterial",
        MaterialKind::Physical => "MeshPhysicalMaterial",
        MaterialKind::Line => "LineBasicMaterial",
        MaterialKind::Points => "PointsMaterial",
        MaterialKind::Sprite => "SpriteMaterial",
        MaterialKind::Shader => "ShaderMaterial",
    }
}

pub fn side_name(s: Side) -> &'static str {
    match s {
        Side::Front => "front",
        Side::Back => "back",
        Side::Double => "double",
    }
}

pub fn blend_name(b: Blending) -> &'static str {
    match b {
        Blending::None => "none",
        Blending::Normal => "normal",
        Blending::Additive => "additive",
        Blending::Subtractive => "subtractive",
        Blending::Multiply => "multiply",
        Blending::Custom => "custom",
    }
}

/// Texture names: the JS side names textures its own way (ids by first appearance, or the names the exporter gave);
/// the test only demands one consistent pairing both ways (the same sharing of textures between materials).
#[derive(Default)]
pub struct TexMap {
    js_to_rs: HashMap<String, String>,
    rs_to_js: HashMap<String, String>,
    /// when set, the names must be equal (an exporter that names textures as the port does)
    pub same_names: bool,
}

impl TexMap {
    /// The JS texture paired with a port texture name, if any yet.
    pub fn js_of(&self, rs: &str) -> Option<String> {
        self.rs_to_js.get(rs).cloned()
    }

    pub fn check(&mut self, label: &str, got: Option<&str>, want: &Value) {
        match (got, want.as_str()) {
            (None, None) => {}
            (Some(g), Some(w)) => {
                if self.same_names {
                    assert_eq!(g, w, "{label}: texture");
                }
                let a = self.js_to_rs.entry(w.to_string()).or_insert_with(|| g.to_string()).clone();
                let b = self.rs_to_js.entry(g.to_string()).or_insert_with(|| w.to_string()).clone();
                assert!(a == g && b == w, "{label}: texture {g} paired with JS {w}, but earlier {a} / {b}");
            }
            (g, _) => panic!("{label}: texture got {g:?}, want {want}"),
        }
    }
}

fn color(c: &mut Count, label: &str, got: Color, want: &Value) {
    let w = f64s(want);
    c.num(&format!("{label}.r"), got.r, w[0], Tol::DEFAULT);
    c.num(&format!("{label}.g"), got.g, w[1], Tol::DEFAULT);
    c.num(&format!("{label}.b"), got.b, w[2], Tol::DEFAULT);
}

/// A material against its digest. `patch_ok(rust_patch, js_token)` decides patch equality (default: equal strings);
/// the Huey passes one that reads its LOD band / Fresnel sky.
pub fn check_material(
    label: &str,
    m: &Material,
    w: &Value,
    tex: &mut TexMap,
    patch_ok: &dyn Fn(&str, &str) -> bool,
) -> Count {
    let mut c = Count::default();
    let num =
        |c: &mut Count, k: &str, got: f64| c.num(&format!("{label}.{k}"), got, w[k].as_f64().unwrap(), Tol::EXACT);
    let flag = |k: &str, got: bool| assert_eq!(got, w[k].as_bool().unwrap(), "{label}.{k}");
    assert_eq!(kind_name(m.kind), w["type"].as_str().unwrap(), "{label}: type");
    assert_eq!(m.name, w["name"].as_str().unwrap(), "{label}: name");
    if w["color"].is_null() {
        assert_eq!(m.kind, MaterialKind::Shader, "{label}: only a ShaderMaterial has no colour");
    } else {
        color(&mut c, &format!("{label}.color"), m.color, &w["color"]);
    }
    num(&mut c, "opacity", m.opacity);
    num(&mut c, "alphaTest", m.alpha_test);
    flag("transparent", m.transparent);
    flag("vertexColors", m.vertex_colors);
    flag("depthWrite", m.depth_write);
    flag("depthTest", m.depth_test);
    flag("colorWrite", m.color_write);
    flag("visible", m.visible);
    flag("fog", m.fog);
    flag("toneMapped", m.tone_mapped);
    assert_eq!(side_name(m.side), w["side"].as_str().unwrap(), "{label}: side");
    assert_eq!(blend_name(m.blending), w["blending"].as_str().unwrap(), "{label}: blending");
    match (m.polygon_offset, w["polygonOffset"].is_null()) {
        (None, true) => {}
        (Some((f, u)), false) => {
            let p = f64s(&w["polygonOffset"]);
            assert_eq!([f, u], [p[0], p[1]], "{label}: polygonOffset");
        }
        (g, _) => panic!("{label}: polygonOffset {g:?} vs {}", w["polygonOffset"]),
    }
    tex.check(&format!("{label}.map"), m.map.as_deref(), &w["map"]);
    tex.check(&format!("{label}.alphaMap"), m.alpha_map.as_deref(), &w["alphaMap"]);
    if w.get("wireframe").is_some() {
        flag("wireframe", m.wireframe);
    }
    if w.get("flatShading").is_some() {
        flag("flatShading", m.flat_shading);
    }
    if w.get("emissive").is_some() {
        color(&mut c, &format!("{label}.emissive"), m.emissive, &w["emissive"]);
        num(&mut c, "emissiveIntensity", m.emissive_intensity);
    }
    if w.get("roughness").is_some() {
        num(&mut c, "roughness", m.roughness);
        num(&mut c, "metalness", m.metalness);
        num(&mut c, "envMapIntensity", m.env_map_intensity);
        num(&mut c, "bumpScale", m.bump_scale);
        assert_eq!(m.env_map.as_deref(), w["envMap"].as_str(), "{label}: envMap");
        tex.check(&format!("{label}.bumpMap"), m.bump_map.as_deref(), &w["bumpMap"]);
        tex.check(&format!("{label}.roughnessMap"), m.roughness_map.as_deref(), &w["roughnessMap"]);
    }
    if w.get("shininess").is_some() {
        num(&mut c, "shininess", m.shininess);
        color(&mut c, &format!("{label}.specular"), m.specular, &w["specular"]);
    }
    match (&m.physical, w.get("physical")) {
        (None, None) => {}
        (Some(p), Some(wp)) => {
            let n =
                |c: &mut Count, k: &str, g: f64| c.num(&format!("{label}.{k}"), g, wp[k].as_f64().unwrap(), Tol::EXACT);
            n(&mut c, "ior", p.ior);
            n(&mut c, "transmission", p.transmission);
            n(&mut c, "thickness", p.thickness);
            let d = if p.attenuation_distance.is_finite() { p.attenuation_distance } else { -1.0 };
            n(&mut c, "attenuationDistance", d);
            color(&mut c, &format!("{label}.attenuationColor"), p.attenuation_color, &wp["attenuationColor"]);
        }
        (g, _) => panic!("{label}: physical {g:?} vs {:?}", w.get("physical")),
    }
    match (&m.detail, w.get("detail")) {
        (None, None) => {}
        (Some(d), Some(wd)) => {
            let n = |c: &mut Count, k: &str, g: f64| {
                c.num(&format!("{label}.detail.{k}"), g, wd[k].as_f64().unwrap(), Tol::EXACT)
            };
            n(&mut c, "scale", d.scale);
            n(&mut c, "dust", d.dust);
            n(&mut c, "wear", d.wear);
            n(&mut c, "wetness", d.wetness);
            n(&mut c, "camouflage", d.camouflage);
            n(&mut c, "panel", d.panel);
            n(&mut c, "streak", d.streak);
            color(&mut c, &format!("{label}.dustColor"), d.dust_color, &wd["dustColor"]);
            color(&mut c, &format!("{label}.bareColor"), d.bare_color, &wd["bareColor"]);
            color(&mut c, &format!("{label}.camoColor"), d.camo_color, &wd["camoColor"]);
            color(&mut c, &format!("{label}.streakColor"), d.streak_color, &wd["streakColor"]);
        }
        (g, _) => panic!("{label}: detail {g:?} vs {:?}", w.get("detail")),
    }
    let wp: Vec<&str> = w["patches"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(m.patches.len(), wp.len(), "{label}: patches {:?} vs {wp:?}", m.patches);
    for (g, j) in m.patches.iter().zip(&wp) {
        assert!(patch_ok(g, j), "{label}: patch {g} vs JS {j}");
    }
    c
}

/// Patches compared as equal strings.
pub fn same_patch(g: &str, j: &str) -> bool {
    g == j
}

/// A geometry against its digest (hashes, counts, groups, draw range). Returns (buffers, hash-equal); a buffer that
/// differs is reported in `diffs` (the first values compared at `Tol::F32` when the digest carries them all).
pub fn check_geometry(label: &str, g: &BufferGeometry, want: &Value, diffs: &mut Vec<String>) -> (usize, usize) {
    assert_eq!(g.kind, want["type"].as_str().unwrap(), "{label}: geometry type");
    let mut n = 0;
    let mut eq = 0;
    match (&g.index, want["index"].is_null()) {
        (None, true) => {}
        (Some(ix), false) => {
            let w = &want["index"];
            assert_eq!(ix.array.type_name(), w["type"].as_str().unwrap(), "{label}: index type");
            assert_eq!(ix.count() as u64, w["count"].as_u64().unwrap(), "{label}: index count");
            let u = g.index_u32().unwrap();
            let bytes: Vec<u8> = u.iter().flat_map(|v| v.to_le_bytes()).collect();
            n += 1;
            if sha256_hex(&bytes) == w["sha"].as_str().unwrap() {
                eq += 1;
            } else {
                let head = f64s(&w["head"]);
                let k = u.iter().zip(&head).position(|(a, b)| *a as f64 != *b);
                diffs.push(format!("{label}: index differs (first in head at {k:?})"));
            }
        }
        (got, _) => panic!("{label}: index presence differs (got {})", got.is_some()),
    }
    let groups: Vec<[usize; 3]> = g.groups.iter().map(|x| [x.start, x.count, x.material_index]).collect();
    let wg: Vec<[usize; 3]> = want["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let a = f64s(v);
            [a[0] as usize, a[1] as usize, a[2] as usize]
        })
        .collect();
    assert_eq!(groups, wg, "{label}: groups");
    let dr = f64s(&want["drawRange"]);
    let cnt = if g.draw_range.1.is_finite() { g.draw_range.1 } else { -1.0 };
    assert_eq!([g.draw_range.0, cnt], [dr[0], dr[1]], "{label}: draw range");
    let names: Vec<&str> = g.attributes().map(|(k, _)| k).collect();
    let wattrs = want["attributes"].as_array().unwrap();
    let wnames: Vec<&str> = wattrs.iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names, wnames, "{label}: attributes");
    for wa in wattrs {
        let name = wa["name"].as_str().unwrap();
        let a = g.attribute(name).unwrap();
        assert_eq!(a.item_size as u64, wa["itemSize"].as_u64().unwrap(), "{label}.{name}: itemSize");
        assert_eq!(a.array.type_name(), wa["type"].as_str().unwrap(), "{label}.{name}: type");
        assert_eq!(a.count() as u64, wa["count"].as_u64().unwrap(), "{label}.{name}: count");
        n += 1;
        if sha256_hex(&a.array.le_bytes()) == wa["sha"].as_str().unwrap() {
            eq += 1;
            continue;
        }
        let head = f64s(&wa["head"]);
        let got = a.array.to_f64();
        let mut worst: f64 = 0.0;
        let mut first = None;
        for (i, (x, y)) in got.iter().zip(&head).enumerate() {
            if x != y {
                first.get_or_insert(i);
                worst = worst.max((x - y).abs());
            }
        }
        diffs.push(format!(
            "{label}.{name}: hash differs (head: first difference at {first:?}, worst abs {worst:e}; got {:?} want {:?})",
            &got[..head.len().min(6)],
            &head[..head.len().min(6)]
        ));
    }
    (n, eq)
}

/// Standard base64 (as Node's `Buffer.toString('base64')`).
pub fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("bad base64 character {c}"),
        }
    };
    let bytes: Vec<u8> = s.bytes().filter(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut acc = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            acc |= val(c) << (18 - 6 * i);
        }
        for i in 0..chunk.len() - 1 {
            out.push((acc >> (16 - 8 * i)) as u8);
        }
    }
    out
}

/// Values of a little-endian typed array.
pub fn typed_values(ty: &str, b: &[u8]) -> Vec<f64> {
    macro_rules! chunks {
        ($t:ty, $n:expr) => {
            b.chunks_exact($n).map(|c| <$t>::from_le_bytes(c.try_into().unwrap()) as f64).collect()
        };
    }
    match ty {
        "Float32Array" => chunks!(f32, 4),
        "Float64Array" => chunks!(f64, 8),
        "Uint8Array" => b.iter().map(|&v| v as f64).collect(),
        "Int8Array" => b.iter().map(|&v| v as i8 as f64).collect(),
        "Uint16Array" => chunks!(u16, 2),
        "Int16Array" => chunks!(i16, 2),
        "Uint32Array" => chunks!(u32, 4),
        "Int32Array" => chunks!(i32, 4),
        _ => panic!("array type {ty}"),
    }
}

/// Buffers and values of full geometry checks.
#[derive(Default, Debug, Clone, Copy)]
pub struct GeoTally {
    pub geometries: usize,
    pub buffers: usize,
    pub hash_equal: usize,
    pub values: Count,
}

impl GeoTally {
    pub fn summary(&self, label: &str) -> String {
        format!(
            "{label}: {} geometries, {} buffers ({} hash-equal); buffers that differ: {}",
            self.geometries,
            self.buffers,
            self.hash_equal,
            self.values.share()
        )
    }
}

/// A geometry against a full digest (tools/golden/geo/_support/digest.mjs: every buffer in base64). Index, groups,
/// types and counts identical always; attributes hash-equal, or value by value within `Tol::F32` (counted).
pub fn check_geometry_full(label: &str, g: &BufferGeometry, want: &Value, t: &mut GeoTally) {
    t.geometries += 1;
    let mut diffs = Vec::new();
    let (n, eq) = check_geometry(label, g, want, &mut diffs);
    t.buffers += n;
    t.hash_equal += eq;
    for wa in want["attributes"].as_array().unwrap() {
        let name = wa["name"].as_str().unwrap();
        let a = g.attribute(name).unwrap();
        if sha256_hex(&a.array.le_bytes()) == wa["sha"].as_str().unwrap() {
            continue;
        }
        println!("  {label}.{name}: hash differs, compared value by value");
        let w = typed_values(wa["type"].as_str().unwrap(), &b64(wa["b64"].as_str().unwrap()));
        let got = a.array.to_f64();
        for (i, (x, y)) in got.iter().zip(&w).enumerate() {
            t.values.num(&format!("{label}.{name}[{i}]"), *x, *y, Tol::F32);
        }
    }
    if let Some(ix) = &want["index"].as_object() {
        let u = g.index_u32().unwrap();
        let w = typed_values("Uint32Array", &b64(ix["b64"].as_str().unwrap()));
        assert_eq!(u.len(), w.len(), "{label}: index length");
        for (i, (x, y)) in u.iter().zip(&w).enumerate() {
            assert_eq!(*x as f64, *y, "{label}: index [{i}]");
        }
    }
}

// ------------------------------------------------------------------------------------------------ whole models

/// JS material index <-> Rust material key, consistent both ways (one JS material object = one `Material`).
#[derive(Default)]
pub struct Pairing {
    pub mat: HashMap<u64, String>,
    pub key: HashMap<String, u64>,
}

impl Pairing {
    pub fn pair(&mut self, label: &str, js: u64, rs: &str) {
        let a = self.mat.entry(js).or_insert_with(|| rs.to_string()).clone();
        let b = *self.key.entry(rs.to_string()).or_insert(js);
        assert!(a == rs && b == js, "{label}: material JS #{js} paired with {rs}, but earlier with {a} / #{b}");
    }
}

/// A model's tree against a walk digest (tools/golden/models/*.mjs `walk`): names, visibility, world matrices at
/// `Tol::DEFAULT`; on `full` also types and parents; mesh materials paired. Objects in `empty` stand for JS meshes the
/// port leaves out (crew figures). Returns the objects in traverse order.
pub fn check_tree(
    label: &str,
    model: &mut ngc_geo::Model,
    want: &[Value],
    full: bool,
    empty: &[ngc_core::three::ObjId],
    pairing: &mut Pairing,
    c: &mut Count,
) -> Vec<ngc_core::three::ObjId> {
    let root = model.root;
    model.graph.update_matrix_world(root, true);
    let objs = model.graph.subtree(root);
    assert_eq!(objs.len(), want.len(), "{label}: object count");
    let index: HashMap<_, usize> = objs.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    for (i, (&o, w)) in objs.iter().zip(want).enumerate() {
        let ob = &model.graph[o];
        let name = w["name"].as_str().unwrap();
        let l = format!("{label}#{i} {name}");
        assert_eq!(ob.name, name, "{l}: name");
        assert_eq!(ob.visible, w["visible"].as_bool().unwrap(), "{l}: visible");
        for (k, (x, y)) in ob.matrix_world.to_array().iter().zip(f64s(&w["m"])).enumerate() {
            c.num(&format!("{l}.matrixWorld[{k}]"), *x, y, Tol::DEFAULT);
        }
        let is_mesh = model.scene.meshes.contains_key(&o);
        if full {
            let ty = w["type"].as_str().unwrap();
            if empty.contains(&o) {
                assert_eq!(ty, "Mesh", "{l}: an object standing for a JS mesh");
                assert!(!is_mesh, "{l}: empty");
            } else if ty == "InstancedMesh" {
                assert!(is_mesh, "{l}: an instanced mesh");
                assert!(model.instances.iter().any(|(id, _)| *id == o), "{l}: instances");
            } else if ty == "Sprite" {
                assert!(is_mesh, "{l}: a sprite");
                let k = &model.scene.meshes[&o].material;
                assert_eq!(model.material(k).unwrap().kind, ngc_geo::MaterialKind::Sprite, "{l}: a sprite material");
            } else if ty == "LineSegments" {
                assert!(is_mesh, "{l}: a line");
                let k = &model.scene.meshes[&o].material;
                assert_eq!(model.material(k).unwrap().kind, ngc_geo::MaterialKind::Line, "{l}: a line material");
            } else {
                assert_eq!(if is_mesh { "Mesh" } else { "Group" }, ty, "{l}: type");
            }
            let parent = ob.parent().map_or(-1, |p| index[&p] as i64);
            assert_eq!(parent, w["parent"].as_i64().unwrap(), "{l}: parent");
            if let (Some(ro), Some(p)) = (w.get("renderOrder"), model.scene.meshes.get(&o)) {
                assert_eq!(p.render_order, ro.as_f64().unwrap(), "{l}: renderOrder");
            }
        }
        if is_mesh && w.get("mat").is_some() {
            let jm: Vec<u64> = match &w["mat"] {
                Value::Array(a) => a.iter().map(|x| x.as_u64().unwrap()).collect(),
                x => vec![x.as_u64().unwrap()],
            };
            let rm: Vec<String> = model.mesh_materials(o).into_iter().map(str::to_string).collect();
            assert_eq!(jm.len(), rm.len(), "{l}: material count");
            for (a, b) in jm.iter().zip(&rm) {
                pairing.pair(&l, *a, b);
            }
        }
    }
    objs
}

/// Every mesh's geometry against the build digest: hash-equal, or value by value at `Tol::F32` where the digest
/// carries every buffer; a differing buffer without one fails (printed first).
pub fn check_geometries(
    objs: &[ngc_core::three::ObjId],
    model: &ngc_geo::Model,
    want: &[Value],
    geos: &[Value],
) -> GeoTally {
    let mut t = GeoTally::default();
    let mut diffs = Vec::new();
    for (i, (o, w)) in objs.iter().zip(want).enumerate() {
        let Some(part) = model.scene.meshes.get(o) else { continue };
        let Some(gi) = w.get("geo").and_then(Value::as_u64) else { continue }; // (a sprite: three's shared quad)
        let gw = &geos[gi as usize];
        let label = format!("#{i} {}", w["name"].as_str().unwrap());
        if gw["attributes"][0].get("b64").is_some() {
            check_geometry_full(&label, &part.geometry, gw, &mut t);
        } else {
            t.geometries += 1;
            let (n, eq) = check_geometry(&label, &part.geometry, gw, &mut diffs);
            t.buffers += n;
            t.hash_equal += eq;
        }
    }
    for d in &diffs {
        println!("  DIFF {d}");
    }
    assert!(diffs.is_empty(), "{} buffers differ without a full digest", diffs.len());
    t
}

/// The paired materials against the `materials` case.
pub fn check_paired_materials(
    model: &ngc_geo::Model,
    pairing: &Pairing,
    want: &Value,
    tex: &mut TexMap,
) -> (usize, Count) {
    let mut c = Count::default();
    let mut keys: Vec<(&u64, &String)> = pairing.mat.iter().collect();
    keys.sort();
    for (js, rs) in &keys {
        let m = model.material(rs).unwrap_or_else(|| panic!("no material {rs}"));
        c.add(check_material(&format!("material {rs}"), m, &want[**js as usize], tex, &same_patch));
    }
    (keys.len(), c)
}

/// Each animation state's materials (colour, opacity) against the JS table by the pairing.
pub fn check_anim_materials(label: &str, model: &ngc_geo::Model, pairing: &Pairing, want: &[Value], c: &mut Count) {
    for (js, rs) in &pairing.mat {
        let m = model.material(rs).unwrap();
        let Some(w) = want.get(*js as usize) else { continue }; // (a material the JS first draws with later)
        for (x, y) in m.color.to_array().iter().zip(f64s(&w["color"])) {
            c.num(&format!("{label} {rs}.color"), *x, y, Tol::DEFAULT);
        }
        c.num(&format!("{label} {rs}.opacity"), m.opacity, w["opacity"].as_f64().unwrap(), Tol::DEFAULT);
    }
}

/// Triangles per level (the levels' subtrees, then everything else) and the base materials by role.
pub fn totals(model: &ngc_geo::Model, levels: &[ngc_core::three::ObjId]) -> String {
    let (mut verts, mut tris) = (0usize, 0usize);
    let mut band = vec![0usize; levels.len() + 1];
    for (o, p) in model.meshes() {
        let nt = p.geometry.index.as_ref().map_or(p.geometry.vertex_count(), |ix| ix.count()) / 3;
        verts += p.geometry.vertex_count();
        tris += nt;
        let lvl = levels.iter().position(|l| model.graph.subtree(*l).contains(&o)).unwrap_or(levels.len());
        band[lvl] += nt;
    }
    let mut roles: HashMap<String, usize> = HashMap::new();
    let base: Vec<_> = model.materials.iter().filter(|m| !m.extra.iter().any(|(k, _)| k == "rkRangeOf")).collect();
    for m in &base {
        *roles.entry(m.role.clone().unwrap_or_else(|| format!("{:?}", m.kind))).or_default() += 1;
    }
    let mut roles: Vec<_> = roles.into_iter().collect();
    roles.sort();
    format!(
        "{} objects, {} meshes, {verts} vertices, {tris} triangles (per level {:?}, last = the parts), {} materials ({} base) by role {roles:?}",
        model.graph.subtree(model.root).len(),
        model.scene.meshes.len(),
        band,
        model.materials.len(),
        base.len()
    )
}

// ------------------------------------------------------------------------------------------------ the vehicles

/// `look` of an animation state (`{ wheels: [{ dy, steer, spin, camber, flat }] }`, keys optional).
pub fn look_of(v: &Value) -> ngc_models_ground::modelkit::Look {
    let f = |w: &Value, k: &str| w.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let wheels = v
        .get("wheels")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|w| ngc_models_ground::modelkit::WheelLook {
                    dy: f(w, "dy"),
                    steer: f(w, "steer"),
                    spin: f(w, "spin"),
                    camber: f(w, "camber"),
                    flat: f(w, "flat"),
                })
                .collect()
        })
        .unwrap_or_default();
    ngc_models_ground::modelkit::Look { wheels, ..Default::default() }
}

/// A build case against the model: tree, geometry, handles (`handles` pairs of a JS row index and the port's
/// object). Returns the pairing and the objects in traverse order.
pub fn check_build_case(
    label: &str,
    model: &mut ngc_geo::Model,
    b: &Value,
    handles: &[(u64, ngc_core::three::ObjId)],
) -> (Pairing, Vec<ngc_core::three::ObjId>) {
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree(label, model, ow, true, &[], &mut pairing, &mut c);
    let t = check_geometries(&objs, model, ow, b["geometries"].as_array().unwrap());
    for (js, o) in handles {
        assert_eq!(objs[*js as usize], *o, "{label}: handle at JS row {js}");
    }
    println!("{label}: {} objects, matrices {}; {}", ow.len(), c.share(), t.summary("geometry"));
    (pairing, objs)
}

/// The materials case: every paired material, and the textures' sizes against the port's canvases.
pub fn check_materials_case(
    label: &str,
    model: &ngc_geo::Model,
    pairing: &Pairing,
    mw: &Value,
    canvases: &[(String, u32, u32)],
) {
    let mut tex = TexMap::default();
    let (np, mc) = check_paired_materials(model, pairing, &mw["materials"], &mut tex);
    for ti in mw["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = canvases.iter().find(|cv| tex.js_of(&cv.0).as_deref() == Some(id)).expect("texture paired");
        assert_eq!(
            (rs.1 as f64, rs.2 as f64),
            (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()),
            "{label}: canvas {}",
            rs.0
        );
    }
    println!("{label}: materials {np} paired, {}", mc.share());
}

/// An animation state's objects (names, visibility, world matrices, mesh materials) and material colours.
pub fn check_state(label: &str, model: &mut ngc_geo::Model, out: &Value, pairing: &mut Pairing, c: &mut Count) {
    let ow = out["objects"].as_array().unwrap();
    check_tree(label, model, ow, false, &[], pairing, c);
    check_anim_materials(label, model, pairing, out["materials"].as_array().unwrap(), c);
}

/// The instanced meshes' matrices (Float32 in the JS) against the rows that carry them.
pub fn check_instances(
    label: &str,
    md: &ngc_geo::Model,
    objs: &[ngc_core::three::ObjId],
    rows: &[Value],
    c: &mut Count,
) {
    for (o, w) in objs.iter().zip(rows) {
        let Some(iw) = w.get("instances") else { continue };
        let (_, mats) = md.instances.iter().find(|(id, _)| id == o).unwrap_or_else(|| panic!("{label}: no instances"));
        assert_eq!(mats.len() as u64, iw["count"].as_u64().unwrap(), "{label}: instance count");
        let want = f64s(&iw["matrices"]);
        for (k, (g, wv)) in mats.iter().flat_map(|m| m.to_array()).zip(want).enumerate() {
            c.num(&format!("{label} instance value {k}"), (g as f32) as f64, wv, Tol::F32);
        }
    }
}
