//! soldiermodel.js's shared transform rig. Pose, weapon and hitbox rules build on these same objects.
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::Model;
use serde_json::{Value, json};
mod feet;
mod hitboxes;
pub use hitboxes::{hitboxes, kit_armour, raycast_hitboxes};
pub(crate) mod math;
mod pose;
#[path = "soldiermodel/stance.rs"]
mod stance;
pub use pose::{PoseProfile, pose_skeleton, pose_skeleton_with_profile};
pub use stance::{POSE_BONES, StancePose, stance_pose};
#[path = "soldiermodel/seated.rs"]
mod seated;
pub use seated::pose_initial_seat;
pub struct Person {
    pub lod: ObjId,
    pub meshes: Vec<(String, ObjId)>,
    pub material: String,
    pub tris: Vec<usize>,
    pub grip_base: Value,
    pub grip_profiles: [Option<String>; 2],
    pub seed: f64,
    pub idle: bool,
}
pub struct Skeleton {
    pub model: Model,
    pub bones: Vec<(String, ObjId)>,
    pub rest: Vec<(String, Vector3)>,
    pub state: Value,
    pub tmp: Value,
    pub person: Option<Person>,
    pub kit: Value,
    pub weapon_model: Option<crate::weaponmodels::WeaponParts>,
    pub weapon_key: Option<String>,
    pub grenade: Option<ObjId>,
}
impl Skeleton {
    pub fn bone(&self, name: &str) -> ObjId {
        self.bones.iter().find(|(n, _)| n == name).unwrap().1
    }
    /// Source buildMarine's setWeapon closure. Detach the previous model before adding the newly selected one.
    pub fn set_weapon(&mut self, key: Option<&str>, figures: &mut crate::humanfig::HumanFigures) {
        let root = self.bone("root");
        if let Some(old) = self.weapon_model.take() {
            let ids = self.model.graph.subtree(old.group);
            self.model.graph.remove(root, old.group);
            for id in ids {
                self.model.scene.meshes.remove(&id);
            }
        }
        let key = key.filter(|key| !key.is_empty());
        self.weapon_key = key.map(str::to_owned);
        if let Some(key) = key {
            let detail = self.tmp["weaponDetail"].as_str().unwrap_or("low");
            let w = crate::weaponmodels::add_weapon_model(&mut self.model, root, key, &json!({"detail":detail}));
            figures.source_uuid_draws += w.source_geometry_draws;
            let materials: &[&str] = match key {
                "M16A1" | "M16A1/M203" | "M60" => &["KITMAT.steel", "KITMAT.plastic", "M16.aperture"],
                "M72A2" => &["weapon.paint", "KITMAT.lambert", "KITMAT.steel", "M16.aperture"],
                "M1911A1" => &["KITMAT.steel", "KITMAT.plastic"],
                _ => unreachable!(),
            };
            for material in materials {
                figures.note_source_material(material);
            }
            if key == "M60" {
                figures.source_uuid_draws += 4; /* one uncached source heat material */
            }
            self.weapon_model = Some(w);
        }
    }
    pub fn update_matrices(&mut self) {
        let root = self.bone("root");
        self.model.graph.update_matrix_world(root, true);
        for s in &mut self.model.skins {
            if s.bind_mode == "attached" {
                s.bind_matrix_inverse = self.model.graph[s.mesh].matrix_world.invert();
            } else {
                s.bind_matrix_inverse = s.bind_matrix.invert();
            }
        }
    }
}
pub fn create_skeleton() -> Skeleton {
    create_skeleton_in(Model::new(), None)
}
pub fn create_skeleton_in(mut model: Model, parent: Option<ObjId>) -> Skeleton {
    let root = if let Some(parent) = parent { model.add_group(parent, "soldier") } else { model.root };
    model.graph[root].name = "soldier".into();
    let mut bones = vec![("root".into(), root)];
    let mut rest = vec![];
    for r in crate::humanfig::data()["RIG"].as_array().unwrap() {
        let name = r[0].as_str().unwrap();
        let parent = r[1].as_str().unwrap();
        let parent = bones.iter().find(|(n, _)| n == parent).unwrap().1;
        let id = model.add_group(parent, name);
        let v = Vector3::new(r[2][0].as_f64().unwrap(), r[2][1].as_f64().unwrap(), r[2][2].as_f64().unwrap());
        model.graph[id].position = v;
        bones.push((name.into(), id));
        rest.push((name.into(), v));
    }
    Skeleton {
        model,
        bones,
        rest,
        state: json!({"quats":{},"t":0}),
        tmp: json!({}),
        person: None,
        kit: json!({}),
        weapon_model: None,
        weapon_key: None,
        grenade: None,
    }
}
/// Default FIG construction, with the M16/no-weapon paths required by rotary seated passengers.
pub fn build_marine(o: &Value, figures: &mut crate::humanfig::HumanFigures) -> Skeleton {
    build_marine_in(Model::new(), None, o, figures)
}
pub fn build_marine_in(
    model: Model,
    parent: Option<ObjId>,
    o: &Value,
    figures: &mut crate::humanfig::HumanFigures,
) -> Skeleton {
    let mut sk = create_skeleton_in(model, parent);
    let seed = o["seed"].as_f64().unwrap_or(1.0);
    if o["detail"] == "low" && o["variation"] != false {
        let delta = ((seed % 5.0) - 2.0) * 0.03;
        sk.tmp["statureDelta"] = json!(delta);
        let chest = sk.bone("chest");
        sk.model.graph[chest].position.y += delta;
    }
    sk.kit = json!({"helmet":o["helmet"]!=false,"vest":o["vest"]!=false});
    let mut options = o.clone();
    if !options.is_object() {
        options = json!({});
    }
    options["seed"] = json!(seed);
    options["vest"] = sk.kit["vest"].clone();
    options["helmet"] = sk.kit["helmet"].clone();
    figures.attach_marine(&mut sk, &options);
    let key = if o.get("weapon").is_some_and(|v| v.is_null() || v == false || v == "") {
        None
    } else {
        Some(o["weapon"].as_str().unwrap_or("M16A1"))
    };
    sk.tmp["weaponDetail"] = json!(o["detail"].as_str().filter(|s| !s.is_empty()).unwrap_or("low"));
    sk.set_weapon(key, figures);
    sk
}
pub fn make_pose(o: &Value) -> Value {
    let mut p = json!({"stance":"stand","stanceFrom":"stand","stanceTo":"stand","stanceT":1,"speed":0,"gait":"idle","gaitPhase":0,"lean":0,"ads":0,"lower":0,"aimPitch":0,"aimYaw":0,"headYaw":0,"headPitch":0,"moveF":0,"moveR":0,"breath":0,"cls":"rifle"});
    if let Some(fields) = o.as_object() {
        for (k, v) in fields {
            p[k] = v.clone();
        }
    }
    p
}
/// Pure projection of the real rifleman's selected class, current action and LAW state; operates no weapon.
pub fn apply_rifleman_weapon_pose(p: &mut Value, r: &crate::rifleman::Rifleman) {
    let cls = r.cur().and_then(|w| w.def()["cls"].as_str()).unwrap_or("none");
    p["cls"] = json!(if cls == "none" { "rifle" } else { cls });
    p["action"] = r
        .cur()
        .and_then(|w| w.state.get("act"))
        .filter(|a| math::truth(a))
        .map_or(Value::Null, |a| json!({"name":a["name"],"p":a["t"].as_f64().unwrap()/a["dur"].as_f64().unwrap()}));
    let law = r
        .carrier()
        .filter(|w| w.state["key"] == "M72A2")
        .and_then(|w| w.state["law"].as_str())
        .filter(|s| !s.is_empty());
    p["weaponState"] = law.map_or(
        Value::Null,
        |law| json!({"law":if law=="closed"{0}else{1},"lawSights":if law=="closed"{0}else{1},"armed":law=="armed"}),
    );
}
