//! foot.js craft plumbing and pure rules. Presentation slots and the real Marine controller are explicit host interfaces.
use crate::footsim::{Walker, soldier_parameters};
use ngc_core::{
    jsmath as m,
    jsutil::{js_num_str, to_fixed_num},
    three::{Euler, Matrix4, Order, Quaternion, Vector3},
};
use serde_json::{Value, json};
use std::sync::OnceLock;
pub const HP_PER_WAR_UNIT: f64 = 300.0;
pub fn body_parts() -> &'static Value {
    static V: OnceLock<Value> = OnceLock::new();
    V.get_or_init(||json!([{"id":"head","name":"HEAD","hp":35,"vital":true},{"id":"thorax","name":"THORAX","hp":85,"vital":true},{"id":"stomach","name":"STOMACH","hp":70,"vital":true},{"id":"armL","name":"LEFT ARM","hp":60},{"id":"armR","name":"RIGHT ARM","hp":60},{"id":"legL","name":"LEFT LEG","hp":65},{"id":"legR","name":"RIGHT LEG","hp":65}]))
}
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
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn xyz(v: Vector3) -> Value {
    json!({"x":v.x,"y":v.y,"z":v.z})
}
pub fn hit_zone(at: Option<Vector3>, p: Vector3, yaw: f64, stance: &str, tall: f64) -> Option<&'static str> {
    let at = at?;
    let fx = -m::sin(yaw);
    let fz = -m::cos(yaw);
    let rx = m::cos(yaw);
    let rz = -m::sin(yaw);
    let dx = at.x - p.x;
    let dz = at.z - p.z;
    let lat = dx * rx + dz * rz;
    let fwd = dx * fx + dz * fz;
    if stance == "prone" {
        return Some(if fwd > 0.75 {
            "head"
        } else if fwd > 0.25 {
            if lat.abs() > 0.22 { if lat > 0.0 { "armR" } else { "armL" } } else { "thorax" }
        } else if fwd > -0.1 {
            "stomach"
        } else if lat > 0.0 {
            "legR"
        } else {
            "legL"
        });
    }
    let hy = (at.y - p.y) / tall;
    Some(if hy > 0.84 {
        "head"
    } else if hy < 0.5 {
        if lat > 0.0 { "legR" } else { "legL" }
    } else if lat.abs() > 0.21 {
        if lat > 0.0 { "armR" } else { "armL" }
    } else if hy > 0.66 {
        "thorax"
    } else {
        "stomach"
    })
}
/// The source output calls, in order. Returning null from an absent/void hit sound preserves its ?? boom fallback.
pub trait FootServices {
    fn key_down(&mut self, codes: &[&str]) -> bool;
    fn effect(&mut self, name: &str, args: Value) -> Value;
    fn say(&mut self, text: &str, seconds: f64);
    fn on_death(&mut self, why: &str);
    fn invulnerable(&self) -> bool {
        false
    }
}
/// Add camera obstruction and craft-door metadata to the already qualified ground interface.
pub trait FootWorld: crate::marinesim::MarineWorld {
    fn clear_view(&mut self, eye: Vector3, position: &mut Vector3);
    fn nearest_door(&mut self, x: f64, y: f64, z: f64, r: f64) -> Option<Value>;
    fn platform_info(&self, handle: &Value) -> Value {
        handle.clone()
    }
}
#[derive(Clone, Debug)]
pub struct Camera {
    pub position: Vector3,
    pub quaternion: Quaternion,
}
impl Default for Camera {
    fn default() -> Self {
        Self { position: Vector3::new(0.0, 0.0, 0.0), quaternion: Quaternion::IDENTITY }
    }
}
/// Optional default slots: the methods correspond directly to foot.js's soldier/weapon/medical/inventory slots.
pub trait FootSlots {
    fn walker(&self) -> &Walker;
    fn walker_mut(&mut self) -> &mut Walker;
    fn weapon_key(&mut self, _code: &str, _services: &mut dyn FootServices) -> bool {
        false
    }
    fn inventory_key(&mut self, _code: &str, _services: &mut dyn FootServices) -> bool {
        false
    }
    fn medical_key(&mut self, _code: &str, _services: &mut dyn FootServices) -> bool {
        false
    }
    fn has_inventory(&self) -> bool {
        false
    }
    fn inventory_toggle(&mut self) {}
    fn inventory_reset(&mut self) {}
    fn inventory_update(&mut self, _dt: f64, _craft: &Value) {}
    fn has_weapon(&self) -> bool {
        false
    }
    fn weapon_reset(&mut self) {}
    fn weapon_update(&mut self, _dt: f64, _a: &Value, _services: &mut dyn FootServices) -> bool {
        false
    }
    fn weapon_hud(&self) -> String {
        String::new()
    }
    fn medical_reset(&mut self) {}
    fn medical_speed_k(&self) -> Option<f64> {
        None
    }
    fn medical_hit(&mut self, _h: &mut Value) -> Option<Value> {
        None
    }
    fn medical_hud(&self) -> String {
        String::new()
    }
    fn exit(&mut self) {}
    fn render(&mut self, _dt: f64, _s: &Value, _visible: bool, _fp: bool, _camera: &Camera) {}
}
/// The real marine.js controller's source contract. It owns its Walker (usually MarineSim.walker) and presentation slots.
/// Device/render/UI implementation belongs to the program; the craft forwards these calls in the source order.
pub trait FootMarine {
    fn walker(&self) -> &Walker;
    fn walker_mut(&mut self) -> &mut Walker;
    fn place(&mut self, x: f64, y: f64, z: f64, yaw: f64);
    fn spawned(&mut self, fresh: bool);
    fn exit(&mut self);
    fn key(&mut self, code: &str, event: &Value) -> bool;
    fn look_by(&mut self, dx: f64, dy: f64);
    fn update(&mut self, dt: f64, input: &mut Value, world: &mut dyn FootWorld, services: &mut dyn FootServices);
    fn after_war(&mut self, world: &mut dyn FootWorld) -> Option<Value>;
    fn is_dead(&self) -> bool;
    fn cause(&self) -> String;
    fn mark_dead(&mut self, why: &str);
    fn on_death(&mut self);
    fn hurt(&mut self, amount: f64, why: &str, at: Option<Vector3>, dir: Option<Vector3>, kind: &Value);
    fn detect(&self) -> f64;
    fn first_person(&self) -> bool;
    fn fov(&self, base: f64) -> f64;
    fn camera(&mut self, cam: &mut Camera, dt: f64, world: &mut dyn FootWorld);
    fn render(&mut self, dt: f64, time: f64, fp: bool, visible: bool);
    fn overlay(&mut self) {}
    fn hud(&mut self) -> Value;
    fn ui_open(&self) -> bool;
}
pub enum FootActor<'a> {
    Slots(&'a mut dyn FootSlots),
    Marine(&'a mut dyn FootMarine),
}
impl FootActor<'_> {
    pub fn walker(&self) -> &Walker {
        match self {
            Self::Slots(s) => s.walker(),
            Self::Marine(s) => s.walker(),
        }
    }
    pub fn walker_mut(&mut self) -> &mut Walker {
        match self {
            Self::Slots(s) => s.walker_mut(),
            Self::Marine(s) => s.walker_mut(),
        }
    }
    fn place(&mut self, x: f64, y: f64, z: f64, yaw: f64) {
        match self {
            Self::Slots(s) => s.walker_mut().place(x, y, z, yaw),
            Self::Marine(s) => s.place(x, y, z, yaw),
        }
    }
}
const AIR_KEYS: [&str; 16] = [
    "KeyH", "KeyI", "KeyO", "KeyU", "KeyL", "KeyN", "KeyG", "KeyB", "KeyX", "KeyF", "KeyR", "KeyQ", "KeyE", "Home",
    "PageUp", "PageDown",
];
#[derive(Clone, Debug)]
pub struct FootCraft {
    pub state: Value,
    pub intent: Value,
    pub jump_was: bool,
    pub fire_was: bool,
    pub bob: f64,
}
impl Default for FootCraft {
    fn default() -> Self {
        Self {
            state: json!({"id":"foot","label":"ON FOOT","kind":"foot","seats":[{"id":"self","label":"ON FOOT"}],"exists":false,"alive":true,"view":"first","stance":"stand","deadT":0,"firedT":9,"platVel":{"x":0,"z":0},"lastWhy":""}),
            intent: json!({"mx":0,"mz":0,"sprint":false,"stance":"stand","jump":false,"walk":false,"speedK":1}),
            jump_was: false,
            fire_was: false,
            bob: 0.0,
        }
    }
}
impl FootCraft {
    pub fn present(&self) -> bool {
        truth(&self.state["exists"])
    }
    pub fn enter(&self) -> bool {
        self.present()
    }
    pub fn frame(&self, actor: &FootActor<'_>) -> Value {
        let w = &actor.walker().state;
        json!({"x":w["x"],"y":w["y"],"z":w["z"],"yaw":w["yaw"]})
    }
    pub fn spawn_at(
        &mut self,
        spots: &[Value],
        force: bool,
        fresh: bool,
        actor: &mut FootActor<'_>,
        world: &mut dyn FootWorld,
    ) -> bool {
        let mut ok = None;
        for s in spots {
            let f = world.floor(n(s, "x"), n(s, "z"), n(s, "y") + 0.4, 0.9, None);
            if f == f64::INFINITY || f < n(s, "y") - 3.0 {
                continue;
            }
            let mut o = json!({"x":s["x"],"z":s["z"],"r":soldier_parameters()["R"],"y0":f+0.25,"y1":f+1.8});
            let hit = world.collide(&mut o);
            if hit != 0.0 && !hit.is_nan() && m::hypot2(n(&o, "x") - n(s, "x"), n(&o, "z") - n(s, "z")) > 0.6 {
                continue;
            }
            ok = Some(
                json!({"x":o["x"],"y":m::max(f,n(s,"y")-3.0),"z":o["z"],"yaw":s.get("yaw").cloned().unwrap_or(Value::Null)}),
            );
            break;
        }
        if ok.is_none() && force {
            ok = spots.first().cloned();
        }
        let Some(ok) = ok else {
            return false;
        };
        actor.place(n(&ok, "x"), n(&ok, "y"), n(&ok, "z"), n(&ok, "yaw"));
        let w = &mut actor.walker_mut().state;
        w["pitch"] = json!(0);
        w["stance"] = json!("stand");
        w["eye"] = soldier_parameters()["EYE"]["stand"].clone();
        w["stamina"] = json!(m::max(w["stamina"].as_f64().unwrap_or(1.0), 0.5));
        world.settle(w, true);
        self.state["exists"] = json!(true);
        self.state["alive"] = json!(true);
        self.state["deadT"] = json!(0);
        self.state["stance"] = json!("stand");
        match actor {
            FootActor::Slots(s) => {
                if fresh {
                    s.medical_reset();
                    s.weapon_reset();
                    s.inventory_reset();
                }
            }
            FootActor::Marine(m) => m.spawned(fresh),
        }
        true
    }
    pub fn exit(&mut self, actor: &mut FootActor<'_>) {
        self.state["exists"] = json!(false);
        match actor {
            FootActor::Slots(s) => s.exit(),
            FootActor::Marine(m) => m.exit(),
        }
    }
    pub fn can_exit(&self) -> &'static str {
        "ON FOOT  -  STAND BY A DOOR AND PRESS Y TO GET IN"
    }
    pub fn key(
        &mut self,
        code: &str,
        event: &Value,
        actor: &mut FootActor<'_>,
        services: &mut dyn FootServices,
    ) -> bool {
        let alive = truth(&self.state["alive"]);
        if let FootActor::Marine(m) = actor {
            return alive && (m.key(code, event) || AIR_KEYS.contains(&code));
        }
        if !alive {
            return false;
        }
        match code {
            "KeyC" => {
                self.state["stance"] = json!(if self.state["stance"] == "crouch" { "stand" } else { "crouch" });
                return true;
            }
            "KeyZ" => {
                self.state["stance"] = json!(if self.state["stance"] == "prone" { "stand" } else { "prone" });
                return true;
            }
            "KeyV" => {
                self.state["view"] = json!(if self.state["view"] == "first" { "third" } else { "first" });
                services.say(if self.state["view"] == "first" { "FIRST PERSON" } else { "THIRD PERSON" }, 1.0);
                return true;
            }
            _ => {}
        }
        let FootActor::Slots(s) = actor else { unreachable!() };
        if s.weapon_key(code, services) || s.inventory_key(code, services) || s.medical_key(code, services) {
            return true;
        }
        if code == "KeyI" {
            if s.has_inventory() {
                s.inventory_toggle();
            } else {
                services.say("NO KIT YET  -  THE INVENTORY COMES WITH THE MEDINV MODULE", 1.6);
            }
            return true;
        }
        AIR_KEYS.contains(&code)
    }
    pub fn look_by(&mut self, dx: f64, dy: f64, actor: &mut FootActor<'_>) {
        if !truth(&self.state["alive"]) {
            return;
        }
        if let FootActor::Marine(m) = actor {
            m.look_by(dx, dy);
            return;
        }
        let w = &mut actor.walker_mut().state;
        w["yaw"] = json!(n(w, "yaw") - dx * 0.0022);
        w["pitch"] = json!(clamp(n(w, "pitch") - dy * 0.0022, -1.45, 1.45));
    }
    pub fn kill(&mut self, why: &str, actor: &mut FootActor<'_>, services: &mut dyn FootServices) {
        if !truth(&self.state["alive"]) {
            return;
        }
        self.state["alive"] = json!(false);
        self.state["deadT"] = json!(3);
        self.state["lastWhy"] = json!(why);
        self.state["view"] = json!("third");
        services.say(&format!("KILLED  -  {why}"), 2.5);
        services.effect("sfx.boom", json!([0.2]));
        if let FootActor::Marine(m) = actor {
            if !m.is_dead() {
                m.mark_dead(why);
            }
            if self.present() {
                m.on_death();
            }
        }
        services.on_death(why);
    }
    fn hurt_parts(
        &mut self,
        parts: &[&str],
        hp: f64,
        why: &str,
        kind: &str,
        actor: &mut FootActor<'_>,
        services: &mut dyn FootServices,
    ) {
        if !truth(&self.state["alive"]) || hp <= 0.0 {
            return;
        }
        for p in parts {
            let FootActor::Slots(s) = actor else { unreachable!() };
            let r = s.medical_hit(&mut json!({"part":p,"amount":hp/parts.len()as f64,"why":why,"kind":kind}));
            if r.is_some_and(|r| truth(&r["dead"])) {
                self.kill(why, actor, services);
                return;
            }
        }
        if services.effect("sfx.hit", json!([])).is_null() {
            services.effect("sfx.boom", json!([0.15]));
        }
    }
    pub fn hurt(
        &mut self,
        amount: f64,
        why: &str,
        at: Option<Vector3>,
        dir: Option<Vector3>,
        kind: &Value,
        actor: &mut FootActor<'_>,
        services: &mut dyn FootServices,
    ) {
        if !truth(&self.state["alive"]) || services.invulnerable() {
            return;
        }
        if let FootActor::Marine(m) = actor {
            m.hurt(amount, why, at, dir, kind);
            if m.is_dead() {
                let why = m.cause();
                self.kill(&why, actor, services);
            }
            return;
        }
        let w = &actor.walker().state;
        let p = Vector3::new(n(w, "x"), n(w, "y"), n(w, "z"));
        let part = hit_zone(at, p, n(w, "yaw"), w["stance"].as_str().unwrap(), n(w, "tall"));
        let hp = amount * HP_PER_WAR_UNIT;
        if let Some(part) = part {
            self.hurt_parts(&[part], hp, why, "bullet", actor, services);
            if truth(&self.state["alive"]) {
                let name = body_parts().as_array().unwrap().iter().find(|p| p["id"] == part).unwrap()["name"]
                    .as_str()
                    .unwrap();
                services.say(&format!("{why}  -  {name}"), 1.4);
            }
        } else {
            self.hurt_parts(
                &["head", "thorax", "stomach", "armL", "armR", "legL", "legR"],
                hp * 1.2,
                why,
                "blast",
                actor,
                services,
            );
        }
    }
    pub fn update(
        &mut self,
        dt: f64,
        input: &mut Value,
        actor: &mut FootActor<'_>,
        world: &mut dyn FootWorld,
        services: &mut dyn FootServices,
    ) {
        if let FootActor::Marine(m) = actor {
            self.state["_dt"] = json!(dt);
            if !truth(&self.state["alive"]) {
                self.state["deadT"] = json!(n(&self.state, "deadT") - dt);
            }
            m.update(dt, input, world, services);
            if !truth(&m.walker().state["plat"]) {
                self.state["platVel"]["x"] = json!(0);
                self.state["platVel"]["z"] = json!(0);
            }
            if truth(&self.state["alive"]) && m.is_dead() {
                let why = m.cause();
                self.kill(&why, actor, services);
            }
            return;
        }
        if !truth(&self.state["alive"]) {
            self.state["deadT"] = json!(n(&self.state, "deadT") - dt);
            let w = &mut actor.walker_mut().state;
            w["vx"] = json!(n(w, "vx") * 0.9);
            w["vz"] = json!(n(w, "vz") * 0.9);
            return;
        }
        let pad = input.get("pad").filter(|v| truth(v) && !truth(&input["keyboardOnly"]));
        let mut mx = f64::from(services.key_down(&["KeyD"])) - f64::from(services.key_down(&["KeyA"]));
        let mut mz =
            f64::from(services.key_down(&["KeyW", "ArrowUp"])) - f64::from(services.key_down(&["KeyS", "ArrowDown"]));
        let turn = f64::from(services.key_down(&["ArrowRight"])) - f64::from(services.key_down(&["ArrowLeft"]));
        let tilt = f64::from(services.key_down(&["PageUp"])) - f64::from(services.key_down(&["PageDown"]));
        {
            let w = &mut actor.walker_mut().state;
            w["yaw"] = json!(n(w, "yaw") - turn * 2.2 * dt);
            w["pitch"] = json!(clamp(n(w, "pitch") + tilt * 1.4 * dt, -1.45, 1.45));
        }
        let mut walk = false;
        let mut jump = services.key_down(&["Space"]);
        let mut fire = truth(&input["fire"]);
        let mut sprint = services.key_down(&["ShiftLeft", "ShiftRight"]);
        if let Some(pad) = pad {
            let ax = |i: usize| {
                let v = pad["axes"][i].as_f64().unwrap_or(0.0);
                if v.abs() < 0.15 { 0.0 } else { v }
            };
            if ax(0) != 0.0 || ax(1) != 0.0 {
                mx = ax(0);
                mz = -ax(1);
                walk = m::hypot2(mx, mz) < 0.6;
            }
            let w = &mut actor.walker_mut().state;
            w["yaw"] = json!(n(w, "yaw") - ax(2) * 2.6 * dt);
            w["pitch"] = json!(clamp(n(w, "pitch") - ax(3) * 1.8 * dt, -1.45, 1.45));
            let b = |i: usize| pad["buttons"][i]["pressed"] == true;
            if b(0) {
                jump = true;
            }
            if b(7) {
                fire = true;
            }
            if b(10) {
                sprint = true;
            }
            if b(1) && !truth(&self.state["_padB"]) {
                self.state["stance"] = json!(if self.state["stance"] == "crouch" { "stand" } else { "crouch" });
            }
            if let Some(button) = pad["buttons"].get(1) {
                self.state["_padB"] = if button.is_null() { Value::Null } else { button["pressed"].clone() };
            } else {
                self.state.as_object_mut().unwrap().remove("_padB");
            }
        }
        let FootActor::Slots(slots) = actor else { unreachable!() };
        let w = &slots.walker().state;
        self.intent["mx"] = json!(mx);
        self.intent["mz"] = json!(mz);
        self.intent["sprint"] = json!(sprint);
        self.intent["walk"] = json!(walk);
        self.intent["stance"] = self.state["stance"].clone();
        self.intent["jump"] = json!(jump && !self.jump_was);
        self.intent["yaw"] = w["yaw"].clone();
        self.intent["pitch"] = w["pitch"].clone();
        self.intent["speedK"] = json!(slots.medical_speed_k().unwrap_or(1.0));
        self.jump_was = jump;
        if self.intent["jump"] == true && self.state["stance"] != "stand" {
            self.state["stance"] = json!("stand");
            self.intent["stance"] = json!("stand");
            self.intent["jump"] = json!(false);
        }
        self.state["_dt"] = json!(dt);
        let ev = slots.walker_mut().step(dt, &self.intent, world);
        let w = &slots.walker().state;
        if w["stance"] == "stand" && self.state["stance"] != "stand" && (truth(&w["swim"]) || truth(&w["ladder"])) {
            self.state["stance"] = json!("stand");
        }
        if !truth(&w["plat"]) {
            self.state["platVel"]["x"] = json!(0);
            self.state["platVel"]["z"] = json!(0);
        }
        for e in ev {
            match e["e"].as_str() {
                Some("fall") => {
                    let water = truth(&e["water"]);
                    let hp = (n(&e, "v") - n(soldier_parameters(), "FALL_HURT"))
                        * if n(&e, "v") > n(soldier_parameters(), "FALL_KILL") { 30.0 } else { 9.0 };
                    self.hurt_parts(
                        if water { &["thorax", "stomach"] } else { &["legL", "legR"] },
                        hp,
                        if water { "HIT THE WATER" } else { "FELL" },
                        "fall",
                        actor,
                        services,
                    );
                }
                Some("splash") => {
                    let w = &actor.walker().state;
                    services.effect("fx.water.add",json!([{"x":w["x"],"y":0.1,"z":w["z"],"size":1.2,"grow":5,"a":0.6,"life":1.2,"tile":1,"pow":1.5}]));
                    services.effect("sfx.thump", json!([0.25]));
                }
                Some("land") if n(&e, "v") > 3.0 => {
                    services.effect("sfx.thump", json!([m::min(0.5, n(&e, "v") * 0.04)]));
                }
                Some("ladder") => {
                    services.say(&format!("{}  -  W / S TO CLIMB", e["name"].as_str().unwrap_or("")), 1.4)
                }
                _ => {}
            }
        }
        let FootActor::Slots(slots) = actor else { unreachable!() };
        let w = &slots.walker().state;
        if truth(&w["onGround"]) && n(w, "stride") - n(&self.state, "_lastStep") > 0.75 {
            self.state["_lastStep"] = w["stride"].clone();
            if w["surface"] == "deck" {
                services.effect("sfx.blip", json!([160, 120, 0.04, "square", 0.012]));
            } else {
                services.effect(
                    "sfx.noiseBurst",
                    json!([500, 160, 0.06, if truth(&w["sprinting"]) { 0.05 } else { 0.03 }]),
                );
            }
        }
        let eye = Vector3::new(n(w, "x"), n(w, "y") + n(w, "eye"), n(w, "z"));
        let cp = m::cos(n(w, "pitch"));
        let dir = Vector3::new(-m::sin(n(w, "yaw")) * cp, m::sin(n(w, "pitch")), -m::cos(n(w, "yaw")) * cp);
        let vel = Vector3::new(
            n(w, "vx") + n(&self.state["platVel"], "x"),
            n(w, "vy"),
            n(w, "vz") + n(&self.state["platVel"], "z"),
        );
        let stance = w["stance"].clone();
        let fired = !truth(&w["swim"])
            && !truth(&w["ladder"])
            && !truth(&w["sprinting"])
            && slots.has_weapon()
            && slots.weapon_update(
                dt,
                &json!({"fire":fire,"eye":xyz(eye),"dir":xyz(dir),"vel":xyz(vel),"stance":stance}),
                services,
            );
        if fired {
            self.state["firedT"] = json!(0);
        }
        self.state["firedT"] = json!(n(&self.state, "firedT") + dt);
        self.state["_fired"] = json!(fired);
        self.fire_was = fire;
        slots.inventory_update(dt, &self.state);
    }
    pub fn after_war(&mut self, actor: &mut FootActor<'_>, world: &mut dyn FootWorld) {
        if !truth(&actor.walker().state["plat"]) {
            return;
        }
        let is_marine = matches!(actor, FootActor::Marine(_));
        let c = match actor {
            FootActor::Marine(m) => m.after_war(world),
            FootActor::Slots(s) => {
                world.carry(&mut s.walker_mut().state);
                Some(s.walker().state["carried"].clone())
            }
        };
        let dt = if truth(&self.state["_dt"]) { n(&self.state, "_dt") } else { 0.016 };
        if let Some(c) = c.filter(truth) {
            self.state["platVel"]["x"] = json!(n(&c, "dx") / dt);
            self.state["platVel"]["z"] = json!(n(&c, "dz") / dt);
            actor.walker_mut().state["deckV"] = self.state["platVel"].clone();
        }
        if !is_marine {
            let w = &mut actor.walker_mut().state;
            let on = truth(&w["onGround"]) || truth(&w["ladder"]);
            world.settle(w, on);
        }
    }
    pub fn player_alive(&self) -> bool {
        truth(&self.state["alive"]) && self.present()
    }
    pub fn landed(&self, actor: &FootActor<'_>) -> bool {
        truth(&actor.walker().state["onGround"]) && !truth(&actor.walker().state["swim"])
    }
    pub fn hit_radius(&self, actor: &FootActor<'_>) -> f64 {
        match actor.walker().state["stance"].as_str() {
            Some("crouch") => 0.4,
            Some("prone") => 0.35,
            _ => 0.45,
        }
    }
    pub fn detect(&self, actor: &FootActor<'_>) -> f64 {
        if let FootActor::Marine(m) = actor {
            return clamp(m.detect(), 0.1, 1.0);
        }
        let w = &actor.walker().state;
        let base = match w["stance"].as_str() {
            Some("stand") => 0.45,
            Some("crouch") => 0.32,
            Some("prone") => 0.18,
            _ => f64::NAN,
        };
        clamp(
            base + if truth(&w["sprinting"]) { 0.12 } else { 0.0 }
                + if n(&self.state, "firedT") < 3.0 { 0.25 } else { 0.0 },
            0.1,
            1.0,
        )
    }
    pub fn avatar(&self, actor: &FootActor<'_>) -> Value {
        let w = &actor.walker().state;
        let ch = if w["stance"] == "prone" { 0.25 } else { n(w, "tall") * 0.58 };
        json!({"pos":{"x":w["x"],"y":n(w,"y")+ch,"z":w["z"]},"vel":{"x":n(w,"vx")+n(&self.state["platVel"],"x"),"y":w["vy"],"z":n(w,"vz")+n(&self.state["platVel"],"z")},"facing":{"x":-m::sin(n(w,"yaw")),"y":-m::cos(n(w,"yaw"))}})
    }
    pub fn first_person(&self, actor: &FootActor<'_>) -> bool {
        match actor {
            FootActor::Marine(m) => truth(&self.state["alive"]) && m.first_person(),
            FootActor::Slots(_) => self.state["view"] == "first" && truth(&self.state["alive"]),
        }
    }
    pub fn fov(&self, base: f64, actor: &FootActor<'_>) -> f64 {
        match actor {
            FootActor::Marine(m) => m.fov(base),
            FootActor::Slots(_) => base,
        }
    }
    pub fn camera(&mut self, cam: &mut Camera, dt: f64, actor: &mut FootActor<'_>, world: &mut dyn FootWorld) {
        if let FootActor::Marine(m) = actor {
            m.camera(cam, dt, world);
            return;
        }
        let w = &actor.walker().state;
        let sp = m::hypot2(n(w, "vx"), n(w, "vz"));
        self.bob += (if truth(&w["onGround"]) && sp > 0.3 { 1.0 } else { -1.0 }) * dt * 3.0;
        self.bob = clamp(self.bob, 0.0, 1.0);
        let ph = n(w, "stride") / 1.5 * std::f64::consts::PI * 2.0;
        let amp = self.bob * clamp(sp / 3.0, 0.0, 1.6) * if w["stance"] == "stand" { 1.0 } else { 0.5 };
        let yaw = n(w, "yaw");
        let pitch = n(w, "pitch");
        if self.first_person(actor) {
            cam.position = Vector3::new(n(w, "x"), n(w, "y") + n(w, "eye") + m::sin(ph).abs() * 0.035 * amp, n(w, "z"));
            cam.position.x += m::cos(yaw) * m::sin(ph) * 0.015 * amp;
            cam.position.z -= m::sin(yaw) * m::sin(ph) * 0.015 * amp;
            cam.quaternion = Quaternion::from_euler(Euler::new(pitch, yaw, m::sin(ph) * 0.004 * amp, Order::YXZ));
        } else {
            let alive = truth(&self.state["alive"]);
            let back = if alive { 3.2 } else { 5.0 };
            let fx = -m::sin(yaw);
            let fz = -m::cos(yaw);
            let cp = m::cos(pitch);
            let sp2 = m::sin(pitch);
            let ex = n(w, "x");
            let ey = n(w, "y") + if alive { n(w, "eye") } else { 0.4 };
            let ez = n(w, "z");
            cam.position = Vector3::new(
                ex - fx * cp * back + m::cos(yaw) * 0.55,
                ey - sp2 * back + 0.35 + if alive { 0.0 } else { 3.0 },
                ez - fz * cp * back - m::sin(yaw) * 0.55,
            );
            world.clear_view(Vector3::new(ex, ey, ez), &mut cam.position);
            let gy = world.floor(cam.position.x, cam.position.z, cam.position.y, 50.0, None);
            if gy != f64::INFINITY && cam.position.y < gy + 0.4 {
                cam.position.y = gy + 0.4;
            }
            cam.quaternion = if alive {
                Quaternion::from_euler(Euler::new(pitch, yaw, 0.0, Order::YXZ))
            } else {
                Quaternion::from_rotation_matrix(&Matrix4::IDENTITY.look_at(
                    cam.position,
                    Vector3::new(ex, ey, ez),
                    Vector3::new(0.0, 1.0, 0.0),
                ))
            };
        }
    }
    pub fn render(
        &mut self,
        dt: f64,
        time: f64,
        fp: bool,
        actor: &mut FootActor<'_>,
        world: &mut dyn FootWorld,
        camera: &Camera,
    ) -> Value {
        let w = &actor.walker().state;
        let vis = self.present();
        let mut s = self.state.get("_anim").cloned().unwrap_or(json!({}));
        s["speed"] = json!(m::hypot2(n(w, "vx"), n(w, "vz")));
        for k in ["stride", "stance", "eye", "swim", "pitch", "onGround", "sprinting"] {
            s[k] = w[k].clone();
        }
        s["ladder"] = json!(truth(&w["ladder"]));
        s["dead"] = json!(!truth(&self.state["alive"]));
        if let Some(fired) = self.state.get("_fired") {
            s["fired"] = fired.clone();
        } else {
            s.as_object_mut().unwrap().remove("fired");
        }
        self.state["_anim"] = s.clone();
        if let FootActor::Slots(slots) = actor {
            slots.render(dt, &self.state["_anim"], vis, fp, camera);
        }
        let w = &actor.walker().state;
        let shadow = vis && !truth(&w["swim"]);
        let shadow_pos = if shadow {
            let g = world.floor(n(w, "x"), n(w, "z"), n(w, "y") + 0.1, 0.5, None);
            Some(json!({"x":w["x"],"y":if g==f64::INFINITY{n(w,"y")+0.04}else{g+0.04},"z":w["z"]}))
        } else {
            None
        };
        if let FootActor::Marine(m) = actor {
            m.render(dt, time, fp && truth(&self.state["alive"]), vis);
        }
        json!({"shadowVisible":shadow,"shadowPosition":shadow_pos,"bodyVisible":matches!(actor,FootActor::Slots(_))&&vis&&!fp,"viewVisible":matches!(actor,FootActor::Slots(_))&&vis&&fp})
    }
    pub fn overlay(&self, actor: &mut FootActor<'_>) {
        if self.present() {
            if let FootActor::Marine(m) = actor {
                m.overlay();
            }
        }
    }
    pub fn hud(&self, actor: &mut FootActor<'_>, world: &mut dyn FootWorld) -> Value {
        if let FootActor::Marine(m) = actor {
            let mut h = m.hud();
            let w = &m.walker().state;
            if truth(&self.state["alive"]) && !m.ui_open() {
                if let Some(near) = world.nearest_door(n(w, "x"), n(w, "y") + 1.0, n(w, "z"), 2.6) {
                    h["hint"] = json!(door_hint(&near));
                    h["tip"] = json!(false);
                }
            }
            return h;
        }
        let FootActor::Slots(slots) = actor else { unreachable!() };
        let w = &slots.walker().state;
        let near = if truth(&self.state["alive"]) {
            world.nearest_door(n(w, "x"), n(w, "y") + 1.0, n(w, "z"), 2.6)
        } else {
            None
        };
        let st = if truth(&w["swim"]) {
            "SWIMMING"
        } else if truth(&w["ladder"]) {
            "ON A LADDER"
        } else if w["stance"] == "prone" {
            "PRONE"
        } else if w["stance"] == "crouch" {
            "CROUCHED"
        } else if truth(&w["sprinting"]) {
            "SPRINTING"
        } else {
            "STANDING"
        };
        let deck = if truth(&w["plat"]) {
            let p = world.platform_info(&w["plat"]);
            format!(
                "{} ",
                if p["type"] == "carrier" {
                    if p["side"] == 1 { "ALBATROSS".into() } else { "KRAKEN".into() }
                } else {
                    p["type"].as_str().unwrap_or("").to_uppercase()
                }
            )
        } else {
            String::new()
        };
        let speed = to_fixed_num(m::hypot2(n(w, "vx"), n(w, "vz")) * 3.6, 1);
        let line = format!(
            "ON FOOT  ·  {st}  ·  {speed:.1} km/h  ·  {deck}{}  ·  {}",
            w["surface"].as_str().unwrap_or("").to_uppercase(),
            slots.medical_hud()
        );
        let mut tip = false;
        let hint = if !truth(&self.state["alive"]) {
            self.state["lastWhy"].as_str().unwrap_or("").into()
        } else if let Some(near) = near {
            door_hint(&near)
        } else if truth(&w["ladder"]) {
            format!("{}  -  W / S TO CLIMB, SPACE TO LET GO", w["ladder"]["name"].as_str().unwrap_or(""))
        } else if truth(&w["swim"]) {
            "SWIMMING  -  MAKE FOR A BEACH OR THE ALBATROSS STERN LADDER".into()
        } else {
            tip = true;
            if truth(&w["winded"]) {
                "OUT OF BREATH".into()
            } else {
                "WASD WALK  ·  CLICK: MOUSE LOOK  ·  SHIFT SPRINT  ·  C / Z CROUCH / PRONE  ·  V VIEW".into()
            }
        };
        let weapon = slots.weapon_hud();
        json!({"line":line,"hint":hint,"tip":tip,"weap":if weapon.is_empty(){"UNARMED".into()}else{weapon},"fuel":n(w,"stamina")*100.0,"fuelLabel":"STAMINA"})
    }
}
fn door_hint(v: &Value) -> String {
    format!("Y: GET IN THE {}  ({})", v["label"].as_str().unwrap_or(""), v["seatName"].as_str().unwrap_or(""))
}
#[derive(Clone, Debug)]
pub struct DefaultWeapon {
    pub state: Value,
}
impl Default for DefaultWeapon {
    fn default() -> Self {
        Self { state: json!({"name":"M16A1 (PLACEHOLDER)","mag":20,"mags":6,"cd":0,"reload":0,"held":false}) }
    }
}
impl DefaultWeapon {
    pub fn reset(&mut self) {
        self.state["mag"] = json!(20);
        self.state["mags"] = json!(6);
        self.state["reload"] = json!(0);
    }
    pub fn key(&mut self, code: &str, s: &mut dyn FootServices) -> bool {
        if code == "KeyR"
            && n(&self.state, "mag") < 20.0
            && n(&self.state, "mags") > 0.0
            && n(&self.state, "reload") <= 0.0
        {
            self.state["reload"] = json!(2.4);
            s.say("RELOADING", 1.0);
            true
        } else {
            false
        }
    }
    pub fn update(&mut self, dt: f64, a: &Value, s: &mut dyn FootServices) -> bool {
        self.state["cd"] = json!(n(&self.state, "cd") - dt);
        if n(&self.state, "reload") > 0.0 {
            self.state["reload"] = json!(n(&self.state, "reload") - dt);
            if n(&self.state, "reload") <= 0.0 {
                self.state["mags"] = json!(n(&self.state, "mags") - 1.0);
                self.state["mag"] = json!(20);
            }
            self.state["held"] = a["fire"].clone();
            return false;
        }
        let pull = truth(&a["fire"]) && !truth(&self.state["held"]);
        self.state["held"] = a["fire"].clone();
        if !pull || n(&self.state, "cd") > 0.0 {
            return false;
        }
        if n(&self.state, "mag") <= 0.0 {
            s.effect("sfx.blip", json!([200, 180, 0.03, "square", 0.04]));
            if n(&self.state, "mags") > 0.0 {
                self.state["reload"] = json!(2.4);
                s.say("RELOADING", 1.0);
            } else {
                s.say("OUT OF AMMUNITION", 1.2);
            }
            return false;
        }
        self.state["mag"] = json!(n(&self.state, "mag") - 1.0);
        self.state["cd"] = json!(0.12);
        s.effect("sfx.shot", json!([]));
        let e = &a["eye"];
        let d = &a["dir"];
        let p = json!({"x":n(e,"x")+n(d,"x")*0.9,"y":n(e,"y")-0.08+n(d,"y")*0.9,"z":n(e,"z")+n(d,"z")*0.9});
        let v = &a["vel"];
        s.effect(
            "war.fireBullet",
            json!([p,{"x":n(d,"x")*120.0+n(v,"x"),"y":n(d,"y")*120.0+n(v,"y"),"z":n(d,"z")*120.0+n(v,"z")} ]),
        );
        s.effect("fx.flash", json!([p["x"], p["y"], p["z"], 0.06]));
        true
    }
    pub fn hud(&self) -> String {
        let name = self.state["name"].as_str().unwrap();
        if n(&self.state, "reload") > 0.0 {
            format!("{name}  RELOADING")
        } else {
            format!(
                "{name}  {}/20  ·  {} MAGS  ·  R RELOAD",
                js_num_str(n(&self.state, "mag")),
                js_num_str(n(&self.state, "mags"))
            )
        }
    }
}
#[derive(Clone, Debug)]
pub struct DefaultMedical {
    pub hp: Value,
}
impl Default for DefaultMedical {
    fn default() -> Self {
        let mut m = Self { hp: json!({}) };
        m.reset();
        m
    }
}
impl DefaultMedical {
    pub fn reset(&mut self) {
        for p in body_parts().as_array().unwrap() {
            self.hp[p["id"].as_str().unwrap()] = p["hp"].clone();
        }
    }
    pub fn hit(&mut self, h: &mut Value) -> Value {
        let mut part = h["part"].as_str().unwrap().to_owned();
        let def = body_parts().as_array().unwrap().iter().find(|p| p["id"] == part).unwrap();
        if n(&self.hp, &part) <= 0.0 && !truth(&def["vital"]) {
            part = "thorax".into();
            h["amount"] = json!(n(h, "amount") * 0.7);
        }
        self.hp[&part] = json!(m::max(0.0, n(&self.hp, &part) - n(h, "amount")));
        let dead = body_parts()
            .as_array()
            .unwrap()
            .iter()
            .any(|p| truth(&p["vital"]) && n(&self.hp, p["id"].as_str().unwrap()) <= 0.0);
        json!({"dead":dead,"part":part})
    }
    pub fn speed_k(&self) -> f64 {
        if n(&self.hp, "legL") <= 0.0 || n(&self.hp, "legR") <= 0.0 { 0.6 } else { 1.0 }
    }
    pub fn total(&self) -> f64 {
        let parts = body_parts().as_array().unwrap();
        parts.iter().fold(0.0, |s, p| s + n(&self.hp, p["id"].as_str().unwrap()))
            / parts.iter().fold(0.0, |s, p| s + n(p, "hp"))
    }
    pub fn hud(&self) -> String {
        let hurt = body_parts()
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| n(&self.hp, p["id"].as_str().unwrap()) < n(p, "hp"))
            .map(|p| {
                format!(
                    "{} {}",
                    p["name"].as_str().unwrap(),
                    js_num_str(m::round(n(&self.hp, p["id"].as_str().unwrap())))
                )
            })
            .collect::<Vec<_>>();
        format!(
            "HEALTH {}%{}",
            js_num_str(m::round(self.total() * 100.0)),
            if hurt.is_empty() { String::new() } else { format!("  ·  {}", hurt.join("  ")) }
        )
    }
}
#[derive(Clone, Debug, Default)]
pub struct DefaultFootSlots {
    pub walker: Walker,
    pub weapon: DefaultWeapon,
    pub medical: DefaultMedical,
}
impl FootSlots for DefaultFootSlots {
    fn walker(&self) -> &Walker {
        &self.walker
    }
    fn walker_mut(&mut self) -> &mut Walker {
        &mut self.walker
    }
    fn has_weapon(&self) -> bool {
        true
    }
    fn weapon_reset(&mut self) {
        self.weapon.reset();
    }
    fn weapon_key(&mut self, c: &str, s: &mut dyn FootServices) -> bool {
        self.weapon.key(c, s)
    }
    fn weapon_update(&mut self, dt: f64, a: &Value, s: &mut dyn FootServices) -> bool {
        self.weapon.update(dt, a, s)
    }
    fn weapon_hud(&self) -> String {
        self.weapon.hud()
    }
    fn medical_reset(&mut self) {
        self.medical.reset();
    }
    fn medical_speed_k(&self) -> Option<f64> {
        Some(self.medical.speed_k())
    }
    fn medical_hit(&mut self, h: &mut Value) -> Option<Value> {
        Some(self.medical.hit(h))
    }
    fn medical_hud(&self) -> String {
        self.medical.hud()
    }
}

/// marine.js's actual real-Marine camera, including retained heartbeat phase and breathCam read-back.
#[derive(Clone, Debug)]
pub struct MarineCamera {
    pub state: Value,
}
impl Default for MarineCamera {
    fn default() -> Self {
        Self { state: json!({}) }
    }
}
impl MarineCamera {
    pub fn step(
        &mut self,
        cam: &mut Camera,
        dt: f64,
        body: &crate::soldier::Soldier,
        walker: &Walker,
        view: &str,
        dead: bool,
        world: &mut dyn FootWorld,
    ) {
        let s = &body.state;
        let w = &walker.state;
        if view == "first" && !dead {
            let k = 1.0 - 0.75 * n(s, "ads");
            let br = m::sin(n(s, "breathPhase"));
            let dp = n(s, "breathDepth");
            let blown = clamp(1.0 - body.stamina_frac() / 0.35, 0.0, 1.0);
            let ex = body.exertion();
            let hr = n(s, "hr");
            let hb = if hr > 120.0 {
                let phase = ((if truth(&self.state["hbPh"]) { n(&self.state, "hbPh") } else { 0.0 })
                    + dt * hr / 60.0 * std::f64::consts::PI * 2.0)
                    % (std::f64::consts::PI * 2.0);
                self.state["hbPh"] = json!(phase);
                m::pow(m::max(0.0, m::sin(phase)), 12.0) * clamp((hr - 120.0) / 60.0, 0.0, 1.0)
            } else {
                0.0
            };
            let dy = br * dp * (0.006 + 0.012 * ex) * k - blown * 0.02 * (0.5 - 0.5 * br) * k;
            let dpitch = br * dp * (0.0025 + 0.006 * ex) * k - blown * 0.012 * (0.5 - 0.5 * br) * k - hb * 0.0025;
            let droll = m::sin(n(s, "breathPhase") * 0.5) * blown * 0.006 * k;
            cam.position = Vector3::new(n(&s["eye"], "x"), n(&s["eye"], "y") + dy, n(&s["eye"], "z"));
            cam.quaternion = Quaternion::from_euler(Euler::new(
                n(s, "camPitch") + dpitch,
                n(s, "camYaw"),
                n(s, "camRoll") + droll,
                Order::YXZ,
            ));
            self.state["breathCam"] = json!({"dy":dy,"dpitch":dpitch,"droll":droll,"hb":hb});
            return;
        }
        let back = if dead { 4.5 } else { 2.6 };
        let side = if dead { 0.0 } else { 0.6 };
        let yaw = n(s, "camYaw");
        let pitch = if dead { -0.9 } else { n(s, "camPitch") };
        let ex = n(&s["pos"], "x");
        let ey = if dead { n(w, "y") + 0.5 } else { n(&s["eye"], "y") + 0.35 };
        let ez = n(&s["pos"], "z");
        cam.position = Vector3::new(
            ex + m::sin(yaw) * m::cos(pitch) * back + m::cos(yaw) * side,
            ey - m::sin(pitch) * back + if dead { 0.0 } else { 0.15 },
            ez + m::cos(yaw) * m::cos(pitch) * back - m::sin(yaw) * side,
        );
        world.clear_view(Vector3::new(ex, ey, ez), &mut cam.position);
        let gy = world.floor(cam.position.x, cam.position.z, cam.position.y, 50.0, None);
        if gy != f64::INFINITY && cam.position.y < gy + 0.3 {
            cam.position.y = gy + 0.3;
        }
        cam.quaternion = if dead {
            Quaternion::from_rotation_matrix(&Matrix4::IDENTITY.look_at(
                cam.position,
                Vector3::new(ex, n(w, "y") + 0.2, ez),
                Vector3::new(0.0, 1.0, 0.0),
            ))
        } else {
            Quaternion::from_euler(Euler::new(pitch - 0.1, yaw, 0.0, Order::YXZ))
        };
    }
}
mod input;
pub use input::{MarineInput, MarineInputHost, MarineInputView, ReloadTimer};
#[path = "foot/default_actions.rs"]
mod default_actions;
pub use default_actions::{MarineActionDefault, MarineDefaultControl, MarineInputTrigger, MarineShift};
