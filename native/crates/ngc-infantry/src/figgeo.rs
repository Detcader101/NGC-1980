//! infantry/figgeo.js: merged weighted geometry, CPU pose baking and named material parameters.
//! The renderer matches `lp-person-v2`; no shader or engine code lives here.
use crate::{
    meshkit::Kit,
    sdfmesh::{self, Skin, Surface},
};
use ngc_core::three::{Color, Matrix3, Matrix4, Vector3};
use ngc_geo::{Array, BufferAttribute, BufferGeometry, Material, Model, Side};
/// Source makeSkinned: the ordered bone binding, fixed bounds, and explicit float32 skin-weight normalization.
pub fn make_skinned(
    model: &mut Model,
    root: ngc_core::three::ObjId,
    bones: &[(String, ngc_core::three::ObjId)],
    mut geometry: BufferGeometry,
    material: &str,
    bind_world: &BoneWorld,
    name: &str,
) -> ngc_core::three::ObjId {
    let sw = geometry.attribute_mut("skinWeight").unwrap();
    for i in 0..sw.count() {
        let w = [sw.get_x(i), sw.get_y(i), sw.get_z(i), sw.get_w(i)];
        let sum = w[0].abs() + w[1].abs() + w[2].abs() + w[3].abs();
        let scale = 1.0 / sum;
        let w = if scale != f64::INFINITY { w.map(|w| w * scale) } else { [1.0, 0.0, 0.0, 0.0] };
        sw.set_xyzw(i, w[0], w[1], w[2], w[3]);
    }
    let id = model.add_mesh(root, name, geometry, material);
    model.skins.push(ngc_geo::model::SkinBinding {
        mesh: id,
        bones: FIG_BONES.iter().map(|n| bones.iter().find(|(name, _)| name == n).unwrap().1).collect(),
        inverse_bind_matrices: FIG_BONES
            .iter()
            .map(|n| bind_world.iter().find(|(name, _)| name == n).unwrap().1.invert())
            .collect(),
        bind_matrix: Matrix4::IDENTITY,
        bind_matrix_inverse: Matrix4::IDENTITY,
        bind_mode: "attached",
        bounding_sphere: ngc_geo::bounds::Sphere { center: Vector3::new(0.0, 0.7, 0.0), radius: 1.7 },
        bounding_box: ngc_geo::bounds::Box3 { min: Vector3::new(-1.2, -0.3, -1.6), max: Vector3::new(1.2, 2.1, 1.6) },
        cast_shadow: false,
        receive_shadow: false,
    });
    id
}
pub const FIG_BONES: [&str; 17] = [
    "pelvis",
    "spine",
    "chest",
    "neck",
    "head",
    "upperArmL",
    "forearmL",
    "handL",
    "upperArmR",
    "forearmR",
    "handR",
    "thighL",
    "shinL",
    "footL",
    "thighR",
    "shinR",
    "footR",
];
#[derive(Clone, Copy, Debug)]
pub struct Channels {
    pub erdl: f64,
    pub mitch: f64,
    pub skin: f64,
    pub fold: f64,
    pub rough: f64,
    pub metal: f64,
    pub paint: f64,
}
impl Default for Channels {
    fn default() -> Self {
        Self { erdl: 0.0, mitch: 0.0, skin: 0.0, fold: 0.0, rough: 0.9, metal: 0.0, paint: 0.0 }
    }
}
#[derive(Clone, Debug, Default)]
pub struct FigBuilder {
    pub source_uuid_draws: u64,
    pub p: Vec<f64>,
    pub n: Vec<f64>,
    pub c: Vec<f64>,
    pub f: Vec<f64>,
    pub r: Vec<f64>,
    pub t: Vec<f64>,
    pub si: Vec<u16>,
    pub sw: Vec<f64>,
    pub index: Vec<usize>,
    pub tris: usize,
}
fn weights(acc: &[(String, f64)]) -> Vec<(usize, f64)> {
    let mut e = acc.iter().filter(|(_, w)| *w > 1e-4).cloned().collect::<Vec<_>>();
    e.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    e.truncate(4);
    let mut t = 0.0;
    for (_, w) in &e {
        t += w;
    }
    e.into_iter()
        .map(|(n, w)| (FIG_BONES.iter().position(|b| *b == n).unwrap_or(0), w / if t != 0.0 { t } else { 1.0 }))
        .collect()
}
impl FigBuilder {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn count(&self) -> usize {
        self.p.len() / 3
    }
    fn w(&mut self, acc: &[(String, f64)]) {
        let e = weights(acc);
        for i in 0..4 {
            self.si.push(e.get(i).map(|e| e.0 as u16).unwrap_or(0));
            self.sw.push(e.get(i).map(|e| e.1).unwrap_or(0.0));
        }
    }
    pub fn add_surface(&mut self, s: Option<&Surface>) -> &mut Self {
        let Some(s) = s else {
            return self;
        };
        let base = self.count();
        for i in 0..s.verts {
            self.p.extend_from_slice(&s.pos[i * 3..i * 3 + 3]);
            self.n.extend_from_slice(&s.nor[i * 3..i * 3 + 3]);
            self.c.extend_from_slice(&s.col[i * 3..i * 3 + 3]);
            self.f.extend_from_slice(&s.fig[i * 4..i * 4 + 4]);
            self.r.extend_from_slice(&s.rm[i * 2..i * 2 + 2]);
            self.t.push(s.pt.get(i).copied().unwrap_or(0.0));
            if s.skin_acc[i].is_empty() {
                self.w(&[("pelvis".into(), 1.0)]);
            } else {
                self.w(&s.skin_acc[i]);
            }
        }
        for j in &s.index {
            self.index.push(base + j);
        }
        self.tris += s.index.len() / 3;
        self
    }
    pub fn add_kit(&mut self, k: &Kit, m: Channels, skin: &Skin, xf: Option<&Matrix4>) -> &mut Self {
        if k.empty() {
            return self;
        }
        self.source_uuid_draws += k.source_geometry_draws();
        self.add_geometry(&k.geometry(), m, skin, xf)
    }
    pub fn add_geometry(&mut self, g: &BufferGeometry, m: Channels, skin: &Skin, xf: Option<&Matrix4>) -> &mut Self {
        let mut g = g.clone();
        if let Some(xf) = xf {
            g.apply_matrix4(xf);
        }
        let p = g.position();
        let n = g.attribute("normal").unwrap();
        let c = g.attribute("color").unwrap();
        let base = self.count();
        let rigid = if let Skin::Name(s) = skin { Some(weights(&[(s.clone(), 1.0)])) } else { None };
        for i in 0..p.count() {
            let (x, y, z) = (p.get_x(i), p.get_y(i), p.get_z(i));
            self.p.extend([x, y, z]);
            self.n.extend([n.get_x(i), n.get_y(i), n.get_z(i)]);
            self.c.extend([c.get_x(i), c.get_y(i), c.get_z(i)]);
            self.f.extend([m.erdl, m.mitch, m.skin, m.fold]);
            self.r.extend([m.rough, m.metal]);
            self.t.push(m.paint);
            if let Some(rw) = &rigid {
                self.si.extend([rw[0].0 as u16, 0, 0, 0]);
                self.sw.extend([1.0, 0.0, 0.0, 0.0]);
            } else {
                let mut a = vec![];
                sdfmesh::chain_weights(skin, x, y, z, &mut a);
                self.w(&a);
            }
            self.index.push(base + i);
        }
        self.tris += p.count() / 3;
        self
    }
    pub fn source_geometry_draws(&self) -> u64 {
        self.source_uuid_draws + 4 // FigBuilder.geometry: new BufferGeometry
    }
    pub fn geometry(&self) -> BufferGeometry {
        let mut g = BufferGeometry::new();
        for (n, a, it) in [
            ("position", &self.p, 3),
            ("normal", &self.n, 3),
            ("color", &self.c, 3),
            ("aFig", &self.f, 4),
            ("aRM", &self.r, 2),
            ("aPaint", &self.t, 1),
        ] {
            g.set_attribute(n, BufferAttribute::from_f64(a, it));
        }
        g.set_attribute("skinIndex", BufferAttribute::new(Array::U16(self.si.clone()), 4, false));
        g.set_attribute("skinWeight", BufferAttribute::from_f64(&self.sw, 4));
        g.set_index_attribute(Some(index_attribute(&self.index, self.count())));
        g.compute_bounding_sphere();
        g
    }
}
fn index_attribute(index: &[usize], count: usize) -> BufferAttribute {
    BufferAttribute::new(
        if count > 65535 {
            Array::U32(index.iter().map(|i| *i as u32).collect())
        } else {
            Array::U16(index.iter().map(|i| *i as u16).collect())
        },
        1,
        false,
    )
}
pub type BoneWorld = Vec<(String, Matrix4)>;
pub fn bake_pose(geo: &BufferGeometry, bind: &BoneWorld, pose: &BoneWorld) -> BufferGeometry {
    let mut matrices = vec![];
    for n in FIG_BONES {
        let b = &bind.iter().find(|(k, _)| k == n).unwrap().1;
        let p = pose.iter().find(|(k, _)| k == n).map(|(_, m)| m).unwrap_or(b);
        matrices.push(p.multiply(&b.invert()));
    }
    let normals = matrices.iter().map(Matrix3::get_normal_matrix).collect::<Vec<_>>();
    let mut g = geo.clone();
    let p = geo.position();
    let n = geo.attribute("normal").unwrap();
    let si = geo.attribute("skinIndex").unwrap();
    let sw = geo.attribute("skinWeight").unwrap();
    for i in 0..p.count() {
        let v = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
        let nn = Vector3::new(n.get_x(i), n.get_y(i), n.get_z(i));
        let (mut a, mut b) = (Vector3::ZERO, Vector3::ZERO);
        for k in 0..4 {
            let w = sw.get_component(i, k);
            if w == 0.0 {
                continue;
            }
            let j = si.get_component(i, k) as usize;
            a = a.add_scaled_vector(v.apply_matrix4(&matrices[j]), w);
            b = b.add_scaled_vector(nn.apply_matrix3(&normals[j]), w);
        }
        g.attribute_mut("position").unwrap().set_xyz(i, a.x, a.y, a.z);
        b = b.normalize();
        g.attribute_mut("normal").unwrap().set_xyz(i, b.x, b.y, b.z);
    }
    g.delete_attribute("skinIndex");
    g.delete_attribute("skinWeight");
    g.compute_bounding_sphere();
    g
}
pub fn merge_fig(list: &[BufferGeometry]) -> BufferGeometry {
    assert!(!list.is_empty());
    let mut out = BufferGeometry::new();
    let mut idx = vec![];
    let mut base = 0;
    for (n, first) in list[0].attributes() {
        let it = first.item_size;
        let total = list.iter().map(|g| g.attribute(n).map(|a| a.count()).unwrap_or(g.position().count()) * it).sum();
        let mut arr = vec![0.0f32; total];
        let mut o = 0;
        for g in list {
            if let Some(a) = g.attribute(n) {
                let count = a.count() * it;
                for i in 0..count {
                    arr[o + i] = a.array.get(i) as f32;
                }
            }
            o += g.position().count() * it;
        }
        out.set_attribute(n, BufferAttribute::from_f32(arr, it));
    }
    for g in list {
        let n = g.position().count();
        if let Some(ix) = &g.index {
            for i in 0..ix.count() {
                idx.push(ix.get_x(i) as usize + base);
            }
        } else {
            for i in 0..n {
                idx.push(i + base);
            }
        }
        base += n;
    }
    out.set_index_attribute(Some(index_attribute(&idx, base)));
    out.compute_bounding_sphere();
    out
}
pub fn palette(name: &str) -> [u32; 4] {
    match name {
        "mitchell" => [0x6f7b42, 0x55633a, 0x3c4829, 0x2b311e],
        "og107" => [0x55583b, 0x50533a, 0x4a4c34, 0x5b5e40],
        "woodland" => [0x6b6d47, 0x3f4a2c, 0x5a4630, 0x1c1d18],
        _ => [0x7a8752, 0x4a5733, 0x5c4b31, 0x1f2119],
    }
}
pub fn fig_material(camo: &str, seed: f64, skin: u32, side: Side) -> Material {
    let camo = if camo.is_empty() { "erdl" } else { camo };
    let seed = seed % 8.0;
    let cache_key = format!(
        "lp-person|{camo}|{}|{skin}|{}",
        ngc_core::jsutil::js_num_str(seed),
        match side {
            Side::Front => 0,
            Side::Back => 1,
            Side::Double => 2,
        }
    );
    let skin = Color::from_hex(skin as f64);
    let base = Color::from_hex(0xc79a77 as f64);
    let colors = |name: &str| {
        palette(name).map(|h| {
            let c = Color::from_hex(h as f64);
            [c.r, c.g, c.b]
        })
    };
    let mut m = Material {
        key: cache_key,
        name: "RKfig/person".into(),
        vertex_colors: true,
        roughness: 0.9,
        metalness: 0.0,
        side,
        ..Material::default()
    };
    m.patches.push("lp-person-v2".into());
    m.extra.push(("lpCam".into(), serde_json::to_string(&colors(camo)).unwrap()));
    m.extra.push(("lpMit".into(), serde_json::to_string(&colors("mitchell")).unwrap()));
    m.extra.push(("lpSeed".into(), serde_json::to_string(&[seed * 3.7, seed * 1.9, seed * 5.3]).unwrap()));
    m.extra
        .push(("lpSkin".into(), serde_json::to_string(&[skin.r / base.r, skin.g / base.g, skin.b / base.b]).unwrap()));
    m.extra.push(("lpPlain".into(), if camo == "og107" { "1" } else { "0" }.into()));
    m
}
/// Reuse the source material identity within a model. A caller supplies the source camo/seed/skin/side key.
pub fn material_key(model: &mut Model, camo: &str, seed: f64, skin: u32, side: Side) -> String {
    let m = fig_material(camo, seed, skin, side);
    if let Some(old) = model.materials.iter().find(|old| old.key == m.key) {
        return old.key.clone();
    }
    model.add_material(m)
}
