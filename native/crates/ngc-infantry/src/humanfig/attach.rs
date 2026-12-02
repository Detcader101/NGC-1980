//! humanfig.js attachMarine / setMarineGripProfiles, on the shared native rig and descriptive Model skins.
use super::*;
use crate::soldiermodel::{Person, Skeleton};
fn targets(model: &mut ngc_geo::Model, id: ngc_core::three::ObjId, lids: Option<ngc_geo::BufferAttribute>, blink: f64) {
    model.morph_targets.retain(|(obj, _)| *obj != id);
    if let Some(lids) = lids {
        model.morph_targets.push((
            id,
            ngc_geo::model::MorphTargets {
                attributes: vec![("position".into(), vec![lids])],
                names: vec!["lids".into()],
                relative: false,
                influences: vec![blink],
            },
        ));
    }
}
fn options(base: &Value, lod: &str) -> Value {
    let mut o = base.clone();
    o["lod"] = json!(lod);
    o
}
impl HumanFigures {
    pub fn attach_marine(&mut self, sk: &mut Skeleton, o: &Value) {
        let seed = o["seed"].as_f64().unwrap_or(1.0);
        let tones = [0xc79a77, 0xb5835e, 0x8a5d40, 0x5e3f2c];
        let skin = o["skin"].as_u64().map(|v| v as u32).unwrap_or(tones[seed as usize % 4]);
        let face = o["face"].as_u64().map(|v| v as usize).unwrap_or_else(|| face_for(seed as usize, Some(skin), false));
        let high = o["detail"] == "high";
        let sleeves = o["sleeves"].as_str().filter(|s| !s.is_empty()).unwrap_or(if high || seed % 3.0 != 1.0 {
            "rolled"
        } else {
            "down"
        });
        let material = figgeo::material_key(
            &mut sk.model,
            if o["camo"] == "og107" { "og107" } else { "erdl" },
            seed,
            skin,
            ngc_geo::Side::Front,
        );
        self.note_source_material(&material);
        let mut base = json!({"face":face,"sleeves":sleeves,"build":o["build"].as_f64().unwrap_or((seed%3.0)/2.0),"vest":o["vest"]!=false,"helmet":o["helmet"]!=false,"pack":o["pack"]==true,"hands":if o.get("weapon").is_some_and(Value::is_null){"open"}else{"grip"}});
        for k in ["frags", "camo"] {
            if let Some(v) = o.get(k) {
                base[k] = v.clone();
            }
        }
        let root = sk.bone("root");
        let lod = sk.model.add_group(root, "personLOD");
        let levels: &[(&str, f64)] =
            if high { &[("hero", 0.0), ("near", 7.0), ("mid", 28.0)] } else { &[("near", 0.0), ("mid", 26.0)] };
        let mut meshes = vec![];
        let mut tris = vec![];
        let mut lod_levels = vec![];
        for (lv, dist) in levels {
            let o = options(&base, lv);
            let geo = self.marine_geometry(&o);
            let id = figgeo::make_skinned(
                &mut sk.model,
                root,
                &sk.bones,
                geo,
                &material,
                bind_pose(),
                &format!("person_{lv}"),
            );
            // makeSkinned normalizes the source cached geometry in place. Keep that cache mutation for later calls.
            self.geometries
                .insert(super::marine_geometry::geometry_key(&o), sk.model.scene.meshes[&id].geometry.clone());
            targets(&mut sk.model, id, self.marine_lids(&o), 0.0);
            sk.model.graph.add(lod, id);
            meshes.push((lv.to_string(), id));
            tris.push(sk.model.scene.meshes[&id].geometry.index.as_ref().unwrap().count() / 3);
            lod_levels.push((id, *dist));
        }
        sk.model.lods.push((lod, lod_levels));
        sk.model.graph.add(root, lod);
        sk.person = Some(Person {
            lod,
            meshes,
            material,
            tris,
            grip_base: base,
            grip_profiles: [None, None],
            seed,
            idle: !high,
        });
    }
    pub fn set_marine_grip_profiles(&mut self, sk: &mut Skeleton, left: Option<&str>, right: Option<&str>) -> bool {
        let Some(p) = &mut sk.person else {
            return false;
        };
        let left = left.filter(|s| !s.is_empty());
        let right = right.filter(|s| !s.is_empty());
        crate::handkit::tp_grip_frame(left);
        crate::handkit::tp_grip_frame(right);
        let next = [left.map(str::to_owned), right.map(str::to_owned)];
        if p.grip_profiles == next {
            return false;
        }
        let mut tris = vec![];
        for (lod, id) in &p.meshes {
            let blink = sk
                .model
                .morph_targets
                .iter()
                .find(|(obj, _)| obj == id)
                .and_then(|(_, t)| t.influences.first())
                .copied()
                .unwrap_or(0.0);
            let mut o = options(&p.grip_base, lod);
            o["gripProfiles"] = json!({"L":left,"R":right});
            let g = self.marine_geometry(&o);
            tris.push(g.index.as_ref().unwrap().count() / 3);
            sk.model.scene.meshes.get_mut(id).unwrap().geometry = g;
            targets(&mut sk.model, *id, self.marine_lids(&o), blink);
        }
        p.grip_profiles = next;
        p.tris = tris;
        true
    }
}
