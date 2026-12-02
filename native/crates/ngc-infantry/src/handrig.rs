//! Articulated first-person hands and the pure fitted-hand morph controller.
use crate::meshkit::{self, Kit, PaintColor};
use ngc_core::{
    jsmath as m,
    three::{Matrix4, ObjId, Vector3},
};
use ngc_geo::{Array, BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side, model::SkinBinding};
#[derive(Clone, Copy, Debug)]
pub struct FittedHandPose {
    pub open: f64,
    pub index: f64,
    pub rail: f64,
    pub profile_wrist: Vector3,
    pub rail_wrist: Option<Vector3>,
    pub wrist: Vector3,
    pub weights: [f64; 3],
}
fn unit(v: f64) -> f64 {
    if v.is_finite() { m::max(0.0, m::min(1.0, v)) } else { 0.0 }
}
impl FittedHandPose {
    pub fn new(profile_wrist: Vector3, rail_wrist: Option<Vector3>) -> Self {
        let mut s = Self {
            open: 0.0,
            index: 0.0,
            rail: 0.0,
            profile_wrist,
            rail_wrist,
            wrist: Vector3::ZERO,
            weights: [0.0; 3],
        };
        s.apply();
        s
    }
    pub fn set_pose(&mut self, open: f64, index: f64) {
        self.open = unit(open);
        self.index = unit(index);
        self.apply();
    }
    pub fn set_rail(&mut self, amount: f64) {
        self.rail = unit(amount);
        self.apply();
    }
    pub fn apply(&mut self) {
        let free = 1.0 - self.rail;
        self.weights = [free * self.open, self.rail, free * (self.index - self.open)];
        self.wrist = self.profile_wrist;
        if let Some(rail) = self.rail_wrist {
            self.wrist = self.wrist.lerp(rail, self.rail);
        }
    }
}
pub struct Hand {
    pub model: Model,
    pub mesh: ObjId,
    pub bones: Vec<ObjId>,
    pub wrist: Vector3,
    pub open: f64,
    pub index: f64,
    side: f64,
    fingers: Vec<(ObjId, ObjId)>,
    thumb: ObjId,
}
impl Hand {
    pub fn pose(&mut self, open: f64, index: f64) {
        self.open = m::max(0.0, m::min(1.0, open));
        self.index = m::max(0.0, m::min(1.0, index));
        for (i, (base, tip)) in self.fingers.iter().enumerate() {
            let o = if i == 0 { self.index } else { self.open };
            let mut e = self.model.graph[*base].rotation();
            e.y = -self.side * o * (1.08 + i as f64 * 0.035);
            self.model.graph[*base].set_rotation(e);
            let mut e = self.model.graph[*base].rotation();
            e.z = self.side * o * (i as f64 - 1.5) * 0.025;
            self.model.graph[*base].set_rotation(e);
            let mut e = self.model.graph[*tip].rotation();
            e.y = -self.side * o * 0.72;
            self.model.graph[*tip].set_rotation(e);
        }
        let mut e = self.model.graph[self.thumb].rotation();
        e.y = self.side * self.open * 0.35;
        self.model.graph[self.thumb].set_rotation(e);
        let mut e = self.model.graph[self.thumb].rotation();
        e.z = -self.side * self.open * 0.22;
        self.model.graph[self.thumb].set_rotation(e);
    }
    pub fn update_matrix_world(&mut self) {
        self.model.update_matrix_world();
    }
}
fn sphere(k: &mut Kit, r: f64, c: impl Into<PaintColor>, pos: [f64; 3], seg: usize, scale: Option<[f64; 3]>) {
    k.sphere(r, c, pos, seg, scale, [0.0; 3], [0.0, std::f64::consts::TAU], [0.0, std::f64::consts::PI]);
}
fn bone(model: &mut Model, parent: ObjId, p: [f64; 3], bones: &mut Vec<ObjId>) -> ObjId {
    let id = model.add_group(parent, "");
    model.graph[id].position = Vector3::new(p[0], p[1], p[2]);
    bones.push(id);
    id
}
pub fn build_hand(side: &str) -> Hand {
    let s = if side == "L" { -1.0 } else { 1.0 };
    let skin = meshkit::vary_paint(0xc79a77, 0.025, 0.035);
    let mut model = Model::new();
    let root = model.root;
    let root_bone = model.add_group(root, "");
    let mut bones = vec![root_bone];
    let mut pieces = Vec::new();
    let mut fingers = vec![];
    let mut k = Kit::default();
    sphere(&mut k, 1.0, skin.clone(), [s * 0.033, -0.002, 0.029], 16, Some([0.019, 0.046, 0.049]));
    sphere(&mut k, 1.0, skin.clone(), [s * 0.029, 0.027, 0.039], 12, Some([0.022, 0.022, 0.031]));
    sphere(&mut k, 1.0, skin.clone(), [s * 0.035, -0.003, 0.073], 12, Some([0.018, 0.031, 0.031]));
    for i in 0..3 {
        k.rod(
            [s * 0.050, 0.021 - i as f64 * 0.019, 0.006],
            [s * 0.048, 0.015 - i as f64 * 0.016, 0.058],
            0.0015,
            0xc49a79,
            true,
            6,
        );
    }
    pieces.push((k.geometry(), 0));
    for i in 0..4 {
        let y = 0.030 - i as f64 * 0.021;
        let length = [0.94, 1.0, 0.96, 0.80][i];
        let a = [s * 0.041, y, -0.010];
        let b = [-s * 0.010 * length, y, -0.026];
        let c = [-s * 0.024 * length, y, 0.001];
        let base = bone(&mut model, root_bone, a, &mut bones);
        let tip = bone(&mut model, base, [b[0] - a[0], b[1] - a[1], b[2] - a[2]], &mut bones);
        let mut pk = Kit::default();
        pk.rod(a, b, 0.0087, skin.clone(), true, 10);
        sphere(&mut pk, 0.0095, skin.clone(), a, 10, Some([1.05, 0.9, 1.0]));
        sphere(&mut pk, 0.0089, skin.clone(), b, 10, None);
        pieces.push((pk.geometry(), bones.iter().position(|id| *id == base).unwrap()));
        let mut dk = Kit::default();
        dk.rod(b, c, 0.0078, skin.clone(), true, 10);
        sphere(&mut dk, 0.0078, skin.clone(), c, 10, None);
        sphere(&mut dk, 1.0, 0xd4b29a, [-s * (0.029 * length), y + 0.001, -0.001], 10, Some([0.0015, 0.0058, 0.009]));
        dk.rod(
            [-s * 0.020 * length, y - 0.006, -0.016],
            [-s * 0.020 * length, y + 0.006, -0.016],
            0.0008,
            0xaf8262,
            true,
            5,
        );
        pieces.push((dk.geometry(), bones.iter().position(|id| *id == tip).unwrap()));
        fingers.push((base, tip));
    }
    let thumb = bone(&mut model, root_bone, [s * 0.027, 0.039, 0.035], &mut bones);
    let mut tk = Kit::default();
    sphere(&mut tk, 1.0, skin.clone(), [s * 0.024, 0.046, 0.018], 12, Some([0.014, 0.016, 0.025]));
    tk.rod([s * 0.024, 0.051, 0.011], [-s * 0.010, 0.054, -0.010], 0.010, skin.clone(), true, 10);
    sphere(&mut tk, 0.010, skin, [-s * 0.010, 0.054, -0.010], 10, Some([1.0, 0.8, 1.0]));
    sphere(&mut tk, 1.0, 0xd4b29a, [-s * 0.012, 0.062, -0.010], 10, Some([0.008, 0.0015, 0.010]));
    pieces.push((tk.geometry(), bones.iter().position(|id| *id == thumb).unwrap()));
    let count = pieces.iter().map(|(g, _)| g.position().count()).sum::<usize>();
    let mut positions = vec![0.0f32; count * 3];
    let mut colors = positions.clone();
    let mut normals = positions.clone();
    let mut indices = vec![0u16; count * 4];
    let mut weights = vec![0.0f32; count * 4];
    let mut offset = 0;
    for (g, bone) in pieces {
        let n = g.position().count();
        for (name, out) in [("position", &mut positions), ("color", &mut colors), ("normal", &mut normals)] {
            let a = g.attribute(name).unwrap();
            for i in 0..n {
                for j in 0..3 {
                    out[offset * 3 + i * 3 + j] = a.get_component(i, j) as f32;
                }
            }
        }
        for i in offset..offset + n {
            indices[i * 4] = bone as u16;
            weights[i * 4] = 1.0;
        }
        offset += n;
    }
    let mut geometry = BufferGeometry::new();
    for (name, array, size) in [
        ("position", Array::F32(positions), 3),
        ("normal", Array::F32(normals), 3),
        ("color", Array::F32(colors), 3),
        ("skinIndex", Array::U16(indices), 4),
        ("skinWeight", Array::F32(weights), 4),
    ] {
        geometry.set_attribute(name, BufferAttribute::new(array, size, false));
    }
    geometry.compute_bounding_sphere();
    let bounds = ngc_geo::bounds::Box3::from_buffer_attribute(geometry.position());
    let sphere = geometry.bounding_sphere.unwrap();
    let material = model.add_material(Material {
        kind: MaterialKind::Phong,
        vertex_colors: true,
        shininess: 12.0,
        specular: ngc_core::three::Color::from_hex(0x241a15 as f64),
        side: Side::Double,
        ..Default::default()
    });
    let mesh = model.add_mesh(root, &format!("hand{side}"), geometry, &material);
    model.graph.add(mesh, root_bone);
    model.graph.update_matrix_world(root, true);
    let inverse_bind_matrices = bones.iter().map(|id| model.graph[*id].matrix_world.invert()).collect();
    model.skins.push(SkinBinding {
        mesh,
        bones: bones.clone(),
        inverse_bind_matrices,
        bind_matrix: Matrix4::IDENTITY,
        bind_matrix_inverse: Matrix4::IDENTITY,
        bind_mode: "attached",
        bounding_sphere: sphere,
        bounding_box: bounds,
        cast_shadow: false,
        receive_shadow: false,
    });
    Hand {
        model,
        mesh,
        bones,
        wrist: Vector3::new(s * 0.036, 0.0, 0.097),
        open: 0.0,
        index: 0.0,
        side: s,
        fingers,
        thumb,
    }
}
