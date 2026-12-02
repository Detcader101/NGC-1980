//! Shared by the ngc-models-naval golden tests: a material against its JS digest (tools/golden/models/_support/digest.mjs
//! matDigest), a geometry against its hashes (geoDigest), a whole model against a walk (navalgeo.mjs), the tallies.
//! (The material and geometry checks are ngc-models-air's tests/common, copied.)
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

/// The three.js type name of an object of a model (an InstancedMesh's `type` is "Mesh" in three r170).
pub fn type_name(md: &ngc_geo::Model, o: ngc_core::three::ObjId) -> &'static str {
    if md.instances.iter().any(|(i, _)| *i == o) {
        "Mesh"
    } else if md.scene.meshes.contains_key(&o) {
        "Mesh"
    } else if md.lods.iter().any(|(l, _)| *l == o) {
        "LOD"
    } else {
        "Group"
    }
}

/// What a model walk compared.
#[derive(Default, Debug)]
pub struct Walk {
    pub objects: usize,
    pub meshes: usize,
    pub buffers: usize,
    pub hash_equal: usize,
    pub world: Count,
    pub materials: Count,
    pub skipped: Vec<String>,
    pub diffs: Vec<String>,
}

impl Walk {
    pub fn summary(&self, label: &str) -> String {
        format!(
            "{label}: {} objects, {} meshes, {} / {} geometry buffers hash-equal; world matrices {}; materials {}{}",
            self.objects,
            self.meshes,
            self.hash_equal,
            self.buffers,
            self.world.share(),
            self.materials.share(),
            if self.skipped.is_empty() {
                String::new()
            } else {
                format!("; not compared: {}", self.skipped.join(", "))
            }
        )
    }
}

/// A model against a navalgeo.mjs walk (`objects`) and its material table (`mats`): tree, names, types, parents,
/// visibility, render order, world matrices (Tol::DEFAULT), geometry hashes, materials. Returns the objects in
/// traverse order.
pub fn check_walk(
    label: &str,
    md: &mut ngc_geo::Model,
    objects: &Value,
    mats: &Value,
    tex: &mut TexMap,
    w: &mut Walk,
) -> Vec<ngc_core::three::ObjId> {
    let root = md.root;
    md.graph.update_matrix_world(root, true);
    let list = md.graph.subtree(root);
    let wo = objects.as_array().unwrap();
    assert_eq!(list.len(), wo.len(), "{label}: object count");
    for (k, (&o, j)) in list.iter().zip(wo).enumerate() {
        let l = format!("{label}[{k}] {}", j["name"].as_str().unwrap());
        w.objects += 1;
        assert_eq!(md.graph[o].name, j["name"].as_str().unwrap(), "{l}: name");
        // (a bare THREE.Object3D is a Group here: the renderer draws neither)
        let jt = j["type"].as_str().unwrap();
        assert_eq!(type_name(md, o), if jt == "Object3D" { "Group" } else { jt }, "{l}: type");
        let parent = if o == root {
            -1
        } else {
            md.graph[o].parent().map(|p| list.iter().position(|&q| q == p).unwrap() as i64).unwrap_or(-1)
        };
        assert_eq!(parent, j["parent"].as_i64().unwrap(), "{l}: parent");
        assert_eq!(md.graph[o].visible, j["visible"].as_bool().unwrap(), "{l}: visible");
        let ro = md.scene.meshes.get(&o).map(|p| p.render_order).unwrap_or(0.0);
        assert_eq!(ro, j["renderOrder"].as_f64().unwrap(), "{l}: renderOrder");
        for (q, v) in md.graph[o].matrix_world.elements.iter().enumerate() {
            w.world.num(&format!("{l}.world[{q}]"), *v, j["world"][q].as_f64().unwrap(), Tol::DEFAULT);
        }
        if let Some(part) = md.scene.meshes.get(&o) {
            w.meshes += 1;
            let g = &j["geo"];
            if g.get("skipped").is_some() {
                w.skipped.push(l.clone());
            } else {
                let (n, eq) = check_geometry(&l, &part.geometry, g, &mut w.diffs);
                w.buffers += n;
                w.hash_equal += eq;
            }
            let keys = md.mesh_materials(o);
            let mi = &j["mat"];
            let idx: Vec<usize> = if let Some(a) = mi.as_array() {
                a.iter().map(|v| v.as_u64().unwrap() as usize).collect()
            } else {
                vec![mi.as_u64().unwrap() as usize]
            };
            assert_eq!(keys.len(), idx.len(), "{l}: material count");
            for (key, i) in keys.iter().zip(idx) {
                let mat = md.material(key).unwrap();
                let c = check_material(&format!("{l}.mat {key}"), mat, &mats[i], tex, &same_patch);
                w.materials.add(c);
            }
            if let Some(inst) = j.get("instances") {
                let list = &md.instances.iter().find(|(i, _)| *i == o).unwrap().1;
                assert_eq!(list.len() as u64, inst["count"].as_u64().unwrap(), "{l}: instances");
            }
        }
    }
    list
}

/// Totals of a model for the findings: objects, meshes, vertices, triangles, materials by role (the three class for
/// one without a role).
pub fn totals(md: &ngc_geo::Model) -> String {
    let list = md.graph.subtree(md.root);
    let mut verts = 0;
    let mut tris = 0;
    let mut meshes = 0;
    for o in &list {
        if let Some(p) = md.scene.meshes.get(o) {
            meshes += 1;
            let n = p.geometry.vertex_count();
            let inst = md.instances.iter().find(|(i, _)| i == o).map(|(_, l)| l.len()).unwrap_or(1);
            verts += n * inst;
            tris += p.geometry.index.as_ref().map(|i| i.count()).unwrap_or(n) / 3 * inst;
        }
    }
    let mut roles: std::collections::BTreeMap<String, usize> = Default::default();
    for m in &md.materials {
        *roles.entry(m.role.clone().unwrap_or_else(|| kind_name(m.kind).to_string())).or_default() += 1;
    }
    format!(
        "{} objects, {meshes} meshes, {verts} vertices, {tris} triangles; {} materials: {}",
        list.len(),
        md.materials.len(),
        roles.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")
    )
}
