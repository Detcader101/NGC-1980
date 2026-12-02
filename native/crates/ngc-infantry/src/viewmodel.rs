//! Engine-free first-person surface and pose rules; renderer/device ownership remains in the application.
mod actions;
mod events;
mod fitted;
mod initial;
mod placement;
mod retained;
mod sights;
mod tracks;
use crate::{
    humanfig::SdfHandRecorder,
    sdfmesh::{MeshOptions, Primitive, Scalar, SdfKit, Shape, Skin},
};
pub use actions::{ActionProfile, ActionState, HeldItems};
pub use events::{EventQueue, ViewEvent};
pub use fitted::{FittedHand, add_segment};
pub use initial::InitialView;
use ngc_core::three::{Matrix4, Quaternion, Vector3};
use ngc_geo::{Array, BufferAttribute, BufferGeometry};
pub use placement::{Placement, PlacementState};
pub use retained::{Brass, ViewLibrary, Viewmodel};
use serde_json::Value;
pub use sights::{SightLine, SightProfile};
use std::collections::{HashMap, HashSet};
pub use tracks::{action_sample, authored_tracks};
struct Bind {
    geo: BufferGeometry,
    weights: Vec<Vec<(usize, f64)>>,
    parents: Vec<usize>,
    index_primitives: HashSet<usize>,
    inverse: Vec<Matrix4>,
    tris: usize,
}
#[derive(Default)]
pub struct HandSurfaces {
    /// Source BufferGeometry allocations/clones, four Math.random draws each.
    pub source_uuid_draws: u64,
    binds: HashMap<String, Bind>,
}
pub struct HandSurface {
    pub geometry: BufferGeometry,
    pub wrist: Vector3,
    pub tris: usize,
}
fn description(o: &Value) -> (SdfKit, Vector3, HashSet<usize>, u64) {
    let mut sdf = SdfKit::new();
    let mut rec = SdfHandRecorder::new(
        &mut sdf,
        None,
        Skin::Name(format!("hand{}", o["side"].as_str().unwrap_or("R"))),
        0.0026,
        None,
    );
    let (wrist, index) = crate::handkit::fp_hand_sdf_indexed(&mut rec, o);
    let draws = rec.source_uuid_draws;
    (sdf, wrist, index.into_iter().collect(), draws)
}
fn primitive_frame(p: &Primitive) -> Matrix4 {
    let (q, centre, scale) = match &p.shape {
        Shape::Capsule { a, ba, ra, rb, .. } => {
            let z = Vector3::new(ba[0], ba[1], ba[2]);
            let len = z.length();
            let z = z.multiply_scalar(1.0 / len);
            let x = Vector3::new(0.0, 1.0, 0.0).cross(z).normalize();
            let y = z.cross(x);
            (
                Quaternion::from_rotation_matrix(&Matrix4::make_basis(x, y, z)),
                Vector3::new(a[0], a[1], a[2]),
                Vector3::new((ra + rb) / 2.0, (ra + rb) / 2.0, len),
            )
        }
        Shape::Ellip { c, r, rot, .. } => {
            (rotation(*rot), Vector3::new(c[0], c[1], c[2]), Vector3::new(r[0], r[1], r[2]))
        }
        Shape::Rbox { c, b, rad, rot } => {
            (rotation(*rot), Vector3::new(c[0], c[1], c[2]), Vector3::new(b[0] + rad, b[1] + rad, b[2] + rad))
        }
        _ => panic!("unsupported hand primitive"),
    };
    Matrix4::compose(centre, q, scale)
}
fn rotation(r: Option<[f64; 9]>) -> Quaternion {
    r.map_or(Quaternion::IDENTITY, |r| {
        Quaternion::from_rotation_matrix(&Matrix4::set(
            r[0], r[1], r[2], 0.0, r[3], r[4], r[5], 0.0, r[6], r[7], r[8], 0.0, 0.0, 0.0, 0.0, 1.0,
        ))
    })
}
impl HandSurfaces {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn sdf_hand_geo(&mut self, o: &Value) -> HandSurface {
        let side = o["side"].as_str().unwrap_or("R");
        if !self.binds.contains_key(side) {
            let (mut sdf, _, index_primitives, draws) =
                description(&serde_json::json!({"side":side,"gripR":0.024,"trigger":false,"open":true}));
            self.source_uuid_draws += draws;
            let parents = sdf
                .prims
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let nail = p
                        .options
                        .material
                        .as_ref()
                        .is_some_and(|mat| matches!(mat.col,Scalar::Number(n) if n==0xe0bba4 as f64));
                    if nail && i > 0 && matches!(sdf.prims[i - 1].shape, Shape::Capsule { .. }) { i - 1 } else { i }
                })
                .collect::<Vec<_>>();
            for (i, p) in sdf.prims.iter_mut().enumerate() {
                p.options.skin = Some(Skin::Name(i.to_string()));
            }
            let s = sdf.mesh(0.0031, &MeshOptions { iters: 4, ..Default::default() }).unwrap();
            self.source_uuid_draws += 4; // source bind BufferGeometry
            let mut geo = BufferGeometry::new();
            for (name, a, size) in [
                ("position", &s.pos, 3),
                ("normal", &s.nor, 3),
                ("color", &s.col, 3),
                ("aFig", &s.fig, 4),
                ("aRM", &s.rm, 2),
            ] {
                geo.set_attribute(name, BufferAttribute::from_f64(a, size));
            }
            let index = if s.verts > 65535 {
                Array::U32(s.index.iter().map(|i| *i as u32).collect())
            } else {
                Array::U16(s.index.iter().map(|i| *i as u16).collect())
            };
            geo.set_index_attribute(Some(BufferAttribute::new(index, 1, false)));
            let weights = s
                .skin_acc
                .iter()
                .map(|acc| {
                    let mut entries = acc.iter().map(|(i, w)| (i.parse::<usize>().unwrap(), *w)).collect::<Vec<_>>();
                    entries.sort_by_key(|(i, _)| *i);
                    let total = entries.iter().fold(0.0, |sum, (_, w)| sum + w);
                    assert!(total > 0.0, "unbound SDF hand vertex");
                    entries.into_iter().map(|(i, w)| (i, w / total)).collect()
                })
                .collect();
            let inverse = sdf.prims.iter().map(|p| primitive_frame(p).invert()).collect();
            self.binds.insert(side.into(), Bind { geo, weights, parents, index_primitives, inverse, tris: s.tris });
        }
        let (sdf, wrist, _, draws) = description(o);
        self.source_uuid_draws += draws;
        let bind = &self.binds[side];
        assert_eq!(sdf.prims.len(), bind.inverse.len(), "hand pose changed primitive topology");
        let opened = if o["indexOpen"] == true {
            let mut o = o.clone();
            o["open"] = serde_json::json!(true);
            o["indexOpen"] = serde_json::json!(false);
            let (sdf, _, _, draws) = description(&o);
            self.source_uuid_draws += draws;
            Some(sdf)
        } else {
            None
        };
        let transforms = bind
            .parents
            .iter()
            .map(|i| {
                let source = match opened.as_ref() {
                    Some(opened) if bind.index_primitives.contains(i) => &opened.prims[*i],
                    _ => &sdf.prims[*i],
                };
                primitive_frame(source).multiply(&bind.inverse[*i])
            })
            .collect::<Vec<_>>();
        self.source_uuid_draws += 4; // source BufferGeometry.clone
        let mut g = bind.geo.clone();
        let rest = bind.geo.position();
        let p = g.attribute_mut("position").unwrap();
        for i in 0..p.count() {
            let mut sum = Vector3::ZERO;
            for (j, weight) in &bind.weights[i] {
                let v = Vector3::new(rest.get_x(i), rest.get_y(i), rest.get_z(i)).apply_matrix4(&transforms[*j]);
                sum = sum.add_scaled_vector(v, *weight);
            }
            p.set_xyz(i, sum.x, sum.y, sum.z);
        }
        g.compute_vertex_normals();
        g.compute_bounding_sphere();
        HandSurface { geometry: g, wrist, tris: bind.tris }
    }
}
/// FP arm handles in the camera/viewmodel frame. The source virtual shoulder is kept separate from the host anchor.
#[derive(Clone, Debug)]
pub struct Arm {
    pub upper: ngc_core::three::ObjId,
    pub forearm: ngc_core::three::ObjId,
    pub hand: ngc_core::three::ObjId,
    pub shoulder: Vector3,
    pub pole: Vector3,
    pub side: String,
}
pub fn solve_arm(model: &mut ngc_geo::Model, arm: &Arm, wrist: Vector3, constrain_hand: bool) {
    use ngc_core::jsmath as m;
    let down = Vector3::new(0.0, -1.0, 0.0);
    let d = wrist.sub(arm.shoulder);
    let distance = d.length();
    let d = if distance > 1e-8 { d.multiply_scalar(1.0 / distance) } else { down };
    let length = m::min(0.31 + 0.28 - 0.003, m::max((0.31_f64 - 0.28).abs() + 0.003, distance));
    let mut arm_wrist = wrist;
    let mut shoulder = arm.shoulder;
    if (distance - length).abs() > 1e-8 {
        if constrain_hand {
            arm_wrist = arm.shoulder.add_scaled_vector(d, length);
            model.graph[arm.hand].position = model.graph[arm.hand].position.add(arm_wrist.sub(wrist));
            model.graph[arm.hand].update_matrix();
        } else {
            shoulder = wrist.add_scaled_vector(d, -length);
        }
    }
    let x = (0.31 * 0.31 - 0.28 * 0.28 + length * length) / (2.0 * length);
    let h = m::max(0.0, 0.31 * 0.31 - x * x).sqrt();
    let mut pole = arm.pole;
    pole = pole.add_scaled_vector(d, -pole.dot(d));
    if pole.length_sq() < 1e-10 {
        pole = Vector3::new(0.0, if d.y.abs() < 0.9 { 1.0 } else { 0.0 }, if d.y.abs() < 0.9 { 0.0 } else { 1.0 });
        pole = pole.add_scaled_vector(d, -pole.dot(d));
    }
    pole = pole.normalize();
    let elbow = shoulder.add_scaled_vector(d, x).add_scaled_vector(pole, h);
    model.graph[arm.upper].position = shoulder;
    model.graph[arm.upper].set_quaternion(Quaternion::from_unit_vectors(down, elbow.sub(shoulder).normalize()));
    model.graph[arm.forearm].position = elbow;
    let roll_y = elbow.sub(arm_wrist).normalize();
    let mut roll_z = Vector3::new(if arm.side == "L" { 1.0 } else { -1.0 }, 0.0, 0.0)
        .apply_quaternion(model.graph[arm.hand].quaternion());
    roll_z = roll_z.add_scaled_vector(roll_y, -roll_z.dot(roll_y));
    if roll_z.length_sq() < 1e-8 {
        roll_z = pole;
        roll_z = roll_z.add_scaled_vector(roll_y, -roll_z.dot(roll_y));
    }
    roll_z = roll_z.normalize();
    let roll_x = roll_y.cross(roll_z).normalize();
    roll_z = roll_x.cross(roll_y);
    model.graph[arm.forearm]
        .set_quaternion(Quaternion::from_rotation_matrix(&Matrix4::make_basis(roll_x, roll_y, roll_z)));
}
