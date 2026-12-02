//! marinesim.js: the real player rifleman, medical/rig and world-aware walker, without engine/device code.
pub use crate::richmarine::soldier_mods;
use crate::{
    ballistics as b,
    footsim::{Walker, WalkerWorld},
    invbridge::{self, InvBridge},
    inventory::{Inventory, ItemId},
    medical::Medical,
    rifleman::{RifleEnvironment, Rifleman},
    soldier::{Environment, MoveResult},
    weapons::ItemAllocator,
};
use ngc_core::{jsmath as m, rng::Mulberry32};
use serde_json::{Value, json};
pub const STEP: f64 = 1.0 / 120.0;
pub fn surface_map(s: &str) -> &str {
    match s {
        "road" => "concrete",
        "deck" => "metal",
        "hole" => "rock",
        "rock" | "grass" | "sand" | "mud" | "water" | "dirt" => s,
        _ => "grass",
    }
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
/// The existing ground protocol plus the source live-projectile host query. No raycast means no impact.
pub trait MarineWorld: WalkerWorld {
    fn raycast(&mut self, _a: [f64; 3], _z: [f64; 3], _p: &Value) -> Option<Value> {
        None
    }
}
#[derive(Clone, Debug)]
pub struct MarineSim {
    pub walker: Walker,
    pub rifleman: Rifleman,
    pub medical: Medical,
    pub bridge: InvBridge,
    pub state: Value,
    pub intent: Value,
    pub rest_probe: Value,
    pub options: Value,
    pub sharing: [bool; 2],
}
struct RifleEnv<'a> {
    world: &'a mut dyn MarineWorld,
    walker: &'a Value,
    atmos: b::Atmosphere,
    listener: Value,
    probe: &'a mut Value,
    rest_kind: &'a mut Option<Value>,
}
impl RifleEnv<'_> {
    fn hit(&mut self, x: f64, z: f64, r: f64, y0: f64, y1: f64) -> bool {
        *self.probe = json!({"x":x,"z":z,"r":r,"y0":y0,"y1":y1,"nx":0,"nz":0});
        self.world.collide(self.probe) > 0.0
    }
}
impl Environment for RifleEnv<'_> {
    fn ground_y(&mut self, x: f64, z: f64) -> Option<f64> {
        let y = n(self.walker, "y");
        let f = self.world.floor(x, z, y + 0.3, 0.75, None);
        Some(if f == f64::INFINITY || f < y - 3.0 { y } else { f })
    }
    fn surface(&mut self, _: f64, _: f64) -> String {
        if truth(&self.walker["swim"]) || n(self.walker, "wade") > 0.05 {
            "water".into()
        } else {
            surface_map(self.walker["surface"].as_str().unwrap_or("")).into()
        }
    }
    fn water_depth(&mut self, _: f64, _: f64) -> f64 {
        if truth(&self.walker["swim"]) { 2.0 } else { n(self.walker, "wade") * 1.3 }
    }
    fn on_stair(&mut self) -> bool {
        self.world.stair_at(n(self.walker, "x"), n(self.walker, "z"), n(self.walker, "y"))
    }
    fn move_by(&mut self, p: [f64; 3], _: f64, _: f64, _: f64, _: f64) -> Option<MoveResult> {
        Some(MoveResult { x: p[0], z: p[2], blocked_x: false, blocked_z: false })
    }
    fn rest_at(&mut self, e: [f64; 3], yaw: f64) -> bool {
        let [x, y, z] = e;
        let fx = -m::sin(yaw);
        let fz = -m::cos(yaw);
        for d in [0.45, 0.65] {
            let f = self.world.floor(x + fx * d, z + fz * d, y + 0.1, 0.6, None);
            if f != f64::INFINITY && f > y - 0.25 && f < y + 0.08 {
                *self.rest_kind = Some(json!("ledge"));
                return true;
            }
        }
        let rx = m::cos(yaw);
        let rz = -m::sin(yaw);
        let hx = x + fx * 0.5;
        let hz = z + fz * 0.5;
        if self.hit(hx, hz, 0.12, y - 0.3, y - 0.05) && !self.hit(hx, hz, 0.1, y + 0.03, y + 0.3) {
            *self.rest_kind = Some(json!("wall"));
            return true;
        }
        for s in [-1.0, 1.0] {
            if self.hit(hx + rx * 0.28 * s, hz + rz * 0.28 * s, 0.12, y - 0.08, y + 0.2)
                && !self.hit(x + fx * 0.25, z + fz * 0.25, 0.08, y - 0.05, y + 0.1)
            {
                *self.rest_kind = Some(json!(if s < 0.0 { "left" } else { "right" }));
                return true;
            }
        }
        *self.rest_kind = Some(Value::Null);
        false
    }
}
impl RifleEnvironment for RifleEnv<'_> {
    fn atmosphere(&self) -> b::Atmosphere {
        self.atmos.clone()
    }
    fn listener(&self) -> Option<Value> {
        Some(self.listener.clone())
    }
    fn dirt(&self) -> Option<f64> {
        Some(0.0)
    }
    fn raycast(&mut self, a: [f64; 3], z: [f64; 3], p: &Value) -> Option<Value> {
        self.world.raycast(a, z, p)
    }
}
struct WalkerEnv<'a>(&'a mut dyn MarineWorld);
impl WalkerWorld for WalkerEnv<'_> {
    fn floor(&mut self, x: f64, z: f64, y: f64, s: f64, t: Option<f64>) -> f64 {
        self.0.floor(x, z, y, s, t)
    }
    fn sample(&mut self, x: f64, z: f64, o: &mut Value) {
        self.0.sample(x, z, o)
    }
    fn collide(&mut self, o: &mut Value) -> f64 {
        self.0.collide(o)
    }
    fn ladder_at(&mut self, x: f64, z: f64, y: f64, r: f64) -> Option<Value> {
        self.0.ladder_at(x, z, y, r)
    }
    fn carry(&mut self, _: &mut Value) {}
    fn settle(&mut self, o: &mut Value, on: bool) {
        self.0.settle(o, on)
    }
    fn surface_speed(&self, s: &str) -> Option<f64> {
        self.0.surface_speed(s)
    }
    fn stair_at(&mut self, x: f64, z: f64, y: f64) -> bool {
        self.0.stair_at(x, z, y)
    }
}
impl MarineSim {
    pub fn new(o: &Value, inventory: &mut Inventory, root: Option<ItemId>, alloc: &mut ItemAllocator) -> Self {
        let seed = m::to_uint32(if truth(&o["seed"]) { n(o, "seed") } else { 1980.0 });
        let root = root.unwrap_or_else(|| {
            inventory.loadout(o["loadout"].as_str().filter(|s| !s.is_empty()).unwrap_or("rifleman"))
        });
        let mut bridge = InvBridge::new(root);
        let id = o.get("id").filter(|v| !v.is_null()).cloned().unwrap_or(json!("player"));
        let mut r = Rifleman::new(
            &json!({"kitKg":0,"id":id,"side":1,"swayScale":o["swayScale"].as_f64().unwrap_or(1.0),"deadzone":o["deadzone"].as_f64().unwrap_or(0.0)}),
            &InvBridge::loadout(),
            alloc,
            &mut bridge.access(inventory),
        );
        bridge.attach(&mut r, inventory, alloc);
        r.rng = Mulberry32::new(seed);
        let medical = Medical::new(
            &json!({"skill":o["skill"].as_str().filter(|s|!s.is_empty()).unwrap_or("rifleman"),"name":o["name"].as_str().filter(|s|!s.is_empty()).unwrap_or("MARINE")}),
            seed,
        );
        let a = b::atmosphere(27.0, 1013.25, 0.75, 0.0, [0.0; 3], b::G0);
        let mut out = Self {
            walker: Walker::default(),
            rifleman: r,
            medical,
            bridge,
            options: o.clone(),
            sharing: [false, false],
            intent: json!({"mx":0,"mz":0,"sprint":false,"walk":false,"stance":"stand","jump":false,"yaw":0,"pitch":0,"speedK":1,"vel":{"x":0,"z":0}}),
            rest_probe: json!({"x":0,"z":0,"r":0.1,"y0":0,"y1":0,"nx":0,"nz":0}),
            state: json!({"mods":{},"events":[],"medEvents":[],"dead":false,"cause":null,"atmos":{"T":a.t,"p":a.p,"rh":a.rh,"rho":a.rho,"c":a.c,"wind":a.wind,"g":a.g},"listener":{"x":0,"y":0,"z":0,"id":id},"medAcc":0,"t":0}),
        };
        soldier_mods(&out.medical, &mut out.state["mods"]);
        out
    }
    fn refresh_mods(&mut self) {
        soldier_mods(&self.medical, &mut self.state["mods"]);
        self.publish_mods();
    }
    fn publish_mods(&mut self) {
        if self.sharing[0] {
            self.rifleman.state["mods"] = self.state["mods"].clone();
        }
        if self.sharing[1] {
            self.rifleman.soldier.state["mods"] = self.state["mods"].clone();
        }
        for w in &mut self.rifleman.slots {
            let update = |state: &mut Value| {
                if let Some(ctx) = state["act"].get_mut("ctx") {
                    if ctx.get("mods").is_some() {
                        ctx["mods"] = self.state["mods"].clone();
                    }
                }
            };
            update(&mut w.state);
            if let Some(g) = &mut w.gl {
                update(&mut g.state);
            }
        }
    }
    pub fn reseed(&mut self, seed: u32) {
        self.rifleman.rng = Mulberry32::new(seed);
    }
    /// The source W.place wrapper: use this instead of calling the embedded bare walker directly.
    pub fn place_walker(&mut self, x: f64, y: f64, z: f64, yaw: f64) {
        self.walker.place(x, y, z, yaw);
        self.rifleman.soldier.place(x, y, z, yaw, "stand");
        self.walker.state["stance"] = json!("stand");
        self.walker.state["pitch"] = json!(0);
        self.sync_pos();
    }
    pub fn place(&mut self, x: f64, y: f64, z: f64, yaw: f64, stance: &str) {
        self.place_walker(x, y, z, yaw);
        if stance != "stand" {
            self.rifleman.soldier.place(x, y, z, yaw, stance);
            self.walker.state["stance"] = json!(stance);
        }
        self.sync_pos();
    }
    pub fn sync_pos(&mut self) {
        let w = &self.walker.state;
        let s = &mut self.rifleman.soldier.state;
        for k in ["x", "y", "z"] {
            let d = n(w, k) - n(&s["pos"], k);
            s["pos"][k] = w[k].clone();
            s["eye"][k] = json!(n(&s["eye"], k) + d);
        }
    }
    fn propagate_carry(&mut self) {
        if truth(&self.walker.state["carried"]) {
            let dyaw = n(&self.walker.state["carried"], "dyaw");
            let s = &mut self.rifleman.soldier.state;
            for k in ["yaw", "wYaw", "aimYaw", "camYaw"] {
                s[k] = json!(n(s, k) + dyaw);
            }
        }
        self.sync_pos();
    }
    pub fn after_war(&mut self, world: &mut dyn MarineWorld) -> Option<Value> {
        if !truth(&self.walker.state["plat"]) {
            return None;
        }
        world.carry(&mut self.walker.state);
        let c = self.walker.state["carried"].clone();
        self.propagate_carry();
        let on = truth(&self.walker.state["onGround"]) || truth(&self.walker.state["ladder"]);
        world.settle(&mut self.walker.state, on);
        Some(c)
    }
    /// Source may disable sprint/fire/ADS on the caller's first input object. Later substeps use their own copy.
    pub fn step(
        &mut self,
        dt: f64,
        input: &mut Value,
        world: &mut dyn MarineWorld,
        inv: &mut Inventory,
        alloc: &mut ItemAllocator,
    ) -> Value {
        self.state["events"] = json!([]);
        self.state["medEvents"] = json!([]);
        world.carry(&mut self.walker.state);
        self.state["carried"] = self.walker.state["carried"].clone();
        self.propagate_carry();
        let mut left = m::min(dt, 0.25);
        let mut first = true;
        while left > 1e-6 {
            let h = m::min(STEP, left);
            left -= h;
            if first {
                self.sub(h, input, world, inv, alloc);
            } else {
                let mut again = input.clone();
                again["look"] = json!([0, 0]);
                again["actions"] = json!([]);
                again["stance"] = Value::Null;
                again["jump"] = json!(false);
                again["bipod"] = json!(false);
                self.sub(h, &mut again, world, inv, alloc);
            }
            first = false;
        }
        let on = truth(&self.walker.state["onGround"]) || truth(&self.walker.state["ladder"]);
        world.settle(&mut self.walker.state, on);
        self.state["t"] = json!(n(&self.state, "t") + dt);
        self.state["events"].clone()
    }
    fn sub(
        &mut self,
        h: f64,
        input: &mut Value,
        world: &mut dyn MarineWorld,
        inv: &mut Inventory,
        alloc: &mut ItemAllocator,
    ) {
        self.state["medAcc"] = json!(n(&self.state, "medAcc") + h);
        if n(&self.state, "medAcc") >= 0.1 {
            let acc = n(&self.state, "medAcc");
            let ctx = json!({"exertion":self.rifleman.soldier.exertion(),"moving":n(&self.rifleman.soldier.state,"speed")>0.3});
            let ev = self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.update_with_inventory(acc, &ctx, inv));
            self.state["medAcc"] = json!(0);
            self.state["medEvents"].as_array_mut().unwrap().extend(ev.as_array().unwrap().iter().cloned());
            self.refresh_mods();
        }
        if self.medical.state["dead"] == true && self.state["dead"] != true {
            self.state["dead"] = json!(true);
            self.state["cause"] = self.medical.state["cause"].clone();
        }
        let med = &self.state["mods"]["med"];
        if truth(med) && !truth(&med["sprint"]) {
            input["sprint"] = json!(false);
        }
        if truth(med) && med["weaponUse"] == "none" {
            input["fire"] = json!(false);
        }
        if truth(&self.walker.state["ladder"]) || truth(&self.walker.state["swim"]) {
            input["fire"] = json!(false);
            input["ads"] = json!(false);
        }
        for k in ["x", "y", "z"] {
            self.state["listener"][k] = self.rifleman.soldier.state["eye"][k].clone();
        }
        self.state["mods"]["vCap"] =
            if truth(&self.state["burden"]) { self.state["burden"]["v"].clone() } else { Value::Null };
        self.publish_mods();
        let a = &self.state["atmos"];
        let atmos = b::Atmosphere {
            t: n(a, "T"),
            p: n(a, "p"),
            rh: n(a, "rh"),
            rho: n(a, "rho"),
            c: n(a, "c"),
            wind: std::array::from_fn(|i| a["wind"][i].as_f64().unwrap()),
            g: n(a, "g"),
        };
        let mut rest = self.state.get("restKind").cloned();
        let mut env = RifleEnv {
            world,
            walker: &self.walker.state,
            atmos,
            listener: self.state["listener"].clone(),
            probe: &mut self.rest_probe,
            rest_kind: &mut rest,
        };
        let ev = self.rifleman.step(h, input, &mut env, &self.state["mods"], &mut self.bridge.access(inv));
        self.sharing = [true, true];
        if let Some(rest) = rest {
            self.state["restKind"] = rest;
        }
        let mut jumped = false;
        for e in ev.as_array().unwrap() {
            self.state["events"].as_array_mut().unwrap().push(e.clone());
            if e["e"] == "body" && e["ev"]["e"] == "jump" {
                jumped = true;
            }
        }
        let s = &mut self.rifleman.soldier.state;
        let st = if n(s, "stanceT") < 1.0 { s["stanceTo"].clone() } else { s["stance"].clone() };
        let mov = input.get("move").filter(|v| truth(v)).cloned().unwrap_or(json!([0, 0]));
        self.intent["mx"] = mov[0].clone();
        self.intent["mz"] = mov[1].clone();
        self.intent["stance"] = st;
        self.intent["jump"] = json!(jumped);
        self.intent["yaw"] = s["yaw"].clone();
        self.intent["vel"]["x"] = s["vel"]["x"].clone();
        self.intent["vel"]["z"] = s["vel"]["z"].clone();
        self.intent["dive"] = json!(truth(&input["dive"]));
        if truth(&self.state["burden"]) {
            let vl = m::hypot2(n(&s["vel"], "x"), n(&s["vel"], "z"));
            let cap = n(&self.state["burden"], "v");
            if vl > cap {
                let k = cap / vl;
                for axis in ["x", "z"] {
                    s["vel"][axis] = json!(n(&s["vel"], axis) * k);
                    self.intent["vel"][axis] = s["vel"][axis].clone();
                }
            }
            if vl > 0.1 {
                s["reserve"] = json!(m::max(
                    0.0,
                    n(s, "reserve")
                        - (n(&self.state["burden"], "drain") - 1.0) * 0.09 * h * m::min(1.0, vl / m::max(0.3, cap))
                ));
            }
        }
        self.walker.state["yaw"] = s["yaw"].clone();
        self.walker.state["pitch"] = s["pitch"].clone();
        let eye: [f64; 3] = std::array::from_fn(|i| {
            let k = ["x", "y", "z"][i];
            n(&s["eye"], k) - n(&s["pos"], k)
        });
        let ev = self.walker.step(h, &self.intent, &mut WalkerEnv(world));
        for e in ev {
            self.state["events"].as_array_mut().unwrap().push(json!({"e":"walker","ev":e}));
            let v = n(&e, "v");
            if e["e"] == "land" && v > 6.0 {
                self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.fall(v, false));
            } else if e["e"] == "fall" && truth(&e["water"]) {
                self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.fall(v * 0.6, false));
            }
        }
        let w = &self.walker.state;
        let s = &mut self.rifleman.soldier.state;
        for (i, k) in ["x", "y", "z"].iter().enumerate() {
            s["pos"][k] = w[k].clone();
            s["eye"][k] = json!(n(w, k) + eye[i]);
        }
        if truth(&w["ladder"]) {
            s["vel"]["x"] = json!(0);
            s["vel"]["z"] = json!(0);
            s["lower"] = json!(1);
        } else if truth(&w["onGround"]) || truth(&w["swim"]) {
            s["vel"]["x"] = w["vx"].clone();
            s["vel"]["z"] = w["vz"].clone();
        }
        s["onGround"] = json!(truth(&w["onGround"]) || truth(&w["ladder"]) || truth(&w["swim"]));
        self.bridge.sync(&mut self.rifleman, inv, alloc);
    }
    pub fn hit(&mut self, h: &mut Value, inv: &mut Inventory) -> Value {
        if self.medical.state["dead"] == true {
            return Value::Null;
        }
        if h["dir"].is_array() {
            h["victimYaw"] = self.rifleman.soldier.state["yaw"].clone();
        } else if truth(&h["dir"]) && h["dir"].get("x").is_some() && truth(&h["world"]) {
            h["dir"] = json!([h["dir"]["x"], h["dir"]["y"], h["dir"]["z"]]);
            h["victimYaw"] = self.rifleman.soldier.state["yaw"].clone();
        }
        let root = self.bridge.root;
        let r = self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.hit_with_inventory(h, inv, root));
        self.refresh_mods();
        if self.medical.state["dead"] == true && self.state["dead"] != true {
            self.state["dead"] = json!(true);
            self.state["cause"] = self.medical.state["cause"].clone();
        }
        r
    }
    pub fn resupply(&mut self, inv: &mut Inventory, alloc: &mut ItemAllocator) -> Value {
        let got = invbridge::resupply(inv, self.bridge.root);
        self.bridge.sync(&mut self.rifleman, inv, alloc);
        json!(got)
    }
    pub fn reset(&mut self, inv: &mut Inventory, alloc: &mut ItemAllocator) {
        let root = self.bridge.root;
        let fresh = inv.loadout(self.options["loadout"].as_str().filter(|s| !s.is_empty()).unwrap_or("rifleman"));
        inv.items[root] = inv.items[fresh].clone();
        for item in &mut inv.items {
            if let Some(p) = &mut item.parent {
                if p.container == fresh {
                    p.container = root;
                }
            }
        }
        self.bridge.attach(&mut self.rifleman, inv, alloc);
        self.medical.restore();
        self.state["dead"] = json!(false);
        self.state["cause"] = Value::Null;
        let s = &mut self.rifleman.soldier.state;
        s["reserve"] = s["maod"].clone();
        s["fatigue"] = json!(0);
        s["hr"] = s["hrRest"].clone();
        self.rifleman.projectiles.clear();
        self.rifleman.state["swap"] = Value::Null;
        self.rifleman.state["glMode"] = json!(false);
        self.refresh_mods();
    }
}
