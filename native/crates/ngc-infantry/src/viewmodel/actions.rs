//! viewmodel.js's FIG action identity, mechanical state and fitted hand-channel pass.
use super::{Arm, FittedHand, HandSurfaces, Placement, PlacementState, action_sample, authored_tracks, solve_arm};
use crate::{animation::ease_pose, handposes::hand_socket, rifleman::Rifleman, weaponmodels::WeaponParts};
use ngc_core::{
    jsmath as m,
    three::{Euler, ObjId, Order, Quaternion, Vector3},
};
use ngc_geo::Model;
use serde_json::{Value, json};
use std::sync::Arc;

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn vec(v: &Value) -> Vector3 {
    Vector3::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap())
}
fn quat(v: [f64; 3], order: Order) -> Quaternion {
    Quaternion::from_euler(Euler::new(v[0], v[1], v[2], order))
}

/// Source handMag/handMagazine/handRound visibility; the retained host owns those model caches.
#[derive(Clone, Debug, Default)]
pub struct HeldItems {
    pub group: bool,
    pub magazine: bool,
    pub round: bool,
}
#[derive(Clone, Debug)]
pub struct ActionState {
    pub profile: ActionProfile,
    /// Native presentation identity also observes slot/GL changes even when the visual model is cached.
    pub last_view_weapon: Option<(ObjId, i64, bool)>,
    /// Opaque identity of W.act, retained independently of its changing name/progress/data.
    pub last_action: Option<Arc<()>>,
    pub transition: f64,
    pub from_pos: [Vector3; 2],
    pub from_q: [Quaternion; 2],
    pub offset: [f64; 6],
    pub transitions: u64,
    pub action: Option<String>,
    pub progress: f64,
    pub state: Value,
    pub mag_offset: Option<[f64; 3]>,
    pub barrel_offset: Option<[f64; 3]>,
    pub held: HeldItems,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionProfile {
    #[default]
    Source,
    NativeHandTransitions,
}
impl Default for ActionState {
    fn default() -> Self {
        Self {
            profile: ActionProfile::Source,
            last_view_weapon: None,
            last_action: None,
            transition: 1.0,
            from_pos: [Vector3::ZERO; 2],
            from_q: [Quaternion::IDENTITY; 2],
            offset: [0.0; 6],
            transitions: 0,
            action: None,
            progress: 0.0,
            state: json!({}),
            mag_offset: None,
            barrel_offset: None,
            held: HeldItems::default(),
        }
    }
}
impl ActionState {
    pub fn with_profile(profile: ActionProfile) -> Self {
        Self { profile, ..Self::default() }
    }
    /// Preserve the selected profile and prior visual weapon: the native path captures a slot change on its next step.
    pub fn reset(&mut self) {
        self.last_action = None;
        self.transition = 1.0;
        self.offset.fill(0.0);
        self.action = None;
        self.progress = 0.0;
        self.held.group = false;
    }
    /// Called after PlacementState::step, on the same retained Model used by body/throw overlays.
    /// Borrows the actual gameplay read-only. Weapon::replace_action preserves explicit host action replacement.
    pub fn step(
        &mut self,
        dt: f64,
        r: &Rifleman,
        placement: &Placement,
        motion: &PlacementState,
        model: &mut Model,
        weapon: &mut WeaponParts,
        arms: &[Arm; 2],
        hands: &mut [FittedHand; 2],
        surfaces: &mut HandSurfaces,
    ) {
        let dt = if dt.is_finite() { m::max(0.0, dt) } else { 0.0 };
        let carrier = r.carrier().expect("action pose requires a carrier");
        let w = r.cur().expect("action pose requires a current weapon");
        let cs = &carrier.state;
        let s = &r.soldier.state;
        let gl = r.state["glMode"] == true && carrier.gl.is_some();
        let cls = if gl { "gl" } else { carrier.def()["cls"].as_str().unwrap() };
        let act = &w.state["act"];
        let active = truth(act);
        let name = act["name"].as_str().unwrap_or("");
        let key = w.state["key"].as_str().unwrap();
        let clip = active && authored_tracks()[key].get(name).is_some();
        let progress = if active { m::min(1.0, m::max(0.0, n(act, "t") / n(act, "dur"))) } else { 0.0 };
        self.action = if name.is_empty() { None } else { Some(name.into()) };
        self.progress = progress;
        let identity = if active { Some(w.action_identity.clone()) } else { None };
        let same = match (&identity, &self.last_action) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        let view_key = (weapon.group, n(&r.state, "slot") as i64, gl);
        let view_changed = self.profile == ActionProfile::NativeHandTransitions
            && self.last_view_weapon.is_some_and(|old| old != view_key);
        if self.profile == ActionProfile::NativeHandTransitions {
            self.last_view_weapon = Some(view_key);
        }
        if !same || view_changed {
            for i in 0..2 {
                self.from_pos[i] = model.graph[arms[i].hand].position;
                self.from_q[i] = model.graph[arms[i].hand].quaternion();
            }
            self.transition = if view_changed || self.last_action.is_some() || active { 0.0 } else { 1.0 };
            self.last_action = identity;
            self.transitions += 1;
        }
        self.transition = m::min(1.0, self.transition + dt / 0.11);
        let channel =
            |ch: &str, initial: Value| action_sample(key, if active { name } else { "" }, ch, progress, initial);
        let discrete = |ch: &str, initial: Value| channel(ch, initial).a;
        let num = |ch: &str, initial: f64| {
            let c = channel(ch, json!(initial));
            lerp(c.a.as_f64().unwrap(), c.b.as_f64().unwrap(), c.t)
        };
        let vector = |ch: &str, initial: Value| {
            let c = channel(ch, initial.clone());
            let a = if truth(&c.a) { &c.a } else { &initial };
            let b = if truth(&c.b) { &c.b } else { a };
            a.as_array()
                .unwrap()
                .iter()
                .zip(b.as_array().unwrap())
                .map(|(a, b)| lerp(a.as_f64().unwrap(), b.as_f64().unwrap(), c.t))
                .collect::<Vec<_>>()
        };
        if clip {
            self.offset = vector("w", json!([0, 0, 0, 0, 0, 0])).try_into().unwrap();
        } else {
            for x in &mut self.offset {
                *x *= m::exp(-dt * 28.0);
            }
        }
        let ads = n(s, "ads");
        let aimed_reload = if active && matches!(name, "speed" | "tactical" | "reload") {
            1.0 - 0.5 * (ads * ads * (3.0 - 2.0 * ads))
        } else {
            1.0
        };
        let g = weapon.group;
        model.graph[g].position =
            placement.position.add(Vector3::new(self.offset[0] * aimed_reload, self.offset[1], self.offset[2]));
        let q = placement.quaternion.multiply(quat(
            [self.offset[3] * aimed_reload, self.offset[4] * aimed_reload, self.offset[5] * aimed_reload],
            Order::YXZ,
        ));
        model.graph[g].set_quaternion(q);
        let locked = w.state["bolt"] == "locked" || w.state["bolt"] == "back";
        let charge = num("charge", 0.0);
        let mag_where = if active {
            discrete("mag", json!(if truth(&cs["mag"]) { "gun" } else { "none" }))
        } else {
            json!(if truth(&cs["mag"]) { "gun" } else { "none" })
        };
        let out = mag_where == "out";
        let mag_offset = if out {
            let v: [f64; 3] = vector("magOff", json!([0, -0.04, 0])).try_into().unwrap();
            self.mag_offset = Some(v);
            json!(v)
        } else {
            Value::Null
        };
        let round = truth(&discrete("round", json!(false)));
        self.held = HeldItems { group: mag_where == "L" || round, magazine: mag_where == "L", round };
        let gl_open = carrier.gl.as_ref().map_or(0.0, |glw| {
            let initial = if glw.state["bolt"] == "open" { 1.0 } else { 0.0 };
            if active && gl { num("glOpen", initial) } else { initial }
        });
        let barrel_off = if truth(&discrete("barrelOff", Value::Null)) {
            let v: [f64; 3] = vector("barrelOff", json!([0, 0, 0])).try_into().unwrap();
            self.barrel_offset = Some(v);
            json!(v)
        } else {
            Value::Null
        };
        let belt = discrete("belt", Value::Null);
        let belt_rounds = if cs["key"] == "M60" {
            if active && !belt.is_null() {
                if truth(&discrete("belt", json!(0))) { 12.0 } else { 0.0 }
            } else if truth(&cs["mag"]) {
                m::min(12.0, n(&cs["mag"], "rounds"))
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.state = json!({"charge":charge,"bolt":if motion.bolt_t>0.0||locked{1}else{0},"locked":w.state["bolt"]=="locked","dustCover":n(&w.state,"roundsFired")>0.0||charge>0.0||locked,
            "fa":num("fa",0.0),"selector":cs["mode"],"trigger":if truth(&r.state["_trig"]){1}else{0},"mag":if mag_where=="gun"||out{"in"}else{"none"},"magOffset":mag_offset,
            "glOpen":gl_open,"quad":carrier.gl.as_ref().map_or(0.0,|g|g.sight_elevation(None)),"quadUp":gl||ads<0.5,
            "cover":num("cover",0.0),"leaf":if cs["key"]=="M60"&&n(cs,"sight")>0.0{1}else{0},"leafSlide":if cs["key"]=="M60"{m::max(0.0,n(cs,"sight")-1.0)*0.0035}else{0.0},
            "bipod":if truth(&s["bipod"]){1}else{0},"handle":if ads>0.3{0}else{1},"heat":if truth(&cs["barrel"]){n(&cs["barrel"],"temp")}else{20.0},"barrelOff":barrel_off,"barrelVisible":discrete("barrelVis",json!(true))!=false,
            "beltRounds":belt_rounds,"time":motion.t,"beltSwing":0.3+n(s,"speed")*0.3});
        if cs["key"] == "M72A2" {
            let initial = if cs["law"] == "closed" { 0.0 } else { 1.0 };
            self.state["law"] = json!(if active { num("law", initial) } else { initial });
            self.state["lawSights"] = json!(if active { num("lawSights", initial) } else { initial });
            self.state["armed"] = json!(cs["law"] == "armed" || truth(&discrete("armed", json!(false))));
        }
        if cs["key"] == "M1911A1" {
            let reload = active && matches!(name, "speed" | "tactical");
            let initial = if cs["bolt"] == "locked" { 1.0 } else { 0.0 };
            self.state["slide"] = json!(if reload {
                initial
            } else if active {
                num("slide", initial)
            } else if motion.bolt_t > 0.0 {
                1.0
            } else {
                initial
            });
            self.state["hammer"] = json!(if truth(&cs["chamber"]) { 1 } else { 0 });
        }
        weapon.set_state(model, &self.state);
        model.graph.update_matrix_world(g, true);
        let def_l = if gl {
            "magGrip"
        } else if cls == "mg" && (truth(&s["bipod"]) || s["stance"] == "prone") {
            "stockTop"
        } else {
            "fore"
        };
        let def_r = if gl { "glTrigger" } else { "grip" };
        let has_release = act["keys"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|k| k[1] == "boltRelease" || k[1] == "slideRelease"));
        let reload = active && matches!(name, "speed" | "tactical");
        for i in 0..2 {
            let side = if i == 0 { "L" } else { "R" };
            let def = if i == 0 { def_l } else { def_r };
            let ch = channel(side, json!(def));
            let rot = channel(&format!("{side}r"), json!([0, 0, 0]));
            let socket = hand_socket(&weapon.key, side, def, weapon.part("glBarrel").is_some());
            hands[i].fit(
                model,
                surfaces,
                socket.map_or(if i == 0 { 0.024 } else { 0.017 }, |s| s.grip_r),
                socket.map_or(i == 1, |s| s.trigger),
                socket.map_or("wrap", |s| s.thumb),
            );
            hands[i].set_rail(model, 0.0);
            let mut spec = ch.a;
            let mut next = ch.b;
            if reload && !has_release {
                if spec == "boltCatch" || spec == "slideStop" {
                    spec = json!(def);
                }
                if next == "boltCatch" || next == "slideStop" {
                    next = json!(def);
                }
            }
            let target_spec = |spec: &Value| if spec == "grip" && i == 0 { json!(def_l) } else { spec.clone() };
            let (hp, hq) = target(model, weapon, cls, side, &target_spec(&spec));
            let (np, nq) = target(model, weapon, cls, side, &target_spec(&next));
            let travel = hp.distance_to(np);
            let mut hp = hp.lerp(np, ch.t);
            let mut hq = hq.slerp(nq, ch.t);
            let arc = 4.0 * ch.t * (1.0 - ch.t) * m::min(0.038, travel * 0.14);
            hp.x += if i == 0 { -1.0 } else { 1.0 } * arc;
            hp.z += arc * 0.35;
            let ra = vec(&rot.a);
            let rb = vec(&rot.b);
            hq = hq.multiply(quat(
                [lerp(ra.x, rb.x, rot.t), lerp(ra.y, rb.y, rot.t), lerp(ra.z, rb.z, rot.t)],
                Order::XYZ,
            ));
            if self.transition < 1.0 {
                hp = self.from_pos[i].lerp(hp, ease_pose(self.transition));
                // Source defect carried: _hq.slerpQuaternions(fromQ, _hq, t) aliases its
                // destination to qb. three first copy(qa) overwrites qb, then slerps qa to itself.
                hq = match self.profile {
                    ActionProfile::Source => self.from_q[i].slerp(self.from_q[i], ease_pose(self.transition)),
                    ActionProfile::NativeHandTransitions => self.from_q[i].slerp(hq, ease_pose(self.transition)),
                };
            }
            model.graph[arms[i].hand].position = hp;
            model.graph[arms[i].hand].set_quaternion(hq);
            let openness = |v: &Value| {
                if v.is_object() {
                    if mag_where == "L" && i == 0 { 0.12 } else { 0.5 }
                } else if matches!(v.as_str(), Some("boltCatch" | "slideStop" | "fa" | "cover")) {
                    0.5
                } else if matches!(v.as_str(), Some("charging" | "slideRear" | "barrelLatch")) {
                    0.22
                } else {
                    0.04
                }
            };
            let mut open = lerp(openness(&spec), openness(&next), ch.t);
            if !active && i == 0 {
                open += motion.idle * 0.18;
            }
            let trigger_hand = i == 1 && (spec == "grip" || spec == "glTrigger");
            let index = if trigger_hand
                && !active
                && truth(&w.state["trig"])
                && carrier.def()["modes"][n(cs, "mode") as usize] != "safe"
            {
                0.04
            } else if trigger_hand {
                0.82
            } else {
                open
            };
            hands[i].set_pose(model, open, index);
            model.graph[arms[i].hand].update_matrix();
            let wrist = hands[i].pose.wrist.apply_matrix4(&model.graph[arms[i].hand].matrix);
            solve_arm(model, &arms[i], wrist, false);
        }
    }
}
fn target(model: &Model, weapon: &WeaponParts, cls: &str, side: &str, spec: &Value) -> (Vector3, Quaternion) {
    if let Some(spec) = spec.as_str() {
        let anchor = if weapon.anchors.get(spec).is_some() { spec } else { "grip" };
        let mut p = weapon.anchor(anchor);
        let socket = hand_socket(&weapon.key, side, spec, weapon.part("glBarrel").is_some());
        if let Some(socket) = socket {
            p = p.add(Vector3::new(socket.offset[0], socket.offset[1], socket.offset[2]));
        }
        let g = &model.graph[weapon.group];
        p = p.apply_quaternion(g.quaternion()).add(g.position);
        let r = if cls == "pistol" && matches!(spec, "grip" | "fore") {
            [-0.3, 0.0, 0.0]
        } else if cls == "law" && matches!(spec, "grip" | "fore") {
            [std::f64::consts::FRAC_PI_2, 0.0, 0.0]
        } else {
            match spec {
                "grip" => [-0.3, 0.0, 0.0],
                "fore" | "fa" | "handle" | "rearCap" | "slideRear" => [std::f64::consts::FRAC_PI_2, 0.0, 0.0],
                "magwell" => [0.1, 0.0, 0.0],
                "boltCatch" | "barrelLatch" | "slideStop" => [0.0, 0.0, 0.3],
                "stockTop" => [std::f64::consts::FRAC_PI_2, 0.0, std::f64::consts::PI],
                "beltEntry" => [0.0, 0.0, 0.5],
                "glFore" | "glBreech" => [std::f64::consts::FRAC_PI_2, 0.0, std::f64::consts::FRAC_PI_2],
                "glTrigger" => [-0.2, 0.0, 0.0],
                _ => [0.0; 3],
            }
        };
        let q = socket.map_or_else(
            || quat([r[0], r[1], r[2] * if side == "L" { -1.0 } else { 1.0 }], Order::XYZ),
            |s| s.rotation,
        );
        (p, g.quaternion().multiply(q))
    } else {
        (vec(&spec["c"]), quat([0.4, 0.0, if side == "L" { -0.4 } else { 0.4 }], Order::XYZ))
    }
}
