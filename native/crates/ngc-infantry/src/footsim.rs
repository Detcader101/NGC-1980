//! footsim.js: the source kinematic walker. World collision, ladders and moving platforms remain host callbacks.
use ngc_core::jsmath as m;
use serde_json::{Value, json};
use std::sync::OnceLock;
pub fn soldier_parameters() -> &'static Value {
    static P: OnceLock<Value> = OnceLock::new();
    P.get_or_init(|| serde_json::from_str(include_str!("footsim.data.json")).unwrap())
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
/// The original ground protocol. `state` carries opaque stable platform handles plus its local/carried/deckV data.
pub trait WalkerWorld {
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64, tall: Option<f64>) -> f64;
    fn sample(&mut self, x: f64, z: f64, out: &mut Value);
    fn collide(&mut self, probe: &mut Value) -> f64;
    fn ladder_at(&mut self, x: f64, z: f64, y: f64, r: f64) -> Option<Value>;
    fn carry(&mut self, state: &mut Value);
    fn settle(&mut self, state: &mut Value, on_ground: bool);
    fn surface_speed(&self, _surface: &str) -> Option<f64> {
        None
    }
    fn stair_at(&mut self, _x: f64, _z: f64, _y: f64) -> bool {
        false
    }
}
#[derive(Clone, Debug)]
pub struct Walker {
    pub state: Value,
    pub parameters: Value,
    pub sample: Value,
    pub collision: Value,
}
impl Default for Walker {
    fn default() -> Self {
        Self::new(soldier_parameters())
    }
}
impl Walker {
    pub fn new(p: &Value) -> Self {
        Self {
            state: json!({"x":0,"y":0,"z":0,"vx":0,"vy":0,"vz":0,"yaw":0,"pitch":0,"stance":"stand","eye":p["EYE"]["stand"],"tall":p["TALL"]["stand"],"onGround":true,"swim":false,"wade":0,"ladder":null,"sprinting":false,"stamina":1,"winded":false,"surface":"grass","plat":null,"loc":null,"carried":null,"stride":0,"airT":0,"peakVy":0,"events":[],"breath":if truth(&p["BREATH_S"]){n(p,"BREATH_S")}else{45.0},"gasp":false}),
            parameters: p.clone(),
            sample: json!({}),
            collision: json!({"x":0,"z":0,"r":p["R"],"y0":0,"y1":0,"nx":0,"nz":0}),
        }
    }
    pub fn place(&mut self, x: f64, y: f64, z: f64, yaw: f64) {
        for (k, v) in [("x", x), ("y", y), ("z", z), ("yaw", yaw), ("vx", 0.0), ("vy", 0.0), ("vz", 0.0), ("airT", 0.0)]
        {
            self.set(k, v);
        }
        self.state["onGround"] = json!(true);
        self.state["swim"] = json!(false);
        for k in ["ladder", "plat", "loc"] {
            self.state[k] = Value::Null;
        }
    }
    fn get(&self, k: &str) -> f64 {
        n(&self.state, k)
    }
    fn set(&mut self, k: &str, v: f64) {
        self.state[k] = json!(v);
    }
    fn ev(&mut self, e: &str, extra: Value) {
        let mut v = json!({"e":e});
        for (k, val) in extra.as_object().into_iter().flatten() {
            v[k] = val.clone();
        }
        self.state["events"].as_array_mut().unwrap().push(v);
    }
    fn speed_for(&self, input: &Value) -> f64 {
        let p = &self.parameters;
        let speed = &p["SPEED"];
        if truth(&self.state["swim"]) {
            return n(speed, "swim");
        }
        if self.state["stance"] == "prone" {
            return n(speed, "prone");
        }
        if self.state["stance"] == "crouch" {
            return n(speed, "crouch");
        }
        let run = if truth(&input["walk"]) { n(speed, "walk") } else { n(speed, "run") };
        (if truth(&self.state["sprinting"]) { n(speed, "sprint") } else { run })
            * input["speedK"].as_f64().unwrap_or(1.0)
    }
    fn grade(&self, dx: f64, dz: f64, world: &mut dyn WalkerWorld, d: f64) -> f64 {
        let l = m::hypot2(dx, dz) / d;
        if l < 1e-6 {
            return 0.0;
        }
        let g = world.floor(
            self.get("x") + dx / l,
            self.get("z") + dz / l,
            self.get("y") + 0.8,
            n(&self.parameters, "STEP") + 0.8,
            Some(self.get("tall")),
        );
        if g == f64::INFINITY { 0.0 } else { g - self.get("y") }
    }
    fn try_move(&mut self, nx: f64, nz: f64, world: &mut dyn WalkerWorld) -> bool {
        let p = &self.parameters;
        if nx == self.get("x") && nz == self.get("z") {
            return false;
        }
        let f = world.floor(nx, nz, self.get("y"), n(p, "STEP"), Some(self.get("tall")));
        if f == f64::INFINITY {
            return false;
        }
        if (truth(&self.state["onGround"]) || self.get("wade") > 0.0) && f > self.get("y") + n(p, "STEP") {
            return false;
        }
        if !truth(&self.state["onGround"]) && !truth(&self.state["swim"]) && f > self.get("y") + 0.05 {
            return false;
        }
        if truth(&self.state["swim"]) && f > self.get("y") + n(p, "STEP") + 0.3 {
            return false;
        }
        if truth(&self.state["onGround"])
            && f > self.get("y") + 1e-4
            && self.grade(nx - self.get("x"), nz - self.get("z"), world, 1.0) > n(p, "SLOPE_TAN")
        {
            return false;
        }
        self.set("x", nx);
        self.set("z", nz);
        true
    }
    pub fn step(&mut self, dt: f64, input: &Value, world: &mut dyn WalkerWorld) -> Vec<Value> {
        self.state["events"] = json!([]);
        world.carry(&mut self.state);
        let count = m::max(1.0, (dt / 0.02).ceil());
        let h = dt / count;
        let mut k = 0.0;
        while k < count {
            self.sub(h, input, world, k == 0.0);
            k += 1.0;
        }
        let had = truth(&self.state["plat"]);
        let c = self.state["carried"].clone();
        let on = truth(&self.state["onGround"]) || truth(&self.state["ladder"]);
        world.settle(&mut self.state, on);
        if had && !truth(&self.state["plat"]) && dt > 0.0 {
            if truth(&self.state["deckV"]) {
                self.set("vx", self.get("vx") + n(&self.state["deckV"], "x"));
                self.set("vz", self.get("vz") + n(&self.state["deckV"], "z"));
            } else if truth(&c) {
                self.set("vx", self.get("vx") + n(&c, "dx") / dt);
                self.set("vz", self.get("vz") + n(&c, "dz") / dt);
            }
        }
        if !truth(&self.state["plat"]) {
            self.state["deckV"] = Value::Null;
        }
        self.state["events"].as_array().unwrap().clone()
    }
    fn sub(&mut self, h: f64, input: &Value, world: &mut dyn WalkerWorld, first: bool) {
        let p = self.parameters.clone();
        let mut want = input["stance"].as_str().filter(|s| !s.is_empty()).unwrap_or("stand");
        if truth(&self.state["swim"]) || truth(&self.state["ladder"]) {
            want = "stand";
        }
        if self.state["stance"] != want && first {
            self.state["stance"] = json!(want);
            self.ev("stance", json!({"stance":want}));
        }
        let stance = self.state["stance"].as_str().unwrap();
        let tk = h / n(&p["STANCE_T"], stance);
        let eye = self.get("eye") + m::max(-tk * 1.4, m::min(tk * 1.4, n(&p["EYE"], stance) - self.get("eye")));
        let tall = p["TALL"][stance].clone();
        self.set("eye", eye);
        self.state["tall"] = tall;
        let sprint = truth(&input["sprint"])
            && self.state["stance"] == "stand"
            && !truth(&self.state["swim"])
            && !truth(&self.state["winded"])
            && n(input, "mz") > 0.3
            && truth(&self.state["onGround"]);
        self.state["sprinting"] = json!(sprint);
        self.set(
            "stamina",
            clamp(
                self.get("stamina") + if sprint { -h / n(&p, "STAMINA_S") } else { h / n(&p, "STAMINA_REST_S") },
                0.0,
                1.0,
            ),
        );
        if self.get("stamina") < 0.05 {
            self.state["winded"] = json!(true);
        } else if self.get("stamina") > 0.3 {
            self.state["winded"] = json!(false);
        }
        if truth(&self.state["ladder"]) {
            let Some(l) = world.ladder_at(self.get("x"), self.get("z"), self.get("y"), 0.9) else {
                self.state["ladder"] = Value::Null;
                self.state["onGround"] = json!(false);
                return;
            };
            self.state["ladder"] = l.clone();
            let dir = if n(input, "mz") > 0.2 {
                1.0
            } else if n(input, "mz") < -0.2 {
                -1.0
            } else {
                0.0
            };
            self.set("vx", 0.0);
            self.set("vz", 0.0);
            self.set("vy", dir * n(&p["SPEED"], "ladder"));
            self.set("y", self.get("y") + self.get("vy") * h);
            self.set("x", self.get("x") + (n(&l, "x") - n(&l, "fx") * 0.42 - self.get("x")) * m::min(1.0, 10.0 * h));
            self.set("z", self.get("z") + (n(&l, "z") - n(&l, "fz") * 0.42 - self.get("z")) * m::min(1.0, 10.0 * h));
            if dir != 0.0 && (self.get("y") / 0.3).floor() != ((self.get("y") - self.get("vy") * h) / 0.3).floor() {
                self.ev("rung", json!({}));
            }
            if self.get("y") >= n(&l, "y1") - 0.05 {
                self.set("x", n(&l, "tx"));
                self.set("z", n(&l, "tz"));
                self.set("y", n(&l, "y1"));
                self.set("vy", 0.0);
                self.state["ladder"] = Value::Null;
                self.state["onGround"] = json!(true);
                self.ev("ladderTop", json!({}));
            } else if self.get("y") <= n(&l, "y0") && dir < 0.0 {
                self.state["ladder"] = Value::Null;
                self.state["onGround"] = json!(false);
            } else if truth(&input["jump"]) {
                self.state["ladder"] = Value::Null;
                self.state["onGround"] = json!(false);
                self.set("vx", -n(&l, "fx") * 1.5);
                self.set("vz", -n(&l, "fz") * 1.5);
            }
            return;
        }
        world.sample(self.get("x"), self.get("z"), &mut self.sample);
        self.state["surface"] = self.sample["surface"].clone();
        let seabed = if self.sample["surface"] == "water" || n(&self.sample, "water") > 0.0 {
            n(&self.sample, "h")
        } else {
            f64::NEG_INFINITY
        };
        let depth = if seabed > f64::NEG_INFINITY { -seabed } else { 0.0 };
        let was = truth(&self.state["swim"]);
        let swim = depth > n(&p, "SWIM_D") && self.get("y") < 0.3;
        self.state["swim"] = json!(swim);
        if swim && !was && self.get("vy") < -1.0 {
            let v = -self.get("vy");
            self.set("vy", self.get("vy") * 0.25);
            self.state["onGround"] = json!(false);
            self.ev("splash", json!({"v":v}));
            if v > n(&p, "WATER_HURT") {
                self.ev("fall", json!({"v":v*0.6,"water":true}));
            }
        }
        self.set(
            "wade",
            if !swim && depth > 0.0 && self.get("y") < 0.05 { m::min(1.0, depth / n(&p, "SWIM_D")) } else { 0.0 },
        );
        let mx = n(input, "mx");
        let mz = n(input, "mz");
        let ml = m::hypot2(mx, mz);
        let k = if ml > 1.0 { 1.0 / ml } else { 1.0 };
        let fx = -m::sin(self.get("yaw"));
        let fz = -m::cos(self.get("yaw"));
        let rx = m::cos(self.get("yaw"));
        let rz = -m::sin(self.get("yaw"));
        let grounded = truth(&self.state["onGround"]);
        let mut sp = self.speed_for(input)
            * (if swim { 1.0 } else { 1.0 - 0.55 * self.get("wade") })
            * (if grounded && !swim {
                m::max(0.6, world.surface_speed(self.state["surface"].as_str().unwrap_or("")).unwrap_or(1.0))
            } else {
                1.0
            });
        if mz < 0.0 {
            sp *= if self.state["stance"] == "stand" && !swim { 0.7 } else { 1.0 };
        }
        if grounded && ml > 0.1 && world.stair_at(self.get("x"), self.get("z"), self.get("y")) {
            sp *= 0.6;
        } else if grounded && ml > 0.1 && !swim && self.get("wade") == 0.0 {
            let dx = fx * mz + rx * mx;
            let dz = fz * mz + rz * mx;
            let slope = self.grade(dx, dz, world, 1.0);
            let slope2 = self.grade(dx * 0.5, dz * 0.5, world, 0.5) * 2.0;
            if slope.abs() < 1.2 && (slope - slope2).abs() < 0.3 {
                sp *= m::max(0.3, m::min(1.1, m::exp(-3.5 * ((slope + 0.05).abs() - 0.05))));
            }
        }
        let wx = (fx * mz + rx * mx) * k * sp;
        let wz = (fz * mz + rz * mx) * k * sp;
        if truth(&input["vel"]) && (grounded || swim) {
            self.set("vx", n(&input["vel"], "x"));
            self.set("vz", n(&input["vel"], "z"));
        } else {
            let acc = if grounded || swim { n(&p, "ACCEL") } else { n(&p, "AIR") } * h;
            let dvx = wx - self.get("vx");
            let dvz = wz - self.get("vz");
            let dl = m::hypot2(dvx, dvz);
            if dl > 0.0 {
                let s = m::min(1.0, acc / dl);
                self.set("vx", self.get("vx") + dvx * s);
                self.set("vz", self.get("vz") + dvz * s);
            }
        }
        if truth(&input["jump"])
            && first
            && truth(&self.state["onGround"])
            && self.state["stance"] == "stand"
            && self.get("wade") < 0.5
            && !swim
        {
            self.set("vy", n(&p, "JUMP_V"));
            self.state["onGround"] = json!(false);
            self.set("airT", 0.0);
            self.ev("jump", json!({}));
        }
        let ox = self.get("x");
        let oz = self.get("z");
        let nx = self.get("x") + self.get("vx") * h;
        let nz = self.get("z") + self.get("vz") * h;
        if !self.try_move(nx, nz, world) {
            if self.try_move(nx, self.get("z"), world) {
                self.set("vz", 0.0);
            } else if self.try_move(self.get("x"), nz, world) {
                self.set("vx", 0.0);
            } else {
                self.set("vx", 0.0);
                self.set("vz", 0.0);
            }
        }
        for (k, v) in [
            ("x", self.get("x")),
            ("z", self.get("z")),
            ("r", n(&p, "R")),
            ("y0", self.get("y") + 0.25),
            ("y1", self.get("y") + self.get("tall")),
        ] {
            self.collision[k] = json!(v);
        }
        let hit = world.collide(&mut self.collision);
        if hit != 0.0 && !hit.is_nan() {
            if world.floor(
                n(&self.collision, "x"),
                n(&self.collision, "z"),
                self.get("y"),
                n(&p, "STEP"),
                Some(self.get("tall")),
            ) <= self.get("y") + n(&p, "STEP")
            {
                self.set("x", n(&self.collision, "x"));
                self.set("z", n(&self.collision, "z"));
            } else {
                self.set("x", ox);
                self.set("z", oz);
            }
            let vn = self.get("vx") * n(&self.collision, "nx") + self.get("vz") * n(&self.collision, "nz");
            if vn < 0.0 {
                self.set("vx", self.get("vx") - vn * n(&self.collision, "nx"));
                self.set("vz", self.get("vz") - vn * n(&self.collision, "nz"));
            }
        }
        self.set("stride", self.get("stride") + m::hypot2(self.get("x") - ox, self.get("z") - oz));
        if mz > 0.3 {
            if let Some(l) = world.ladder_at(self.get("x"), self.get("z"), self.get("y"), n(&p, "R") + 0.25) {
                if fx * n(&l, "fx") + fz * n(&l, "fz") > 0.3 && self.get("y") < n(&l, "y1") - 0.3 {
                    self.state["ladder"] = l.clone();
                    self.set("vx", 0.0);
                    self.set("vz", 0.0);
                    self.set("vy", 0.0);
                    self.state["onGround"] = json!(false);
                    self.state["swim"] = json!(false);
                    self.ev("ladder", json!({"name":l["name"]}));
                    return;
                }
            }
        }
        let g = world.floor(self.get("x"), self.get("z"), self.get("y"), n(&p, "STEP"), Some(self.get("tall")));
        let gnd = if g == f64::INFINITY { self.get("y") } else { g };
        if truth(&self.state["swim"]) {
            let sub = self.get("y") < -n(&p, "SWIM_D") - 0.5;
            let bs = if truth(&p["BREATH_S"]) { n(&p, "BREATH_S") } else { 45.0 };
            self.set(
                "breath",
                if sub { m::max(0.0, self.get("breath") - h) } else { m::min(bs, self.get("breath") + h * 3.0) },
            );
            if self.get("breath") <= 0.0 && !truth(&self.state["gasp"]) {
                self.state["gasp"] = json!(true);
                self.ev("breath", json!({}));
            } else if self.get("breath") > bs * 0.5 {
                self.state["gasp"] = json!(false);
            }
            let dive = truth(&input["dive"]) && !truth(&self.state["gasp"]);
            let dd = if truth(&p["DIVE_D"]) { n(&p, "DIVE_D") } else { 4.5 };
            let ty = if dive { m::min(-n(&p, "SWIM_D"), m::max(-dd, gnd + 0.6)) } else { -n(&p, "SWIM_D") };
            if dive || sub {
                self.set("vy", self.get("vy") + ((ty - self.get("y")) * 2.0 - self.get("vy") * 2.5) * h);
                self.set("vy", clamp(self.get("vy"), -1.1, 1.4));
            } else {
                self.set("vy", self.get("vy") + ((ty - self.get("y")) * 6.0 - self.get("vy") * 3.0) * h);
            }
            self.set("y", self.get("y") + self.get("vy") * h);
            self.state["onGround"] = json!(false);
            if gnd > ty - 0.05 && self.get("y") <= gnd + 0.05 {
                self.set("y", gnd);
                self.set("vy", 0.0);
                self.state["onGround"] = json!(true);
                self.state["swim"] = json!(false);
            } else if self.get("y") < gnd {
                self.set("y", gnd);
            }
            return;
        }
        if truth(&self.state["onGround"]) {
            if gnd <= self.get("y") + n(&p, "STEP") && gnd >= self.get("y") - n(&p, "DROP") {
                self.set("y", gnd);
                self.set("vy", 0.0);
            } else {
                self.state["onGround"] = json!(false);
                self.set("airT", 0.0);
                self.set("vy", m::min(self.get("vy"), 0.0));
            }
        }
        if !truth(&self.state["onGround"]) {
            self.set("airT", self.get("airT") + h);
            self.set("vy", self.get("vy") - n(&p, "G") * h);
            self.set("y", self.get("y") + self.get("vy") * h);
            if depth > n(&p, "SWIM_D") && self.get("y") < 0.3 {
            } else if self.get("y") <= gnd {
                let v = -self.get("vy");
                self.set("y", gnd);
                self.set("vy", 0.0);
                self.state["onGround"] = json!(true);
                self.ev("land", json!({"v":v,"surface":self.state["surface"]}));
                if v > n(&p, "FALL_HURT") {
                    self.ev("fall", json!({"v":v}));
                }
            }
        }
    }
}
