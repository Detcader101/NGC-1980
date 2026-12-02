use super::*;
use crate::{
    handrig::FittedHandPose,
    meshkit::{self, Kit, PaintMode},
};
use ngc_core::three::ObjId;
use ngc_geo::{Model, Side, model::MorphTargets};
#[derive(Clone)]
struct Profile {
    grip_r: f64,
    trigger: bool,
    thumb: String,
    key: String,
    mesh: ObjId,
    wrist: Vector3,
    tris: usize,
}
/// Cached welded FP hand profiles, with source morph weights and wrist frames.
pub struct FittedHand {
    /// Source Group and both allocated profile meshes (the open mesh stays detached).
    pub source_uuid_draws: u64,
    pub group: ObjId,
    pub side: String,
    pub pose: FittedHandPose,
    pub tris: usize,
    profiles: Vec<Profile>,
    active: Option<usize>,
    rail: Option<HandSurface>,
}
impl FittedHand {
    pub fn add(model: &mut Model, parent: ObjId, side: &str, surfaces: &mut HandSurfaces) -> Self {
        let group = model.add_group(parent, "");
        let mut hand = Self {
            source_uuid_draws: 4,
            group,
            side: side.into(),
            pose: FittedHandPose::new(Vector3::ZERO, None),
            tris: 0,
            profiles: vec![],
            active: None,
            rail: None,
        };
        hand.fit(model, surfaces, if side == "L" { 0.024 } else { 0.017 }, side == "R", "wrap");
        hand
    }
    pub fn fit(&mut self, model: &mut Model, surfaces: &mut HandSurfaces, grip_r: f64, trigger: bool, thumb: &str) {
        let key = format!("{}:{trigger}:{thumb}", ngc_core::jsutil::js_num_str(grip_r));
        if self.active.is_some_and(|i| self.profiles[i].key == key) {
            return;
        }
        if let Some(i) = self.active {
            model.graph[self.profiles[i].mesh].visible = false;
        }
        let index = if let Some(i) = self.profiles.iter().position(|p| p.key == key) {
            i
        } else {
            let o = serde_json::json!({"side":self.side,"gripR":grip_r,"trigger":trigger,"thumb":thumb});
            let a = surfaces.sdf_hand_geo(&o);
            let mut open = o.clone();
            open["open"] = serde_json::json!(true);
            let b = surfaces.sdf_hand_geo(&open);
            let mut index = o.clone();
            index["indexOpen"] = serde_json::json!(true);
            let index = surfaces.sdf_hand_geo(&index);
            if self.rail.is_none() {
                self.rail =
                    Some(surfaces.sdf_hand_geo(&serde_json::json!({"side":self.side,"gripR":0.017,"trigger":false})));
            }
            let material = crate::figgeo::material_key(model, "erdl", 1.0, 0xc69a78, Side::Front);
            let mesh = model.add_mesh(self.group, &format!("hand{}", self.side), a.geometry, &material);
            let rail = &self.rail.as_ref().unwrap().geometry;
            let attributes = ["position", "normal"]
                .iter()
                .map(|name| {
                    (
                        name.to_string(),
                        vec![
                            b.geometry.attribute(name).unwrap().clone(),
                            rail.attribute(name).unwrap().clone(),
                            index.geometry.attribute(name).unwrap().clone(),
                        ],
                    )
                })
                .collect();
            model.morph_targets.push((
                mesh,
                MorphTargets {
                    attributes,
                    names: vec!["0".into(), "1".into(), "2".into()],
                    relative: false,
                    influences: vec![0.0; 3],
                },
            ));
            self.source_uuid_draws += 8; // source grip and detached open Mesh
            self.profiles.push(Profile {
                key,
                mesh,
                wrist: a.wrist,
                tris: a.tris,
                grip_r,
                trigger,
                thumb: thumb.into(),
            });
            self.profiles.len() - 1
        };
        self.active = Some(index);
        self.tris = self.profiles[index].tris;
        self.pose.profile_wrist = self.profiles[index].wrist;
        self.pose.rail_wrist = self.rail.as_ref().map(|r| r.wrist);
        model.graph[self.profiles[index].mesh].visible = true;
        self.apply(model);
    }
    pub fn profile_keys(&self) -> Vec<&str> {
        self.profiles.iter().map(|p| p.key.as_str()).collect()
    }
    pub fn fit_options(&self) -> (f64, bool, &str) {
        let p = &self.profiles[self.active.expect("fitted hand profile")];
        (p.grip_r, p.trigger, &p.thumb)
    }
    pub fn apply(&mut self, model: &mut Model) {
        self.pose.apply();
        if let Some(i) = self.active {
            let mesh = self.profiles[i].mesh;
            let (_, morph) = model.morph_targets.iter_mut().find(|(id, _)| *id == mesh).unwrap();
            morph.influences = self.pose.weights.to_vec();
            model.graph[mesh].visible = true;
        }
    }
    pub fn set_pose(&mut self, model: &mut Model, open: f64, index: f64) {
        self.pose.set_pose(open, index);
        self.apply(model);
    }
    pub fn set_rail(&mut self, model: &mut Model, amount: f64) {
        self.pose.set_rail(amount);
        self.apply(model);
    }
}
pub fn add_segment(
    model: &mut Model,
    parent: ObjId,
    len: f64,
    r0: f64,
    r1: f64,
    side: &str,
    watch: bool,
    fore: bool,
) -> (ObjId, usize) {
    let (group, tris, _) = add_segment_counted(model, parent, len, r0, r1, side, watch, fore);
    (group, tris)
}
pub(crate) fn add_segment_counted(
    model: &mut Model,
    parent: ObjId,
    len: f64,
    r0: f64,
    r1: f64,
    side: &str,
    watch: bool,
    fore: bool,
) -> (ObjId, usize, u64) {
    let mut k = Kit::default();
    let cloth = meshkit::erdl_paint(0.06, if side == "L" { 3.0 } else { 5.0 });
    let sd = if side == "L" { 3.0 } else { 7.0 };
    k.add(
        crate::handkit::sleeve_geo(
            len,
            r0 * 1.04,
            r1 * if fore { 1.1 } else { 1.0 },
            crate::handkit::SleeveOptions {
                seed: sd + if fore { 1.0 } else { 0.0 },
                folds: 1.0,
                cuff: fore,
                seg: 24,
                rows: 18,
            },
        ),
        cloth.clone(),
        [0.0; 3],
        [0.0; 3].into(),
        None,
        PaintMode::Local,
    );
    if !fore {
        let mut g = ngc_geo::primitives::sphere_geometry(
            1.0,
            20.0,
            ngc_core::jsmath::max(5.0, ngc_core::jsmath::to_int32(20.0 * 0.66) as f64),
        );
        meshkit::weld_normals(&mut g);
        k.add(g, cloth, [0.0, -len + 0.008, 0.0], [0.0; 3].into(), Some([r1 * 1.07, r1 * 1.07, r1]), PaintMode::Local);
    }
    let mut k_sleeve = k.pos.len() / 3;
    if fore {
        let rc = r1 * 1.1 * 1.05 + 0.002;
        let mut g = ngc_geo::primitives::torus_geometry(rc, 0.0035, 6.0, 24.0, std::f64::consts::TAU);
        g.rotate_x(std::f64::consts::PI / 2.0);
        k.add(
            g,
            meshkit::erdl_paint(0.06, sd + 2.0),
            [0.0, -len + 0.001, 0.0],
            [0.0; 3].into(),
            None,
            PaintMode::Local,
        );
        k_sleeve = k.pos.len() / 3;
        k.rbox(0.014, 0.03, 0.006, 0.0025, 0x4c5a35, [0.0, -len + 0.02, rc + 0.001], [0.0; 3], 1, 1);
        k.cyl(0.0035, 0.0035, 0.002, 0x2a2a20, [0.0, -len + 0.012, rc + 0.005], "z", 8, None, false);
    }
    if watch {
        let y = -len + 0.03;
        let mut g = ngc_geo::primitives::torus_geometry(r1 * 0.98, 0.004, 6.0, 20.0, std::f64::consts::TAU);
        g.rotate_x(std::f64::consts::PI / 2.0);
        k.add(
            g,
            meshkit::surface_paint(0x3e4030, "webbing"),
            [0.0, y, 0.0],
            [0.0; 3].into(),
            Some([1.0, 2.2, 1.0]),
            PaintMode::World,
        );
        k.cyl(
            0.017,
            0.018,
            0.009,
            meshkit::surface_paint(0x151515, "steel"),
            [0.0, y, -(r1 + 0.004)],
            "z",
            16,
            None,
            false,
        );
        k.cyl(
            0.0145,
            0.0145,
            0.002,
            meshkit::surface_paint(0xcfcbb8, "plastic"),
            [0.0, y, -(r1 + 0.009)],
            "z",
            16,
            None,
            false,
        );
        k.box_(0.0012, 0.009, 0.0005, 0x101010, [0.0, y + 0.0035, -(r1 + 0.0102)], [0.0; 3], 1);
        k.box_(0.007, 0.0012, 0.0005, 0x101010, [0.003, y, -(r1 + 0.0102)], [0.0; 3], 1);
        k.cyl(0.0025, 0.0025, 0.004, 0x2a2a2a, [0.0185, y, -(r1 + 0.004)], "x", 8, None, false);
    }
    let tris = k.tris();
    let mut geo = k.geometry();
    let n = geo.position().count();
    let mut fig = vec![0.0f32; n * 4];
    let mut rm = vec![0.0f32; n * 2];
    let base = ngc_core::three::Color::from_hex(0x4a5733 as f64);
    let color = geo.attribute_mut("color").unwrap();
    for i in 0..n {
        let camo = if i < k_sleeve { 1.0 } else { 0.0 };
        fig[i * 4] = camo;
        fig[i * 4 + 3] = camo;
        rm[i * 2] = if camo != 0.0 { 0.93 } else { 0.6 };
        if camo != 0.0 {
            color.set_xyz(i, base.r, base.g, base.b);
        }
    }
    geo.set_attribute("aFig", BufferAttribute::new(Array::F32(fig), 4, false));
    geo.set_attribute("aRM", BufferAttribute::new(Array::F32(rm), 2, false));
    let material =
        crate::figgeo::material_key(model, "erdl", if side == "L" { 3.0 } else { 5.0 }, 0xc79a77, Side::Double);
    let group = model.add_group(parent, "");
    model.add_mesh(group, "", geo, &material);
    (group, tris, k.source_geometry_draws() + 8)
}
