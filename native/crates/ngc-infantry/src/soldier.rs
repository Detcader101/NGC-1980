//! infantry/soldier.js, with host queries supplied as an engine-free environment.
use crate::{ballistics, locomotion::step_length};
use ngc_core::{jsmath as m, rng::Mulberry32};
use serde_json::{Value, json};
use std::{f64::consts::PI, sync::OnceLock};
const TAU: f64 = PI * 2.0;
const DEG: f64 = PI / 180.0;
const MOA: f64 = PI / 10800.0;
pub fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("soldier.data.json")).unwrap())
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn num(v: &Value, k: &str, d: f64) -> f64 {
    v[k].as_f64().unwrap_or(d)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(x) => x.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn clamp(x: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, x))
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn wrap(a: f64) -> f64 {
    ((a + PI) % TAU + TAU) % TAU - PI
}
fn leg(m: &Value) -> f64 {
    m::max(n(m, "legL"), n(m, "legR"))
}
fn arm(m: &Value) -> f64 {
    m::max(n(m, "armL"), n(m, "armR"))
}
#[derive(Clone, Copy, Debug)]
pub struct MoveResult {
    pub x: f64,
    pub z: f64,
    pub blocked_x: bool,
    pub blocked_z: bool,
}
pub trait Environment {
    fn ground_y(&mut self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    fn surface(&mut self, _x: f64, _z: f64) -> String {
        "grass".into()
    }
    fn water_depth(&mut self, _x: f64, _z: f64) -> f64 {
        0.0
    }
    fn move_by(&mut self, _pos: [f64; 3], _dx: f64, _dz: f64, _radius: f64, _height: f64) -> Option<MoveResult> {
        None
    }
    fn rest_at(&mut self, _eye: [f64; 3], _yaw: f64) -> bool {
        false
    }
    fn headroom(&mut self, _pos: [f64; 3]) -> Option<f64> {
        None
    }
    fn on_stair(&mut self) -> bool {
        false
    }
    fn gravity(&self) -> f64 {
        9.81
    }
}
pub struct EmptyEnvironment;
impl Environment for EmptyEnvironment {}
pub fn metabolic_demand(o: &Value) -> f64 {
    let w = num(o, "W", 80.0);
    let l = n(o, "L");
    let v = n(o, "V");
    let g = n(o, "G");
    let eta = num(o, "eta", 1.1);
    let to_vo2 = |watts: f64| watts / 20.1 * 60.0 / w;
    let stand = 1.5 * w + 2.0 * (w + l) * m::pow(l / w, 2.0);
    if truth(&o["crawl"]) {
        return to_vo2(stand) + (12.0 + 60.0 * v) * (1.0 + 0.5 * l / w) * (eta / 1.1);
    }
    let walk_w = stand + eta * (w + l) * (1.5 * v * v + 0.35 * v * g);
    let walk = m::max(to_vo2(stand) * 1.1, to_vo2(walk_w));
    if v < 2.0 {
        return walk + if o["stance"] == "crouch" && v > 0.1 { 5.0 } else { 0.0 };
    }
    let speed = v * 60.0;
    let run = (3.5 + 0.2 * speed + 0.9 * speed * m::max(0.0, g / 100.0)) * (w + l) / w
        * (0.85 + 0.15 * eta)
        * (1.0 + 0.15 * m::pow(m::max(0.0, v - 4.0), 2.0));
    if truth(&o["sprint"]) {
        return m::max(run, 150.0 * (1.0 + 0.6 * l / w) * (0.85 + 0.15 * eta));
    }
    if v < 2.6 { lerp(walk, run, (v - 2.0) / 0.6) } else { run }
}
pub fn tobler(s: f64) -> f64 {
    m::exp(-3.5 * (s + 0.05).abs()) / m::exp(-3.5 * 0.05)
}
#[derive(Clone, Debug)]
pub struct Soldier {
    pub state: Value,
    pub rng: Mulberry32,
}
impl Soldier {
    pub fn new(o: &Value) -> Self {
        let mut state = data()["defaults"].clone();
        for (field, opt) in [
            ("W", "bodyMass"),
            ("load", "load"),
            ("vo2max", "vo2max"),
            ("maod", "maod"),
            ("reserve", "maod"),
            ("deadzone", "deadzone"),
            ("swayScale", "swayScale"),
        ] {
            if let Some(v) = o.get(opt).filter(|v| !v.is_null()) {
                state[field] = v.clone();
            }
        }
        state["walkMode"] = truth(&o["walkMode"]).into();
        let mut out = Self { state, rng: Mulberry32::new(m::to_uint32(num(o, "seed", 1980.0))) };
        out.place(n(o, "x"), n(o, "y"), n(o, "z"), n(o, "yaw"), "stand");
        out
    }
    fn get(&self, k: &str) -> f64 {
        n(&self.state, k)
    }
    fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.state[k] = v.into();
    }
    fn flag(&self, k: &str) -> bool {
        truth(&self.state[k])
    }
    fn v(&self, k: &str, i: &str) -> f64 {
        n(&self.state[k], i)
    }
    fn vs(&mut self, k: &str, i: &str, v: f64) {
        self.state[k][i] = v.into();
    }
    fn pos(&self) -> [f64; 3] {
        [self.v("pos", "x"), self.v("pos", "y"), self.v("pos", "z")]
    }
    fn ev(&mut self, e: &str, x: Value) {
        let mut o = json!({"e":e});
        if let Some(x) = x.as_object() {
            for (k, v) in x {
                o[k] = v.clone();
            }
        }
        self.state["events"].as_array_mut().unwrap().push(o);
    }
    pub fn exertion(&self) -> f64 {
        clamp((self.get("hr") - self.get("hrRest")) / (self.get("hrMax") - self.get("hrRest")), 0.0, 1.0)
    }
    pub fn debt(&self) -> f64 {
        clamp(1.0 - self.get("reserve") / self.get("maod"), 0.0, 1.0)
    }
    pub fn stamina_frac(&self) -> f64 {
        clamp(self.get("reserve") / self.get("maod"), 0.0, 1.0)
    }
    pub fn snapshot(&self) -> Value {
        let mut o = self.state.clone();
        o["exertion"] = self.exertion().into();
        o["debt"] = self.debt().into();
        o["staminaFrac"] = self.stamina_frac().into();
        o["transitioning"] = (self.get("stanceT") < 1.0).into();
        o
    }
    pub fn load_snapshot(&mut self, s: &Value) {
        self.state = s.clone();
        for k in ["exertion", "debt", "staminaFrac", "transitioning"] {
            self.state.as_object_mut().unwrap().remove(k);
        }
    }
    pub fn with_shared_rng<T>(&mut self, rng: &mut Mulberry32, f: impl FnOnce(&mut Self) -> T) -> T {
        std::mem::swap(&mut self.rng, rng);
        let r = f(self);
        std::mem::swap(&mut self.rng, rng);
        r
    }
    pub fn place(&mut self, x: f64, y: f64, z: f64, yaw: f64, stance: &str) {
        self.set("pos", json!({"x":x,"y":y,"z":z}));
        self.set("vel", json!({"x":0,"y":0,"z":0}));
        for k in ["yaw", "wYaw", "aimYaw", "camYaw"] {
            self.set(k, yaw);
        }
        for k in ["pitch", "wPitch", "aimPitch", "wYawV", "wPitchV"] {
            self.set(k, 0);
        }
        for k in ["stance", "stanceFrom", "stanceTo"] {
            self.set(k, stance);
        }
        self.set("stanceT", 1);
        self.set("eyeH", n(&data()["BODY"]["eye"], stance));
        self.set("onGround", true);
        self.set("bipod", false);
        self.set("eye", json!({"x":x,"y":y+self.get("eyeH"),"z":z}));
    }
    fn request_stance(&mut self, req: &str, env: &mut dyn Environment) {
        if req.is_empty() {
            return;
        }
        let cur =
            if self.get("stanceT") < 1.0 { s(&self.state, "stanceTo") } else { s(&self.state, "stance") }.to_owned();
        let order = ["prone", "crouch", "stand"];
        let mut to = req;
        if req == "up" {
            to = order[(order.iter().position(|x| *x == cur).unwrap() + 1).min(2)];
        }
        if req == "down" {
            to = order[order.iter().position(|x| *x == cur).unwrap().saturating_sub(1)];
        }
        if req == cur && matches!(req, "crouch" | "prone") {
            to = "stand";
        }
        if to == cur {
            return;
        }
        if (to == "stand" && leg(&self.state["mods"]) > 0.85) || self.flag("swimming") {
            return;
        }
        if env.headroom(self.pos()).is_some_and(|h| h < n(&data()["BODY"]["height"], to)) {
            self.ev("blocked", Value::Null);
            return;
        }
        let from =
            if self.get("stanceT") < 1.0 { s(&self.state, "stanceTo") } else { s(&self.state, "stance") }.to_owned();
        let blend_from = if self.get("stanceT") < 1.0 {
            if self.get("eyeH") > n(&data()["BODY"]["eye"], "crouch") {
                "stand"
            } else if self.get("eyeH") > n(&data()["BODY"]["eye"], "prone") + 0.2 {
                "crouch"
            } else {
                "prone"
            }
        } else {
            s(&self.state, "stance")
        }
        .to_owned();
        self.set("stanceFrom", blend_from.clone());
        self.set("stanceTo", to);
        self.set("stanceT", 0);
        self.set(
            "stanceDur",
            num(&data()["STANCE_T"], &format!("{blend_from}>{to}"), 0.6)
                * (1.0 + self.get("load") / 60.0)
                * (1.0 + 0.6 * leg(&self.state["mods"]))
                * (1.0 + 0.3 * self.get("fatigue")),
        );
        self.set("_eyeFrom", self.get("eyeH"));
        let dh = n(&data()["BODY"]["eye"], to) - n(&data()["BODY"]["eye"], &from);
        let j = m::max(0.0, dh) * (self.get("W") + self.get("load")) * 9.81 / 0.25
            + m::max(0.0, -dh) * (self.get("W") + self.get("load")) * 9.81 * 0.4;
        self.set("reserve", self.get("reserve") - j / 20.1 / self.get("W"));
        if to != "prone" {
            self.set("bipod", false);
        }
        self.ev("stance", json!({"from":from,"to":to,"dur":self.state["stanceDur"]}));
    }
    pub fn step(
        &mut self,
        dt: f64,
        input: &Value,
        env: &mut dyn Environment,
        mods: &Value,
        weapon: Option<&Value>,
    ) -> Value {
        self.set("events", json!([]));
        crate::statecopy::mirror(&mut self.state["mods"], mods);
        self.set("t", self.get("t") + dt);
        let empty = json!({});
        let inp = if truth(&mods["unconscious"]) { &empty } else { input };
        let default_w = weapon.is_none().then(|| json!({"mass":3.2,"cls":"rifle","adsTime":0.28}));
        let wpn = weapon.or(default_w.as_ref()).unwrap();
        let look = inp.get("look").filter(|v| v.is_array()).cloned().unwrap_or(json!([0, 0]));
        let mv = inp.get("move").filter(|v| v.is_array()).cloned().unwrap_or(json!([0, 0]));
        self.set("deadzone", num(inp, "deadzone", self.get("deadzone")));
        let leg = leg(mods);
        let arm = arm(mods);
        let pain = n(mods, "pain") * (1.0 - 0.8 * n(mods, "morphine"));
        let blood = n(mods, "bloodLoss");
        self.request_stance(s(inp, "stance"), env);
        if self.get("stanceT") < 1.0 {
            self.set("stanceT", m::min(1.0, self.get("stanceT") + dt / self.get("stanceDur")));
            let e = self.get("stanceT") * self.get("stanceT") * (3.0 - 2.0 * self.get("stanceT"));
            self.set("eyeH", lerp(self.get("_eyeFrom"), n(&data()["BODY"]["eye"], s(&self.state, "stanceTo")), e));
            if self.get("stanceT") >= 1.0 {
                self.set("stance", self.state["stanceTo"].clone());
                self.ev("stanceDone", json!({"stance":self.state["stance"]}));
            }
        } else {
            self.set("eyeH", n(&data()["BODY"]["eye"], s(&self.state, "stance")));
        }
        let st =
            if self.get("stanceT") < 1.0 { s(&self.state, "stanceTo") } else { s(&self.state, "stance") }.to_owned();
        let speed = &data()["SPEED"];
        let mut mx = mv[0].as_f64().unwrap();
        let mut my = mv[1].as_f64().unwrap();
        let ml = m::hypot2(mx, my);
        if ml > 1.0 {
            mx /= ml;
            my /= ml;
        }
        let moving = ml > 0.05;
        let want_sprint = truth(&inp["sprint"])
            && moving
            && my > 0.3
            && st == "stand"
            && self.get("stanceT") >= 1.0
            && !self.flag("bipod");
        let can_sprint = self.get("reserve") > 0.12 * self.get("maod")
            && leg < 0.6
            && pain < 0.8
            && self.get("load") < 45.0
            && !self.flag("swimming");
        if want_sprint && (self.flag("sprinting") || can_sprint) && self.get("reserve") > 0.05 * self.get("maod") {
            self.set("sprinting", true);
        } else {
            if self.flag("sprinting") && want_sprint {
                self.ev("blown", Value::Null);
            }
            self.set("sprinting", false);
        }
        if truth(&inp["sprint"])
            && self.state["stance"] != "stand"
            && self.get("stanceT") >= 1.0
            && moving
            && my > 0.3
            && st != "prone"
        {
            self.request_stance("stand", env);
        }
        self.set(
            "adsTarget",
            truth(&inp["ads"]) && !self.flag("sprinting") && !self.flag("swimming") && !truth(&mods["unconscious"]),
        );
        if self.flag("sprinting") {
            self.set("adsTarget", false);
        }
        let mut vmax = if self.flag("swimming") {
            n(speed, "swim")
        } else if st == "prone" {
            n(speed, if truth(&inp["sprint"]) { "crawlFast" } else { "crawl" })
        } else if st == "crouch" {
            n(speed, if self.flag("walkMode") || truth(&inp["walk"]) { "crouchWalk" } else { "crouchRun" })
        } else if self.flag("sprinting") {
            n(speed, "sprint") * (0.78 + 0.22 * self.stamina_frac())
        } else {
            n(speed, if self.flag("walkMode") || truth(&inp["walk"]) { "walk" } else { "run" })
        };
        if self.get("ads") > 0.5 {
            vmax = m::min(
                vmax,
                if st == "prone" {
                    n(speed, "crawl") * 0.6
                } else {
                    n(speed, "adsWalk") * if st == "crouch" { 0.75 } else { 1.0 }
                },
            );
        }
        if self.get("stanceT") < 1.0 {
            vmax = m::min(vmax, 0.3);
        }
        if self.flag("bipod") {
            vmax = 0.0;
        }
        let load_f = clamp(1.0 - 0.007 * (self.get("load") - 20.0), 0.55, 1.05);
        if vmax > n(speed, "walk") {
            vmax = n(speed, "walk") + (vmax - n(speed, "walk")) * load_f;
        }
        if self.get("load") > 60.0 {
            vmax = m::min(vmax, n(speed, "walk") * 0.8);
        }
        if leg > 0.6 {
            vmax = m::min(vmax, if st == "prone" { n(speed, "crawl") * 0.7 } else { n(speed, "limp") });
        } else {
            vmax *= 1.0 - 0.45 * leg;
        }
        vmax *= (1.0 - 0.15 * self.get("fatigue")) * (1.0 - 0.4 * blood) * (1.0 - 0.3 * n(mods, "shock"));
        if self.get("reserve") < 0.05 * self.get("maod") && vmax > n(speed, "walk") {
            vmax = n(speed, "walk") * 1.1;
        }
        let dir_f = if my < -0.1 { 0.6 } else { 1.0 - 0.2 * mx.abs() / m::max(0.01, ml) };
        vmax *= dir_f;
        if let Some(cap) = mods["vCap"].as_f64() {
            if vmax > cap {
                vmax = cap;
            }
        }
        let fx = -m::sin(self.get("yaw"));
        let fz = -m::cos(self.get("yaw"));
        let rx = m::cos(self.get("yaw"));
        let rz = -m::sin(self.get("yaw"));
        let mut wx = fx * my + rx * mx;
        let mut wz = fz * my + rz * mx;
        let wl = m::hypot2(wx, wz);
        if wl > 1e-6 {
            wx /= wl;
            wz /= wl;
        }
        let mut slope = 0.0;
        if moving {
            if let Some(h0) = env.ground_y(self.v("pos", "x"), self.v("pos", "z")) {
                let h1 = env.ground_y(self.v("pos", "x") + wx * 0.6, self.v("pos", "z") + wz * 0.6).unwrap();
                slope = (h1 - h0) / 0.6;
            }
        }
        self.set("grade", slope);
        if moving && env.on_stair() {
            vmax *= 0.55;
        } else if moving {
            vmax *= clamp(tobler(slope), 0.15, 1.05) * if slope > 0.9 { 0.0 } else { 1.0 };
        }
        let depth = env.water_depth(self.v("pos", "x"), self.v("pos", "z"));
        if depth > 1.35 && !self.flag("swimming") {
            self.set("swimming", true);
            if self.state["stance"] != "stand" {
                self.set("stance", "stand");
                self.set("stanceTo", "stand");
                self.set("stanceT", 1);
            }
            self.ev("swim", json!({"on":true}));
        } else if depth < 1.2 && self.flag("swimming") {
            self.set("swimming", false);
            self.ev("swim", json!({"on":false}));
        }
        if !self.flag("swimming") && depth > 0.3 {
            vmax *= 1.0 - 0.55 * clamp((depth - 0.3) / 1.0, 0.0, 1.0);
        }
        let target = if moving { vmax * m::min(1.0, ml) } else { 0.0 };
        let tvx = wx * target;
        let tvz = wz * target;
        let mass_f = self.get("W") / (self.get("W") + self.get("load"));
        let accel = (if self.flag("sprinting") {
            3.2
        } else if st == "prone" {
            2.0
        } else {
            4.2
        }) * (0.55 + 0.45 * mass_f / 0.8)
            * (1.0 - 0.5 * leg);
        let brake = (if st == "prone" { 3.0 } else { 6.5 }) * (0.6 + 0.4 * mass_f / 0.8);
        if self.flag("onGround") || self.flag("swimming") {
            let dvx = tvx - self.v("vel", "x");
            let dvz = tvz - self.v("vel", "z");
            let dv = m::hypot2(dvx, dvz);
            let along = dvx * self.v("vel", "x") + dvz * self.v("vel", "z") >= 0.0
                || m::hypot2(self.v("vel", "x"), self.v("vel", "z")) < 0.2;
            let a = if along { accel } else { brake } * dt;
            if dv <= a {
                self.vs("vel", "x", tvx);
                self.vs("vel", "z", tvz);
            } else {
                self.vs("vel", "x", self.v("vel", "x") + dvx / dv * a);
                self.vs("vel", "z", self.v("vel", "z") + dvz / dv * a);
            }
        }
        let dx = self.v("vel", "x") * dt;
        let dz = self.v("vel", "z") * dt;
        if let Some(r) =
            env.move_by(self.pos(), dx, dz, n(&data()["BODY"], "radius"), n(&data()["BODY"]["height"], &st))
        {
            self.vs("pos", "x", r.x);
            self.vs("pos", "z", r.z);
            if r.blocked_x {
                self.vs("vel", "x", 0.0);
            }
            if r.blocked_z {
                self.vs("vel", "z", 0.0);
            }
        } else {
            self.vs("pos", "x", self.v("pos", "x") + dx);
            self.vs("pos", "z", self.v("pos", "z") + dz);
        }
        let gy = env.ground_y(self.v("pos", "x"), self.v("pos", "z")).unwrap_or(0.0);
        if self.flag("swimming") {
            self.vs("pos", "y", gy + depth - 1.45);
            self.vs("vel", "y", 0.0);
            self.set("onGround", false);
        } else if self.flag("onGround") {
            if truth(&inp["jump"])
                && st == "stand"
                && self.get("stanceT") >= 1.0
                && self.get("reserve") > 0.1 * self.get("maod")
                && leg < 0.6
            {
                self.vs("vel", "y", 2.6);
                self.set("onGround", false);
                self.set("fallStartY", self.v("pos", "y"));
                self.set("reserve", self.get("reserve") - 3.0);
                self.ev("jump", Value::Null);
            } else if self.v("pos", "y") - gy > 0.45 {
                self.set("onGround", false);
                self.set("fallStartY", self.v("pos", "y"));
                self.vs("vel", "y", 0.0);
            } else {
                self.vs("pos", "y", self.v("pos", "y") + (gy - self.v("pos", "y")) * m::min(1.0, dt * 18.0));
            }
        }
        if !self.flag("onGround") && !self.flag("swimming") {
            self.vs("vel", "y", self.v("vel", "y") - env.gravity() * dt);
            self.vs("pos", "y", self.v("pos", "y") + self.v("vel", "y") * dt);
            if self.v("pos", "y") <= gy {
                let v = -self.v("vel", "y");
                self.vs("pos", "y", gy);
                self.vs("vel", "y", 0.0);
                self.set("onGround", true);
                self.ev("land", json!({"v":v,"h":self.get("fallStartY")-gy}));
                if v > 6.0 {
                    self.ev("fallInjury", json!({"v":v,"severity":clamp((v-6.0)/6.0,0.0,1.0)}));
                }
                self.vs("vel", "x", self.v("vel", "x") * 0.5);
                self.vs("vel", "z", self.v("vel", "z") * 0.5);
            }
        }
        if self.flag("onGround") {
            let e = 0.4;
            if let Some(hxp) = env.ground_y(self.v("pos", "x") + e, self.v("pos", "z")) {
                let hx = (hxp - env.ground_y(self.v("pos", "x") - e, self.v("pos", "z")).unwrap()) / (2.0 * e);
                let hz = (env.ground_y(self.v("pos", "x"), self.v("pos", "z") + e).unwrap()
                    - env.ground_y(self.v("pos", "x"), self.v("pos", "z") - e).unwrap())
                    / (2.0 * e);
                let sl = m::hypot2(hx, hz);
                if sl > 1.0 {
                    self.vs("vel", "x", self.v("vel", "x") - hx / sl * 4.0 * dt * (sl - 1.0));
                    self.vs("vel", "z", self.v("vel", "z") - hz / sl * 4.0 * dt * (sl - 1.0));
                }
            }
        }
        self.set("speed", m::hypot2(self.v("vel", "x"), self.v("vel", "z")));
        self.set(
            "surface",
            if depth > 0.05 { "water".into() } else { env.surface(self.v("pos", "x"), self.v("pos", "z")) },
        );
        let step_len = step_length(self.get("speed"), &st);
        let gait = if self.get("speed") < 0.15 {
            "idle"
        } else if st == "prone" {
            "crawl"
        } else if self.flag("sprinting") {
            "sprint"
        } else if self.get("speed") > 2.0 {
            "run"
        } else {
            "walk"
        };
        self.set("gait", gait);
        if self.flag("onGround") || self.flag("swimming") {
            self.set("stepDist", self.get("stepDist") + self.get("speed") * dt);
            self.set("gaitPhase", (self.get("gaitPhase") + self.get("speed") * dt / (2.0 * step_len) * TAU) % TAU);
            if self.get("stepDist") >= step_len {
                self.set("stepDist", self.get("stepDist") - step_len);
                self.set("footSide", m::to_int32(self.get("footSide")) ^ 1);
                self.ev("footstep",json!({"surface":self.state["surface"],"gait":gait,"side":self.state["footSide"],"speed":self.state["speed"],"load":self.state["load"],"stance":st}));
            }
        }
        let bob_a = match gait {
            "sprint" => 0.055,
            "run" => 0.035,
            "walk" => 0.018,
            "crawl" => 0.03,
            _ => 0.0,
        };
        let limp = if leg > 0.3 { leg } else { 0.0 };
        self.vs(
            "bob",
            "y",
            lerp(
                self.v("bob", "y"),
                -m::sin(self.get("gaitPhase")).abs() * bob_a * (1.0 + limp) + bob_a * 0.5,
                m::min(1.0, dt * 12.0),
            ),
        );
        self.vs(
            "bob",
            "x",
            lerp(self.v("bob", "x"), m::sin(self.get("gaitPhase")) * bob_a * 0.4, 1.0 - m::exp(-dt * 12.0)),
        );
        let eta = num(&data()["ETA"], s(&self.state, "surface"), 1.15);
        let demand = metabolic_demand(
            &json!({"W":self.get("W"),"L":self.get("load"),"V":self.get("speed"),"G":slope*100.0,"eta":eta,"stance":st,"crawl":st=="prone"&&self.get("speed")>0.05,"sprint":self.flag("sprinting")&&self.get("speed")>3.0}),
        ) + if self.flag("swimming") { 25.0 } else { 0.0 }
            + if self.flag("holdBreath") { 1.5 } else { 0.0 }
            + 2.5
                * self.get("ads")
                * if n(wpn, "mass") > 8.0 && st != "prone" && !self.flag("bipod") { 1.0 } else { 0.2 };
        self.set("demand", demand);
        let vmax_eff = self.get("vo2max")
            * (1.0 - 0.25 * self.get("fatigue"))
            * (1.0 - 0.5 * blood)
            * (1.0 + 0.05 * n(mods, "adrenaline"));
        let debt_ml = self.get("maod") - self.get("reserve");
        let vtarget = m::min(vmax_eff, demand + m::max(0.0, debt_ml) / 1.2);
        let tau = if vtarget > self.get("vo2") { 0.4 } else { 0.6 };
        self.set("vo2", self.get("vo2") + (vtarget - self.get("vo2")) * (1.0 - m::exp(-dt / 60.0 / tau)));
        if demand > self.get("vo2") {
            self.set("reserve", self.get("reserve") - (demand - self.get("vo2")) * dt / 60.0);
        } else {
            self.set(
                "reserve",
                m::min(
                    self.get("maod"),
                    self.get("reserve") + (self.get("vo2") - demand) * 0.7 * dt / 60.0 * (1.0 - 0.5 * blood),
                ),
            );
        }
        self.set("reserve", m::max(-5.0, self.get("reserve")));
        let rel = self.get("vo2") / self.get("vo2max");
        if rel > 0.45 {
            self.set("fatigue", m::min(1.0, self.get("fatigue") + (rel - 0.45) * dt / 3600.0 * 0.9));
        } else if self.get("speed") < 0.2 {
            self.set("fatigue", m::max(0.0, self.get("fatigue") - dt / 7200.0 * (0.3 + self.get("fatigue"))));
        }
        let hr_rel = 0.55 * clamp(rel, 0.0, 1.0) + 0.45 * clamp(demand / self.get("vo2max"), 0.0, 1.0);
        let hr_t = self.get("hrRest")
            + (self.get("hrMax") - self.get("hrRest")) * hr_rel * 0.95
            + 14.0 * self.debt()
            + 15.0 * pain
            + 25.0 * blood
            + 10.0 * n(mods, "adrenaline");
        self.set(
            "hr",
            self.get("hr")
                + (m::min(self.get("hrMax") + 10.0, hr_t) - self.get("hr"))
                    * (1.0 - m::exp(-dt / if hr_t > self.get("hr") { 6.0 } else { 18.0 })),
        );
        let br_t = 12.0 + 30.0 * rel * rel + 16.0 * self.debt() + if self.get("gaspT") > 0.0 { 10.0 } else { 0.0 };
        self.set("breathRate", self.get("breathRate") + (br_t - self.get("breathRate")) * (1.0 - m::exp(-dt / 3.0)));
        self.set(
            "breathDepth",
            self.get("breathDepth")
                + (0.3 + 0.7 * clamp(rel + self.debt() * 0.6, 0.0, 1.0) - self.get("breathDepth"))
                    * (1.0 - m::exp(-dt / 3.0)),
        );
        self.set("holdMax", 8.0 * (1.0 - 0.75 * self.debt()) * (1.0 - 0.5 * rel) + 1.0);
        let want_hold = truth(&inp["holdBreath"]) && self.get("ads") > 0.6 && self.get("gaspT") <= 0.0;
        if want_hold && !self.flag("holdBreath") {
            self.set("holdBreath", true);
            self.set("holdT", 0);
            self.ev("breath", json!({"hold":true}));
        }
        if self.flag("holdBreath") {
            self.set("holdT", self.get("holdT") + dt);
            if !want_hold || self.get("holdT") > self.get("holdMax") * 1.6 {
                self.set("holdBreath", false);
                self.set("gaspT", clamp(self.get("holdT") / self.get("holdMax"), 0.3, 1.6) * 2.0);
                self.set("reserve", self.get("reserve") - m::max(0.0, self.get("holdT") - self.get("holdMax")) * 0.8);
                self.ev("breath", json!({"hold":false,"gasp":self.get("holdT")>self.get("holdMax")}));
            }
        } else {
            self.set("gaspT", m::max(0.0, self.get("gaspT") - dt));
            self.set("breathPhase", (self.get("breathPhase") + TAU * self.get("breathRate") / 60.0 * dt) % TAU);
        }
        if !self.flag("holdBreath")
            && ((self.get("breathPhase") - TAU * self.get("breathRate") / 60.0 * dt) / PI).floor()
                != (self.get("breathPhase") / PI).floor()
        {
            self.ev("breathe",json!({"inhale":self.get("breathPhase")<PI,"depth":self.state["breathDepth"],"rate":self.state["breathRate"]}));
        }
        self.set("pulsePhase", (self.get("pulsePhase") + TAU * self.get("hr") / 60.0 * dt) % TAU);
        let ads_time = (if truth(&wpn["adsTime"]) { n(wpn, "adsTime") } else { 0.3 })
            * (1.0 + 0.8 * arm)
            * (1.0 + 0.2 * self.get("fatigue"));
        self.set(
            "ads",
            clamp(self.get("ads") + if self.flag("adsTarget") { 1.0 } else { -1.3 } * dt / ads_time, 0.0, 1.0),
        );
        self.set(
            "lower",
            clamp(
                self.get("lower")
                    + if self.flag("sprinting") || self.flag("swimming") { 1.0 } else { -1.0 } * dt / 0.25,
                0.0,
                1.0,
            ),
        );
        let lean_t =
            if self.flag("sprinting") || self.flag("swimming") { 0.0 } else { clamp(n(inp, "lean"), -1.0, 1.0) };
        self.set("lean", self.get("lean") + clamp(lean_t - self.get("lean"), -dt * 4.0, dt * 4.0));
        if truth(&inp["bipod"]) {
            if self.flag("bipod") {
                self.set("bipod", false);
                self.ev("bipod", json!({"on":false}));
            } else if truth(&wpn["bipod"])
                && (st == "prone" || self.flag("rested"))
                && self.get("speed") < 0.2
                && self.get("stanceT") >= 1.0
            {
                self.set("bipod", true);
                self.ev("bipod", json!({"on":true}));
            } else {
                self.ev("bipodFail", Value::Null);
            }
        }
        if self.flag("bipod") && (self.get("speed") > 0.3 || (st != "prone" && !self.flag("rested"))) {
            self.set("bipod", false);
            self.ev("bipod", json!({"on":false}));
        }
        let rested = self.get("ads") > 0.3
            && env.rest_at([self.v("eye", "x"), self.v("eye", "y") - 0.12, self.v("eye", "z")], self.get("aimYaw"));
        self.set("rested", rested);
        let mut dyaw = -look[0].as_f64().unwrap();
        let mut dpitch = look[1].as_f64().unwrap();
        if truth(&inp["freeLook"]) {
            self.set("headYaw", clamp(self.get("headYaw") + dyaw, -100.0 * DEG, 100.0 * DEG));
            self.set("headPitch", clamp(self.get("headPitch") + dpitch, -70.0 * DEG, 70.0 * DEG));
            dyaw = 0.0;
            dpitch = 0.0;
        } else {
            let k = m::min(1.0, dt * 8.0);
            self.set("headYaw", self.get("headYaw") - self.get("headYaw") * k);
            self.set("headPitch", self.get("headPitch") - self.get("headPitch") * k);
        }
        let dz_r = if self.get("ads") > 0.5 { 0.0 } else { self.get("deadzone") };
        if dz_r > 0.0 {
            self.set("dzYaw", self.get("dzYaw") + dyaw);
            self.set("dzPitch", self.get("dzPitch") + dpitch);
            let r = m::hypot2(self.get("dzYaw"), self.get("dzPitch"));
            if r > dz_r {
                let ex = (r - dz_r) / r;
                dyaw = self.get("dzYaw") * ex;
                dpitch = self.get("dzPitch") * ex;
                self.set("dzYaw", self.get("dzYaw") - dyaw);
                self.set("dzPitch", self.get("dzPitch") - dpitch);
            } else {
                dyaw = 0.0;
                dpitch = 0.0;
            }
        } else {
            let k = m::min(1.0, dt * 10.0);
            dyaw += self.get("dzYaw") * k;
            dpitch += self.get("dzPitch") * k;
            self.set("dzYaw", self.get("dzYaw") - self.get("dzYaw") * k);
            self.set("dzPitch", self.get("dzPitch") - self.get("dzPitch") * k);
        }
        self.set("pendingYaw", self.get("pendingYaw") + dyaw);
        let yaw_rate = if self.flag("bipod") {
            0.6
        } else if st == "prone" {
            1.6
        } else {
            1e9
        };
        let dy = clamp(self.get("pendingYaw"), -yaw_rate * dt, yaw_rate * dt);
        self.set("pendingYaw", self.get("pendingYaw") - dy);
        if yaw_rate > 1e8 {
            self.set("pendingYaw", 0);
        }
        self.set("yaw", wrap(self.get("yaw") + dy));
        let pmin = if st == "prone" { if self.flag("bipod") { -10.0 } else { -25.0 } } else { -85.0 } * DEG;
        let pmax = if st == "prone" { if self.flag("bipod") { 12.0 } else { 35.0 } } else { 85.0 } * DEG;
        self.set("pitch", clamp(self.get("pitch") + dpitch, pmin, pmax));
        let tyaw = self.get("yaw") + self.get("dzYaw");
        let tpitch = self.get("pitch") + self.get("dzPitch");
        let k = if self.flag("bipod") {
            900.0
        } else {
            380.0 / (1.0 + if truth(&wpn["mass"]) { n(wpn, "mass") } else { 3.0 } / 4.0)
        } * (1.0 - 0.4 * arm);
        let c = 2.0 * k.sqrt();
        let ey = wrap(tyaw - self.get("wYaw"));
        let ep = tpitch - self.get("wPitch");
        self.set("wYawV", self.get("wYawV") + (k * ey - c * self.get("wYawV")) * dt);
        self.set("wPitchV", self.get("wPitchV") + (k * ep - c * self.get("wPitchV")) * dt);
        self.set("wYaw", wrap(self.get("wYaw") + self.get("wYawV") * dt));
        self.set("wPitch", self.get("wPitch") + self.get("wPitchV") * dt);
        if wrap(tyaw - self.get("wYaw")).abs() > 0.6 {
            self.set("wYaw", tyaw);
            self.set("wYawV", 0);
        }
        let st_f = if self.get("stanceT") < 1.0 { 2.5 } else { 1.0 };
        let mut base = n(&data()["SWAY_MOA"], &st)
            * MOA
            * st_f
            * if self.flag("bipod") {
                0.25
            } else if self.flag("rested") {
                0.55
            } else {
                1.0
            };
        let cls = if truth(&wpn["cls"]) { s(wpn, "cls") } else { "rifle" };
        base *= if cls == "mg" && !self.flag("bipod") {
            if st == "prone" { 1.4 } else { 1.9 }
        } else if cls == "pistol" {
            1.6
        } else if cls == "law" {
            1.25
        } else {
            1.0
        };
        base *= (1.0 + 1.5 * arm) * (1.0 + self.get("fatigue")) * (1.0 + blood) * (1.0 + 0.5 * n(mods, "shock"));
        let ex = self.exertion();
        let hip_f = 1.0 + 1.6 * (1.0 - self.get("ads"));
        self.set(
            "_bA",
            lerp(num(&self.state, "_bA", 1.0), if self.flag("holdBreath") { 0.0 } else { 1.0 }, m::min(1.0, dt * 5.0)),
        );
        let ba = base
            * 0.9
            * (0.4 + 1.6 * self.get("breathDepth"))
            * (1.0 + 2.5 * ex)
            * self.get("_bA")
            * if self.flag("bipod") { 0.3 } else { 1.0 };
        let bpitch = ba * m::sin(self.get("breathPhase"));
        let byaw = ba * 0.35 * m::sin(2.0 * self.get("breathPhase"));
        let sig = base
            * 0.6
            * (1.0 + 2.0 * ex)
            * if self.flag("holdBreath") && self.get("holdT") > self.get("holdMax") {
                1.0 + 2.0 * (self.get("holdT") - self.get("holdMax")) / self.get("holdMax")
            } else {
                1.0
            };
        let a = m::exp(-dt / 0.6);
        let sd = sig * (1.0 - a * a).sqrt();
        let gy = ballistics::gauss(&mut || self.rng.next_f64());
        self.set("ouY", self.get("ouY") * a + sd * gy);
        let gp = ballistics::gauss(&mut || self.rng.next_f64());
        self.set("ouP", self.get("ouP") * a + sd * gp);
        let pulse = base * 0.18 * (1.0 + ex) * m::pow(m::max(0.0, m::sin(self.get("pulsePhase"))), 8.0);
        let jitter = self.rng.next_f64();
        self.set("tremPhase", self.get("tremPhase") + dt * TAU * (8.5 + jitter));
        let trem = (pain * 2.5
            + n(mods, "tremor") * 3.0
            + if self.flag("holdBreath") && self.get("holdT") > self.get("holdMax") { 1.5 } else { 0.0 })
            * MOA
            * (1.0 + arm);
        let move_s = self.get("speed")
            * if st == "prone" { 30.0 } else { 9.0 }
            * MOA
            * if self.get("ads") > 0.5 { 1.0 } else { 1.5 };
        self.set(
            "swayPitch",
            (bpitch
                + self.get("ouP")
                + pulse
                + trem * m::sin(self.get("tremPhase"))
                + move_s * m::sin(self.get("gaitPhase") * 2.0))
                * hip_f,
        );
        self.set(
            "swayYaw",
            (byaw
                + self.get("ouY")
                + trem * 0.7 * m::cos(self.get("tremPhase") * 1.13)
                + move_s * 0.6 * m::sin(self.get("gaitPhase")))
                * hip_f,
        );
        let kr: f64 = if self.flag("bipod") { 260.0 } else { 120.0 };
        let cr = 2.0 * kr.sqrt() * 1.05;
        self.set("recPitchV", self.get("recPitchV") + (-kr * self.get("recPitch") - cr * self.get("recPitchV")) * dt);
        self.set("recYawV", self.get("recYawV") + (-kr * self.get("recYaw") - cr * self.get("recYawV")) * dt);
        self.set("recPitch", self.get("recPitch") + self.get("recPitchV") * dt);
        self.set("recYaw", self.get("recYaw") + self.get("recYawV") * dt);
        self.set("shake", self.get("shake") * m::exp(-dt * 12.0));
        self.set("swayPitch", self.get("swayPitch") * self.get("swayScale"));
        self.set("swayYaw", self.get("swayYaw") * self.get("swayScale"));
        self.set("aimYaw", wrap(self.get("wYaw") + self.get("swayYaw") + self.get("recYaw")));
        self.set("aimPitch", self.get("wPitch") + self.get("swayPitch") + self.get("recPitch"));
        let st2 = if self.get("stanceT") < 1.0 { if self.get("eyeH") > 0.9 { "crouch" } else { "prone" } } else { &st };
        let lean_d = n(&data()["BODY"]["lean"], st2) * self.get("lean");
        let roll = n(&data()["BODY"]["leanRoll"], st2) * self.get("lean");
        let ads_e = self.get("ads") * self.get("ads") * (3.0 - 2.0 * self.get("ads"));
        self.set(
            "camYaw",
            wrap(
                lerp(self.get("yaw"), self.get("aimYaw"), ads_e)
                    + self.get("headYaw")
                    + self.get("recYaw") * 0.3 * (1.0 - ads_e),
            ),
        );
        self.set(
            "camPitch",
            lerp(self.get("pitch"), self.get("aimPitch"), ads_e)
                + self.get("headPitch")
                + self.get("recPitch") * 0.3 * (1.0 - ads_e),
        );
        let jitter = self.rng.next_f64();
        self.set("camRoll", -roll + self.get("shake") * (jitter - 0.5) * 0.02);
        let bob_k = 1.0 - 0.7 * ads_e;
        self.vs(
            "eye",
            "x",
            self.v("pos", "x")
                + (m::cos(self.get("yaw")) * lean_d)
                + m::cos(self.get("yaw")) * self.v("bob", "x") * bob_k,
        );
        self.vs(
            "eye",
            "z",
            self.v("pos", "z") + (-m::sin(self.get("yaw")) * lean_d)
                - m::sin(self.get("yaw")) * self.v("bob", "x") * bob_k,
        );
        self.vs(
            "eye",
            "y",
            self.v("pos", "y") + self.get("eyeH") - self.get("lean").abs() * 0.06 + self.v("bob", "y") * bob_k,
        );
        self.set(
            "canFire",
            self.get("lower") < 0.15
                && self.get("stanceT") >= 1.0
                && !self.flag("swimming")
                && !truth(&mods["unconscious"])
                && !(self.get("raiseT") > 0.0),
        );
        self.state["events"].clone()
    }
    pub fn recoil(&mut self, shot: &Value) {
        let k = n(&data()["RECOIL_STANCE"], s(&self.state, "stance"))
            * if self.flag("bipod") {
                0.35
            } else if self.flag("rested") {
                0.7
            } else {
                1.0
            }
            * (1.0 + 0.6 * arm(&self.state["mods"]))
            * (1.0 + 0.3 * (1.0 - self.get("ads")))
            * (1.0 + 0.2 * self.get("fatigue"));
        let dice = self.rng.next_f64();
        self.set("recPitchV", self.get("recPitchV") + n(shot, "J") * n(shot, "rise") * k * (0.85 + 0.3 * dice));
        let gauss = ballistics::gauss(&mut || self.rng.next_f64());
        self.set("recYawV", self.get("recYawV") + n(shot, "J") * n(shot, "riseYaw") * k * gauss);
        self.set(
            "pitch",
            self.get("pitch") + n(shot, "J") * n(shot, "rise") * k * 0.012 * if self.flag("bipod") { 0.3 } else { 1.0 },
        );
        self.set("shake", m::min(1.0, self.get("shake") + n(shot, "J") * 0.06));
    }
    pub fn pose(&self) -> Value {
        let mut o = json!({});
        for k in [
            "stance",
            "stanceFrom",
            "stanceTo",
            "stanceT",
            "eyeH",
            "speed",
            "gait",
            "gaitPhase",
            "lean",
            "ads",
            "lower",
            "yaw",
            "aimPitch",
            "headYaw",
            "headPitch",
            "bipod",
            "swimming",
        ] {
            o[k] = self.state[k].clone();
        }
        o["stepLength"] = step_length(
            self.get("speed"),
            if self.get("stanceT") < 1.0 { s(&self.state, "stanceTo") } else { s(&self.state, "stance") },
        )
        .into();
        o["aimYaw"] = wrap(self.get("aimYaw") - self.get("yaw")).into();
        let fx = -m::sin(self.get("yaw"));
        let fz = -m::cos(self.get("yaw"));
        let rx = m::cos(self.get("yaw"));
        let rz = -m::sin(self.get("yaw"));
        o["moveF"] = (self.v("vel", "x") * fx + self.v("vel", "z") * fz).into();
        o["moveR"] = (self.v("vel", "x") * rx + self.v("vel", "z") * rz).into();
        o["limp"] = leg(&self.state["mods"]).into();
        let mut breath = m::sin(self.get("breathPhase")) * self.get("breathDepth");
        breath *= num(&self.state, "_bA", 1.0);
        o["breath"] = breath.into();
        o["airborne"] = (!self.flag("onGround")).into();
        o
    }
}
