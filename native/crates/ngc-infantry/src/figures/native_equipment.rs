//! Native crowd equipment: bake the fitted arms once; keep the actual rifle and hands at metre scale.
use super::*;
use crate::{
    figgeo::FIG_BONES,
    humanfig,
    soldiermodel::{PoseProfile, Skeleton},
    weaponmodels,
};
use ngc_core::three::Matrix4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EquipmentProfile {
    #[default]
    Source,
    NativeFixedM16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipmentError {
    UnsupportedBodyScale,
}
/// Contact frames retained with the baked geometry, in the same arms parent as the rigid rifle.
/// Root translation/rotation are free. Body scale is selected at construction; changing root scale later
/// scales all equipment again, so rebuild before import when changing an actor's stature.
pub struct CrowdEquipment {
    pub weapon: CrowdWeapon,
    pub hand_contacts: [ObjId; 2],
    pub wrists: [ObjId; 2],
    pub shoulders: [ObjId; 2],
    pub elbows: [ObjId; 2],
    pub body_scale: f64,
}
pub struct CrowdWeapon {
    pub group: ObjId,
    pub anchors: serde_json::Value,
}
impl CrowdWeapon {
    pub fn anchor(&self, name: &str) -> Vector3 {
        let v = &self.anchors[name];
        Vector3::new(v[0].as_f64().unwrap_or(0.0), v[1].as_f64().unwrap_or(0.0), v[2].as_f64().unwrap_or(0.0))
    }
}
#[derive(Clone)]
pub(super) struct RifleBake {
    pub geometry: BufferGeometry,
    pub anchors: serde_json::Value,
}
#[derive(Clone)]
pub(super) struct EquipmentBake {
    arms: BufferGeometry,
    weapon_position: Vector3,
    weapon_rotation: Quaternion,
    contacts: [Vector3; 2],
    wrists: [Vector3; 2],
    shoulders: [Vector3; 2],
    elbows: [Vector3; 2],
}
impl FigureLibrary {
    /// Optional native equipment beside the unchanged source constructor. Native accepts the complete
    /// source crowd stature range .95..1.05 (and .90..1.10), keeping the high-detail M16 at .9995m.
    /// Prepare this cache before displaying/importing actors. No skinning or vertex work per frame.
    pub fn build_marine_with_equipment(
        &mut self,
        variant: usize,
        scale: f64,
        figures: &mut HumanFigures,
        profile: EquipmentProfile,
    ) -> Result<Figure, EquipmentError> {
        if profile == EquipmentProfile::Source {
            return Ok(self.build_marine(variant, scale, figures));
        }
        if !scale.is_finite() || !(0.90..=1.10).contains(&scale) {
            return Err(EquipmentError::UnsupportedBodyScale);
        }
        let key = (variant % 4, scale.to_bits());
        let baked = if let Some((_, baked)) = self.native_equipment.iter().find(|(k, _)| *k == key) {
            baked.clone()
        } else {
            let baked = bake(variant % 4, scale, figures);
            // Random source statures can all differ. Bound retained bake memory, independent of actor count.
            if self.native_equipment.len() == 16 {
                self.native_equipment.pop_front();
            }
            self.native_equipment.push_back((key, baked.clone()));
            baked
        };
        let mut f = self.build_marine(variant, scale, figures);
        let arms_mesh = f.model.graph[f.arms].children()[0];
        f.model.scene.meshes.get_mut(&arms_mesh).unwrap().geometry = baked.arms;
        let rifle = self.native_rifle.get_or_insert_with(bake_rifle).clone();
        let group = f.model.add_group(f.arms, "M16A1");
        let material = f.model.scene.meshes[&arms_mesh].material.clone();
        f.model.add_mesh(group, "nativeCrowdM16", rifle.geometry, &material);
        let weapon = CrowdWeapon { group, anchors: rifle.anchors };
        f.model.graph[weapon.group].position = baked.weapon_position;
        f.model.graph[weapon.group].set_quaternion(baked.weapon_rotation);
        f.model.graph[weapon.group].scale = Vector3::splat(1.0 / scale);
        let mut frames = |name: &str, points: [Vector3; 2]| {
            points.map(|p| {
                let id = f.model.add_group(f.arms, name);
                f.model.graph[id].position = p;
                id
            })
        };
        let hand_contacts = frames("nativeHandContact", baked.contacts);
        let wrists = frames("nativeWrist", baked.wrists);
        let shoulders = frames("nativeShoulder", baked.shoulders);
        let elbows = frames("nativeElbow", baked.elbows);
        f.equipment = Some(CrowdEquipment { weapon, hand_contacts, wrists, shoulders, elbows, body_scale: scale });
        Ok(f)
    }
}
fn bake_rifle() -> RifleBake {
    let mut w = weaponmodels::build_weapon_model("M16A1", &json!({"detail":"high"}));
    w.model.update_matrix_world();
    let inv = w.model.graph[w.parts.group].matrix_world.invert();
    let mut parts = vec![];
    for id in w.model.graph.subtree(w.parts.group) {
        let Some(mesh) = w.model.scene.meshes.get(&id) else { continue };
        let material = w.model.material(&mesh.material).unwrap();
        let mut g = mesh.geometry.clone();
        g.apply_matrix4(&inv.multiply(&w.model.graph[id].matrix_world));
        let count = g.position().count();
        let mut out = BufferGeometry::new();
        out.set_attribute("position", g.position().clone());
        out.set_attribute("normal", g.attribute("normal").unwrap().clone());
        let mut colors = vec![];
        let mut rm = vec![];
        for i in 0..count {
            let c = if material.vertex_colors {
                g.attribute("color").map(|a| Color::rgb(a.get_x(i), a.get_y(i), a.get_z(i))).unwrap_or(Color::WHITE)
            } else {
                Color::WHITE
            };
            colors.extend([c.r * material.color.r, c.g * material.color.g, c.b * material.color.b]);
            if let Some(a) = g.attribute("aRM") {
                rm.extend([a.get_x(i), a.get_y(i)]);
            } else {
                rm.extend([material.roughness, material.metalness]);
            }
        }
        out.set_attribute("color", BufferAttribute::from_f64(&colors, 3));
        out.set_attribute("aFig", BufferAttribute::from_f64(&vec![0.0; count * 4], 4));
        out.set_attribute("aRM", BufferAttribute::from_f64(&rm, 2));
        out.set_index(
            g.index
                .as_ref()
                .map(|a| a.array.to_f64().into_iter().map(|v| v as u32).collect::<Vec<_>>())
                .unwrap_or_else(|| (0..count as u32).collect()),
        );
        parts.push(out);
    }
    RifleBake { geometry: crowd_rifle(&figgeo::merge_fig(&parts)), anchors: w.parts.anchors }
}
fn crowd_rifle(g: &BufferGeometry) -> BufferGeometry {
    // Weld the source builder's triangle corners before using its qualified surviving-vertex
    // simplifier. A far rifle keeps the source's metre coordinates and material boundaries.
    let mut surface = crate::headcodec::Surface::default();
    let mut map = std::collections::BTreeMap::new();
    let mut remap = vec![];
    for i in 0..g.position().count() {
        let mut key = vec![];
        for name in ["position", "color", "aRM"] {
            let a = g.attribute(name).unwrap();
            for k in 0..a.item_size {
                key.push((a.get_component(i, k) * 1e7).round() as i64);
            }
        }
        let id = *map.entry(key).or_insert_with(|| {
            let id = surface.verts;
            surface.verts += 1;
            surface.pos.extend((0..3).map(|k| g.position().get_component(i, k)));
            surface.nor.extend((0..3).map(|k| g.attribute("normal").unwrap().get_component(i, k)));
            surface.col.extend((0..3).map(|k| g.attribute("color").unwrap().get_component(i, k)));
            surface.fig.extend([0.0; 4]);
            surface.rm.extend((0..2).map(|k| g.attribute("aRM").unwrap().get_component(i, k)));
            surface.skin_acc.push(vec![]);
            id
        });
        remap.push(id);
    }
    surface.index = g.index.as_ref().unwrap().array.to_f64().into_iter().map(|i| remap[i as usize]).collect();
    surface.tris = surface.index.len() / 3;
    let reduced = crate::sdfsimplify::simplify_surface(&surface, 1800, Some(0.02));
    let mut out = BufferGeometry::new();
    for (name, a, n) in [
        ("position", reduced.pos, 3),
        ("normal", reduced.nor, 3),
        ("color", reduced.col, 3),
        ("aFig", reduced.fig, 4),
        ("aRM", reduced.rm, 2),
    ] {
        out.set_attribute(name, BufferAttribute::from_f64(&a, n));
    }
    out.set_index(reduced.index.into_iter().map(|i| i as u32).collect());
    out.compute_bounding_sphere();
    out
}
// Two-link solve uses the actual scaled limb lengths; no source IK or authored links are changed.
pub(super) fn arm(sk: &mut Skeleton, side: &str, target: Vector3, pole: Vector3, scale: f64) {
    let upper = sk.bone(&format!("upperArm{side}"));
    let fore = sk.bone(&format!("forearm{side}"));
    let g = &mut sk.model.graph;
    let shoulder = g.get_world_position(upper);
    let delta = target.sub(shoulder);
    let (a, b) = (0.30 * scale, 0.27 * scale);
    let len = delta.length();
    assert!(len > (a - b).abs() && len < a + b, "fixed equipment must be reachable without stretching");
    let d = delta.normalize();
    let x = (a * a - b * b + len * len) / (2.0 * len);
    let h = (a * a - x * x).max(0.0).sqrt();
    let pole = pole.add_scaled_vector(d, -pole.dot(d)).normalize();
    let elbow = shoulder.add_scaled_vector(d, x).add_scaled_vector(pole, h);
    let parent = g[upper].parent().unwrap();
    let q = g.get_world_quaternion(parent);
    g[upper].set_quaternion(Quaternion::from_unit_vectors(
        Vector3::new(0.0, -1.0, 0.0),
        elbow.sub(shoulder).normalize().apply_quaternion(q.invert()),
    ));
    let q = g.get_world_quaternion(upper);
    g[fore].set_quaternion(Quaternion::from_unit_vectors(
        Vector3::new(0.0, -1.0, 0.0),
        target.sub(elbow).normalize().apply_quaternion(q.invert()),
    ));
}
fn bake(variant: usize, scale: f64, figures: &mut HumanFigures) -> EquipmentBake {
    let skin = [0xc39a78u32, 0x8d6448, 0x5e4030, 0xd2a888][variant];
    let mut sk = soldiermodel::build_marine(
        &json!({"seed":2,"detail":"low","variation":false,"sleeves":"rolled","skin":skin,"weapon":"M16A1"}),
        figures,
    );
    soldiermodel::pose_skeleton_with_profile(
        &mut sk,
        &soldiermodel::make_pose(&json!({})),
        0.0,
        None,
        figures,
        PoseProfile::NativeStandingM16,
    );
    sk.update_matrices();
    let gun = sk.weapon_model.as_ref().unwrap().group;
    let old_position = sk.model.graph.get_world_position(gun);
    let rotation = sk.model.graph.get_world_quaternion(gun);
    let wrists = ["handL", "handR"].map(|n| sk.model.graph.get_world_position(sk.bone(n)).sub(old_position));
    let hand_rotations = ["handL", "handR"].map(|n| sk.model.graph.get_world_quaternion(sk.bone(n)));
    let root = sk.bone("root");
    sk.model.graph[root].scale = Vector3::splat(scale);
    let position = old_position.multiply_scalar(scale);
    sk.model.graph[gun].scale = Vector3::splat(1.0 / scale);
    for (i, side, pole) in [(0, "L", Vector3::new(-0.5, -1.0, 0.1)), (1, "R", Vector3::new(0.6, -1.0, 0.3))] {
        arm(&mut sk, side, position.add(wrists[i]), pole, scale);
        let hand = sk.bone(&format!("hand{side}"));
        let parent = sk.model.graph[hand].parent().unwrap();
        let q = sk.model.graph.get_world_quaternion(parent);
        sk.model.graph[hand].set_quaternion(q.invert().multiply(hand_rotations[i]));
        // The hand's equipment contact surface keeps its qualified size, alongside the fixed rifle.
        sk.model.graph[hand].scale = Vector3::splat(1.0 / scale);
    }
    sk.update_matrices();
    let local = |p: Vector3| p.multiply_scalar(1.0 / scale).sub(Vector3::new(0.0, 1.46, 0.0));
    let points = |sk: &mut Skeleton, names: [&str; 2]| {
        names.map(|n| {
            let id = sk.bone(n);
            local(sk.model.graph.get_world_position(id))
        })
    };
    let contacts = [sk.weapon_model.as_ref().unwrap().anchor("fore"), sk.weapon_model.as_ref().unwrap().anchor("grip")]
        .map(|p| local(position.add(p.apply_quaternion(rotation))));
    let mut options = sk.person.as_ref().unwrap().grip_base.clone();
    options["lod"] = json!("far");
    options["gripProfiles"] = json!({"L":"tube28","R":null});
    let far = figures.marine_geometry(&options);
    let si = far.attribute("skinIndex").unwrap();
    let sw = far.attribute("skinWeight").unwrap();
    let dominant = |i: usize| {
        let k = (0..4).max_by(|a, b| sw.get_component(i, *a).total_cmp(&sw.get_component(i, *b))).unwrap();
        FIG_BONES[si.get_component(i, k) as usize]
    };
    let idx = far.index.as_ref().unwrap();
    let mut selected = vec![];
    for t in (0..idx.count()).step_by(3) {
        let v = [idx.get_x(t) as usize, idx.get_x(t + 1) as usize, idx.get_x(t + 2) as usize];
        if v.iter().any(|i| {
            let n = dominant(*i);
            n.contains("Arm") || n.contains("forearm")
        }) && !v.iter().any(|i| dominant(*i).contains("hand"))
        {
            selected.extend(v);
        }
    }
    let mut sleeves = BufferGeometry::new();
    for (name, a) in far.attributes() {
        let values =
            selected.iter().flat_map(|i| (0..a.item_size).map(move |k| a.get_component(*i, k))).collect::<Vec<_>>();
        sleeves.set_attribute(name, BufferAttribute::from_f64(&values, a.item_size));
    }
    sleeves.set_index((0..selected.len() as u32).collect::<Vec<_>>());
    // The far grid is 50mm: it cannot resolve a 28mm handguard or fingers. Keep only the arm cloth
    // at that tier; use the already-qualified hand builder at its 8mm contact-preserving resolution.
    let mut hands = figgeo::FigBuilder::new();
    for (side, profile) in [("L", Some("tube28")), ("R", None)] {
        hands.add_surface(Some(&figures.hand_surface(side, "grip", 0.008, None, profile)));
    }
    let geo = figgeo::merge_fig(&[sleeves, hands.geometry()]);
    let pose = FIG_BONES.iter().map(|n| (n.to_string(), sk.model.graph[sk.bone(n)].matrix_world)).collect();
    let mut posed = figgeo::bake_pose(&geo, humanfig::bind_pose(), &pose);
    posed.apply_matrix4(&Matrix4::make_scale(1.0 / scale, 1.0 / scale, 1.0 / scale));
    posed.translate(0.0, -1.46, 0.0);
    let si = geo.attribute("skinIndex").unwrap();
    let sw = geo.attribute("skinWeight").unwrap();
    let arm_vertex = |i: usize| {
        let k = (0..4).max_by(|a, b| sw.get_component(i, *a).total_cmp(&sw.get_component(i, *b))).unwrap();
        let n = FIG_BONES[si.get_component(i, k) as usize];
        n.contains("Arm") || n.contains("forearm") || n.contains("hand")
    };
    let idx = geo.index.as_ref().unwrap();
    let mut selected = vec![];
    for t in (0..idx.count()).step_by(3) {
        let v = [idx.get_x(t) as usize, idx.get_x(t + 1) as usize, idx.get_x(t + 2) as usize];
        if v.iter().any(|i| arm_vertex(*i)) {
            selected.extend(v);
        }
    }
    // Index the baked vertices once instead of expanding a crowd's arms to triangle soup.
    let mut remap = std::collections::HashMap::new();
    let mut unique = vec![];
    let indices = selected
        .iter()
        .map(|v| {
            *remap.entry(*v).or_insert_with(|| {
                let i = unique.len() as u32;
                unique.push(*v);
                i
            })
        })
        .collect::<Vec<_>>();
    let selected = unique;
    // Preserve the renderer's original figure attributes; source geometry/cache is never mutated.
    let mut arms = BufferGeometry::new();
    for name in ["position", "normal", "color", "aFig", "aRM"] {
        let a = posed.attribute(name).unwrap();
        let values =
            selected.iter().flat_map(|i| (0..a.item_size).map(move |k| a.get_component(*i, k))).collect::<Vec<_>>();
        arms.set_attribute(name, BufferAttribute::from_f64(&values, a.item_size));
    }
    // A measurement tag on the actual built hand vertices, also useful for downstream mesh inspection.
    let hands = selected
        .iter()
        .map(|i| {
            let mut side = 0.0;
            for k in 0..4 {
                let n = FIG_BONES[si.get_component(*i, k) as usize];
                if sw.get_component(*i, k) > 0.99 {
                    if n == "handL" {
                        side = 1.0;
                    } else if n == "handR" {
                        side = 2.0;
                    }
                }
            }
            side
        })
        .collect::<Vec<_>>();
    arms.set_attribute("aNativeHand", BufferAttribute::from_f64(&hands, 1));
    arms.set_index(indices);
    crowd_skin_tone(&mut arms, variant);
    arms.compute_bounding_sphere();
    EquipmentBake {
        arms,
        weapon_position: local(position),
        weapon_rotation: rotation,
        contacts,
        wrists: points(&mut sk, ["handL", "handR"]),
        shoulders: points(&mut sk, ["upperArmL", "upperArmR"]),
        elbows: points(&mut sk, ["forearmL", "forearmR"]),
    }
}
pub(super) fn crowd_skin_tone(g: &mut BufferGeometry, variant: usize) {
    let tone = Color::from_hex([0xc39a78u32, 0x8d6448, 0x5e4030, 0xd2a888][variant % 4] as f64);
    let reference = Color::from_hex(0xc79a77 as f64);
    let ratio = [tone.r / reference.r, tone.g / reference.g, tone.b / reference.b];
    for i in 0..g.position().count() {
        let k = g.attribute("aFig").unwrap().get_z(i);
        for (j, r) in ratio.into_iter().enumerate() {
            let c = g.attribute("color").unwrap().get_component(i, j);
            g.attribute_mut("color").unwrap().set_component(i, j, c * (1.0 + k * (r - 1.0)));
        }
        g.attribute_mut("aFig").unwrap().set_component(i, 2, 0.0);
    }
}
