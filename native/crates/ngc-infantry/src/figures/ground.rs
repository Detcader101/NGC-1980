//! Optional ground-plane endpoints baked from the articulated rig, not the source lite whole-body tilt.
use super::*;
use crate::{
    figgeo::FIG_BONES,
    humanfig,
    soldiermodel::{PoseProfile, Skeleton},
};
use ngc_core::three::Matrix4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroundProfile {
    #[default]
    Source,
    NativeGroundContact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundError {
    NeedsFixedEquipment,
    NotPrepared,
}
#[derive(Clone, Copy, Debug)]
pub struct GroundPose {
    pub root: ObjId,
    pub body: ObjId,
    pub weapon: ObjId,
    pub eye: ObjId,
    pub contacts: [ObjId; 2],
    pub wrists: [ObjId; 2],
    pub elbows: [ObjId; 2],
    pub shoulders: [ObjId; 2],
}
impl FigureLibrary {
    /// Build both static low-pose endpoints before the first import. Native ground contact composes
    /// with NativeFixedM16; the source equipment path is left available through its original methods.
    /// Plane is actor-root Y=0. The host owns terrain placement/orientation; no uneven-terrain claim.
    pub fn prepare_ground_contacts(&mut self, f: &mut Figure, figures: &mut HumanFigures) -> Result<(), GroundError> {
        if f.ground.is_some() {
            return Ok(());
        }
        let scale = f.equipment.as_ref().ok_or(GroundError::NeedsFixedEquipment)?.body_scale;
        let rifle = self.native_rifle.as_ref().unwrap().clone();
        let poses = ["crouch", "prone"].map(|stance| {
            let b = bake(f.variant % 4, scale, stance, figures);
            let root = f.model.add_group(f.model.root, "nativeGroundPose");
            f.model.graph[root].visible = false;
            let material = f.model.scene.meshes[&f.upper].material.clone();
            let body = f.model.add_mesh(root, "nativeGroundBody", b.body, &material);
            let weapon = f.model.add_group(root, "M16A1");
            f.model.graph[weapon].position = b.weapon_position;
            f.model.graph[weapon].set_quaternion(b.weapon_rotation);
            f.model.graph[weapon].scale = Vector3::splat(1.0 / scale);
            f.model.add_mesh(weapon, "nativeCrowdM16", rifle.geometry.clone(), &material);
            let mut frames = |name: &str, p: [Vector3; 2]| {
                p.map(|p| {
                    let id = f.model.add_group(root, name);
                    f.model.graph[id].position = p;
                    id
                })
            };
            let contacts = frames("nativeHandContact", b.contacts);
            let wrists = frames("nativeWrist", b.wrists);
            let elbows = frames("nativeElbow", b.elbows);
            let shoulders = frames("nativeShoulder", b.shoulders);
            let eye = f.model.add_group(root, "nativeGroundEye");
            f.model.graph[eye].position = b.eye;
            GroundPose { root, body, weapon, eye, contacts, wrists, elbows, shoulders }
        });
        f.ground = Some(poses);
        Ok(())
    }
}
impl Figure {
    pub fn ground_poses(&self) -> Option<&[GroundPose; 2]> {
        self.ground.as_ref()
    }
    /// Same phase/state inputs as pose_lite. Only kneel/aim/prone use the prepared native endpoints.
    /// No construction, vertex scan, skinning, allocation or topology change in this call.
    pub fn pose_lite_with_ground_profile(
        &mut self,
        state: &str,
        phase: f64,
        profile: GroundProfile,
    ) -> Result<(), GroundError> {
        let index = match state {
            "kneel" | "aim" => Some(0),
            "prone" => Some(1),
            _ => None,
        };
        if profile == GroundProfile::NativeGroundContact && index.is_some() && self.ground.is_none() {
            return Err(GroundError::NotPrepared);
        }
        self.pose_lite(state, phase);
        if profile == GroundProfile::NativeGroundContact {
            if let Some(i) = index {
                if let Some(seated) = self.seated {
                    self.model.graph[seated].visible = false;
                }
                self.model.graph[self.body].visible = false;
                self.model.graph[self.ground.as_ref().unwrap()[i].root].visible = true;
            }
        }
        Ok(())
    }
}
struct Bake {
    body: BufferGeometry,
    weapon_position: Vector3,
    weapon_rotation: Quaternion,
    eye: Vector3,
    contacts: [Vector3; 2],
    wrists: [Vector3; 2],
    elbows: [Vector3; 2],
    shoulders: [Vector3; 2],
}
fn bake(variant: usize, scale: f64, stance: &str, figures: &mut HumanFigures) -> Bake {
    let skin = [0xc39a78u32, 0x8d6448, 0x5e4030, 0xd2a888][variant];
    let mut sk = soldiermodel::build_marine(
        &json!({"seed":2,"face":0,"detail":"low","variation":false,"sleeves":"rolled","pack":true,"skin":skin,"weapon":"M16A1"}),
        figures,
    );
    let p = soldiermodel::make_pose(&json!({"stance":stance}));
    soldiermodel::pose_skeleton_with_profile(&mut sk, &p, 0.0, None, figures, PoseProfile::Source);
    figures.set_marine_grip_profiles(&mut sk, Some("tube28"), None);
    let gun = sk.weapon_model.as_ref().unwrap().group;
    let q = sk.model.graph.get_world_quaternion(gun);
    let mut position = sk.model.graph.get_world_position(gun).multiply_scalar(scale);
    let root = sk.bone("root");
    sk.model.graph[root].scale = Vector3::splat(scale);
    let left = Quaternion::from_rotation_matrix(&Matrix4::make_basis(
        Vector3::Z,
        Vector3::new(-1.0, 0.0, 0.0),
        Vector3::new(0.0, -1.0, 0.0),
    ));
    let right = Quaternion::from_axis_angle(Vector3::X, -0.22).multiply(Quaternion::from_rotation_matrix(
        &Matrix4::make_basis(Vector3::new(0.0, -1.0, 0.0), Vector3::X, Vector3::Z),
    ));
    let rotations = [left, right];
    let centres = [crate::handkit::tp_grip_frame(Some("tube28")).centre, crate::handkit::tp_grip_frame(None).centre]
        .map(|p| Vector3::new(p[0], p[1], p[2]));
    let anchors = [sk.weapon_model.as_ref().unwrap().anchor("fore"), sk.weapon_model.as_ref().unwrap().anchor("grip")];
    let offsets = std::array::from_fn::<_, 2, _>(|i| {
        anchors[i].sub(centres[i].apply_quaternion(rotations[i])).apply_quaternion(q)
    });
    let shoulders = ["upperArmL", "upperArmR"].map(|n| {
        let id = sk.bone(n);
        sk.model.graph.get_world_position(id)
    });
    // Bounded rigid translation into both scaled arm reach ranges, leaving all authored links intact.
    for _ in 0..32 {
        for i in 0..2 {
            let d = position.add(offsets[i]).sub(shoulders[i]);
            let len = d.length();
            let fit = len.clamp(0.19 * scale, 0.55 * scale);
            if len > 1e-12 {
                position = position.add_scaled_vector(d, (fit - len) / len);
            }
        }
    }
    for (i, side, pole) in [(0, "L", Vector3::new(-0.5, -1.0, 0.1)), (1, "R", Vector3::new(0.6, -1.0, 0.3))] {
        super::native_equipment::arm(&mut sk, side, position.add(offsets[i]), pole, scale);
        let hand = sk.bone(&format!("hand{side}"));
        let parent = sk.model.graph[hand].parent().unwrap();
        let pq = sk.model.graph.get_world_quaternion(parent);
        sk.model.graph[hand].set_quaternion(pq.invert().multiply(q).multiply(rotations[i]));
        sk.model.graph[hand].scale = Vector3::splat(1.0 / scale);
    }
    sk.update_matrices();
    let geo = body_geometry(&sk, figures);
    let pose = FIG_BONES.iter().map(|n| (n.to_string(), sk.model.graph[sk.bone(n)].matrix_world)).collect();
    let mut body = figgeo::bake_pose(&geo, humanfig::bind_pose(), &pose);
    super::native_equipment::crowd_skin_tone(&mut body, variant);
    let min = (0..body.position().count()).map(|i| body.position().get_y(i)).fold(f64::INFINITY, f64::min);
    let lift = 0.002 - min; // Actual built skin/cloth/sole support, not an authored joint or an equipment bound.
    body.translate(0.0, lift, 0.0);
    body.scale(1.0 / scale, 1.0 / scale, 1.0 / scale);
    let local = |p: Vector3| p.add(Vector3::new(0.0, lift, 0.0)).multiply_scalar(1.0 / scale);
    let points = |sk: &mut Skeleton, names: [&str; 2]| {
        names.map(|n| {
            let id = sk.bone(n);
            local(sk.model.graph.get_world_position(id))
        })
    };
    let eye = {
        let h = sk.bone("head");
        local(sk.model.graph.local_to_world(h, Vector3::new(0.0, 0.09, -0.095)))
    };
    Bake {
        body,
        weapon_position: local(position),
        weapon_rotation: q,
        eye,
        contacts: anchors.map(|p| local(position.add(p.apply_quaternion(q)))),
        wrists: points(&mut sk, ["handL", "handR"]),
        elbows: points(&mut sk, ["forearmL", "forearmR"]),
        shoulders: points(&mut sk, ["upperArmL", "upperArmR"]),
    }
}
fn body_geometry(sk: &Skeleton, figures: &mut HumanFigures) -> BufferGeometry {
    let mut o = sk.person.as_ref().unwrap().grip_base.clone();
    o["lod"] = json!("far");
    let far = figures.marine_geometry(&o);
    let si = far.attribute("skinIndex").unwrap();
    let sw = far.attribute("skinWeight").unwrap();
    let idx = far.index.as_ref().unwrap();
    let is_hand = |i: usize| {
        (0..4).any(|k| sw.get_component(i, k) > 0.5 && FIG_BONES[si.get_component(i, k) as usize].contains("hand"))
    };
    let mut selected = vec![];
    for t in (0..idx.count()).step_by(3) {
        let v = [idx.get_x(t) as usize, idx.get_x(t + 1) as usize, idx.get_x(t + 2) as usize];
        if !v.iter().any(|i| is_hand(*i)) {
            selected.extend(v);
        }
    }
    // Reuse all original vertex arrays; the index alone omits the unresolved far hands.
    let mut cloth = far;
    cloth.set_index(selected.into_iter().map(|i| i as u32).collect());
    let mut hands = figgeo::FigBuilder::new();
    for (side, profile) in [("L", Some("tube28")), ("R", None)] {
        hands.add_surface(Some(&figures.hand_surface(side, "grip", 0.008, None, profile)));
    }
    let mut merged = figgeo::merge_fig(&[cloth, hands.geometry()]);
    // Tag actual soles, shins and hands for independent contact checks of the baked result.
    let si = merged.attribute("skinIndex").unwrap();
    let sw = merged.attribute("skinWeight").unwrap();
    let tags = (0..si.count())
        .map(|i| {
            let k = (0..4).max_by(|a, b| sw.get_component(i, *a).total_cmp(&sw.get_component(i, *b))).unwrap();
            let n = FIG_BONES[si.get_component(i, k) as usize];
            if n.contains("foot") {
                1.0
            } else if n.contains("shin") {
                2.0
            } else if n == "handL" {
                3.0
            } else {
                0.0
            }
        })
        .collect::<Vec<_>>();
    merged.set_attribute("aNativeGroundPart", BufferAttribute::from_f64(&tags, 1));
    // Omitted far hand vertices must not contribute phantom supports or renderer bounds.
    let mut map = std::collections::HashMap::new();
    let mut keep = vec![];
    let index = merged
        .index
        .as_ref()
        .unwrap()
        .array
        .to_f64()
        .into_iter()
        .map(|i| {
            *map.entry(i as usize).or_insert_with(|| {
                let k = keep.len() as u32;
                keep.push(i as usize);
                k
            })
        })
        .collect::<Vec<_>>();
    let mut out = BufferGeometry::new();
    for (name, a) in merged.attributes() {
        let values =
            keep.iter().flat_map(|i| (0..a.item_size).map(move |k| a.get_component(*i, k))).collect::<Vec<_>>();
        out.set_attribute(name, BufferAttribute::from_f64(&values, a.item_size));
    }
    out.set_index(index);
    out.compute_bounding_sphere();
    out
}
