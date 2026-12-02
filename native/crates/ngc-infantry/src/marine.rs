//! groundwar/marine.js, the cheap kinematic body; no renderer and no war dependency.
use ngc_core::jsmath as m;
use serde_json::{Value, json};
use std::{f64::consts::PI, sync::OnceLock};
pub fn constants() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    &D.get_or_init(|| serde_json::from_str(include_str!("marine.data.json")).unwrap())["MARINE"]
}
#[path = "marine/hitvolume.rs"]
mod hitvolume;
pub use hitvolume::{BodyStance, HitVolume, SegmentHit, seg_hit};
const PARTS: [&str; 7] = ["head", "thorax", "stomach", "armL", "armR", "legL", "legR"];
#[derive(Clone, Debug)]
pub struct Marine {
    pub state: Value,
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn default_num(v: &Value, k: &str, d: f64) -> f64 {
    v[k].as_f64().unwrap_or(d)
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = (b - a) % (2.0 * PI);
    if d > PI {
        d -= 2.0 * PI;
    }
    if d < -PI {
        d += 2.0 * PI;
    }
    d
}
impl Marine {
    /// The JS stance clock, including NaN. In `state`, null marks an intentional NaN;
    /// a missing duration is JS `undefined`, which is NaN when used in arithmetic.
    /// Use these accessors rather than `as_f64().unwrap()` in host adapters.
    pub fn stance_t(&self) -> f64 {
        self.state["stanceT"].as_f64().unwrap_or(f64::NAN)
    }
    pub fn set_stance_t(&mut self, t: f64) {
        assert!(t.is_finite() || t.is_nan(), "stance clock must be finite or NaN");
        self.state["stanceT"] = t.into();
    }
    /// NaN when marine.js has never set `stanceDur` (or explicitly holds NaN).
    pub fn stance_dur(&self) -> f64 {
        self.state["stanceDur"].as_f64().unwrap_or(f64::NAN)
    }
    pub fn set_stance_dur(&mut self, duration: f64) {
        assert!(duration.is_finite() || duration.is_nan(), "stance duration must be finite or NaN");
        self.state["stanceDur"] = duration.into();
    }
    pub fn new(o: &Value, height: Option<&dyn Fn(f64, f64) -> f64>) -> Self {
        let role = o["role"].as_str().filter(|s| !s.is_empty()).unwrap_or("aar");
        let l = &constants()["LOAD"][role];
        let x = n(o, "x");
        let z = n(o, "z");
        Self {
            state: json!({"id":default_num(o,"id",0.0),"side":1,"kind":"marine","role":role,"seed":default_num(o,"seed",1.0),"x":x,"y":height.map(|h|h(x,z)).unwrap_or(0.0),"z":z,"yaw":n(o,"yaw"),"vx":0,"vz":0,"speed":0,"stance":"stand","stanceFrom":"stand","stanceTo":"stand","stanceT":1,"gait":0,"hp":constants()["HP"],"alive":true,"able":true,"wounded":0,"deadT":0,"why":"","mags":l["mags"],"rounds":18,"laws":l["laws"],"gl":l["gl"],"frags":l["frags"],"firedT":99,"fireKind":null,"events":[]}),
        }
    }
    fn get(&self, k: &str) -> f64 {
        match k {
            "stanceT" => self.stance_t(),
            "stanceDur" => self.stance_dur(),
            _ => n(&self.state, k),
        }
    }
    fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.state[k] = v.into();
    }
    fn event(&mut self, e: Value) {
        self.state["events"].as_array_mut().unwrap().push(e);
    }
    /// Plain owned hit-query input for a threaded world snapshot.
    pub fn hit_volume(&self) -> HitVolume {
        HitVolume::new(
            [self.get("x"), self.get("y"), self.get("z")],
            self.get("yaw"),
            self.state["stanceFrom"].as_str().unwrap(),
            self.state["stanceTo"].as_str().unwrap(),
            self.stance_t(),
            self.state["able"] != false,
        )
    }
    pub fn height(&self) -> f64 {
        self.hit_volume().height()
    }
    pub fn place(&mut self, x: f64, z: f64, yaw: f64, height: &dyn Fn(f64, f64) -> f64) {
        self.set("x", x);
        self.set("z", z);
        self.set("yaw", yaw);
        self.set("y", height(x, z));
        self.set("vx", 0);
        self.set("vz", 0);
    }
    pub fn seg_hit(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
        self.hit_volume().seg_hit(a, b, pad)
    }
    pub fn part_at(&self, p: [f64; 3]) -> &'static str {
        self.hit_volume().part_at(p)
    }
    pub fn hit(&mut self, h: &Value) -> Value {
        if self.state["alive"] == false {
            return json!({"part":null,"kia":false,"wia":false});
        }
        let mut part = h["part"].as_str().map(str::to_owned);
        if part.is_none() && !h["point"].is_null() {
            let p = &h["point"];
            part = Some(self.part_at([n(p, "x"), n(p, "y"), n(p, "z")]).into());
        }
        if h["kind"] == "blast" || part.is_none() {
            let k = if self.state["stanceTo"] == "prone" { 0.6 } else { 1.0 };
            for p in PARTS {
                self.state["hp"][p] =
                    m::max(0.0, n(&self.state["hp"], p) - n(h, "hp") * k / 7.0 * if p == "head" { 0.6 } else { 1.0 })
                        .into();
            }
            part = Some("blast".into());
        } else {
            let p = part.as_deref().unwrap();
            self.set("headN", self.get("headN") + if p == "head" { 1.0 } else { 0.0 });
            let x = m::sin(self.get("seed") * 7.13 + self.get("headN") * 31.7) * 9631.17;
            let glance = p == "head" && x - x.floor() < 0.4;
            self.state["hp"][p] =
                m::max(0.0, n(&self.state["hp"], p) - n(h, "hp") * if glance { 0.3 } else { 1.0 }).into();
        }
        let tot = PARTS.iter().fold(0.0, |s, p| s + n(&self.state["hp"], p)) / 440.0;
        let was_able = self.state["able"] == true;
        self.set("hits", self.get("hits") + 1.0);
        let x = m::sin(self.get("seed") * 12.9898 + self.get("hits") * 78.233) * 43758.5453;
        let roll = x - x.floor();
        let hp = &self.state["hp"];
        let trunk = n(hp, "thorax") <= 0.0 || n(hp, "stomach") <= 0.0;
        if trunk && self.state["trunkRolled"] != true {
            self.set("trunkRolled", true);
            self.set("trunkKia", roll < 0.3);
        }
        let hp = &self.state["hp"];
        if n(hp, "head") <= 0.0 || (trunk && (self.state["trunkKia"] == true || !was_able)) || tot < 0.3 {
            self.set("alive", false);
            self.set("able", false);
            self.set("why", h["why"].as_str().unwrap_or(""));
            self.event(json!({"e":"kia","part":part}));
            return json!({"part":part,"kia":true,"wia":false});
        }
        if trunk || n(hp, "legL") <= 0.0 || n(hp, "legR") <= 0.0 || n(hp, "armR") <= 0.0 || tot < 0.55 {
            self.set("able", false);
            self.event(json!({"e":"wia","part":part}));
            return json!({"part":part,"kia":false,"wia":was_able});
        }
        self.set("wounded", 1.0 - tot);
        self.event(json!({"e":"hit","part":part}));
        json!({"part":part,"kia":false,"wia":false})
    }
    pub fn step(
        &mut self,
        dt: f64,
        c: &Value,
        height: &dyn Fn(f64, f64) -> f64,
        water: Option<&dyn Fn(f64, f64) -> bool>,
    ) -> Value {
        self.set("events", json!([]));
        self.set("firedT", self.get("firedT") + dt);
        if self.state["alive"] == false {
            self.set("deadT", self.get("deadT") + dt);
            self.set("vx", 0);
            self.set("vz", 0);
            self.set("speed", 0);
            self.set("y", height(self.get("x"), self.get("z")));
            return self.state["events"].clone();
        }
        let want = if self.state["able"] == true {
            c["stance"].as_str().filter(|s| !s.is_empty()).unwrap_or("stand")
        } else if c["crawl"] == "walk" {
            "stand"
        } else {
            "prone"
        };
        if self.state["stanceTo"] != want && self.get("stanceT") >= 1.0 {
            let from = self.state["stanceTo"].clone();
            let key = format!("{}>{want}", from.as_str().unwrap());
            self.set("stanceFrom", from);
            self.set("stanceTo", want);
            self.set("stanceT", 0);
            self.set("stanceDur", constants()["STANCE_T"][&key].as_f64().unwrap_or(0.6));
            self.event(json!({"e":"stance","to":want}));
        }
        if self.get("stanceT") < 1.0 {
            // JS DEFECT carried: groundsim copies a rich soldier's stanceT into a
            // fresh body without setting stanceDur. dt / undefined makes NaN;
            // later comparisons with that clock are false, freezing its stance.
            self.set("stanceT", m::min(1.0, self.get("stanceT") + dt / self.get("stanceDur")));
            if self.get("stanceT") >= 1.0 {
                self.set("stance", self.state["stanceTo"].clone());
            }
        }
        let st = if self.get("stanceT") < 1.0 { "moving" } else { self.state["stance"].as_str().unwrap() }.to_owned();
        let mut vmax = match st.as_str() {
            "prone" => 0.5,
            "crouch" => 1.4,
            "moving" => 0.6,
            _ => 4.5,
        };
        if self.state["able"] == false {
            vmax = if c["crawl"] == "walk" {
                1.0
            } else if c["crawl"] == true || c["crawl"].as_str().is_some_and(|s| !s.is_empty()) {
                0.3
            } else {
                0.0
            };
        }
        vmax *= 1.0 - 0.5 * self.get("wounded");
        let mut vx = n(c, "vx");
        let mut vz = n(c, "vz");
        let vl = m::hypot2(vx, vz);
        if vl > 0.05 {
            let ux = vx / vl;
            let uz = vz / vl;
            let gx = height(self.get("x") + ux, self.get("z") + uz) - height(self.get("x") - ux, self.get("z") - uz);
            let grade = gx / 2.0;
            let tob = m::min(1.0, m::exp(-3.5 * (grade + 0.05).abs()) / m::exp(-3.5 * 0.05));
            if water.is_some_and(|w| w(self.get("x") + ux * 1.5, self.get("z") + uz * 1.5)) {
                vmax = 0.0;
            }
            if vl > vmax {
                vx = ux * vmax;
                vz = uz * vmax;
            }
            vx *= tob;
            vz *= tob;
        }
        let dvx = vx - self.get("vx");
        let dvz = vz - self.get("vz");
        let dl = m::hypot2(dvx, dvz);
        let am = 3.5 * dt * if dl > 0.0 && vl < 0.05 { 1.6 } else { 1.0 };
        if dl > am {
            self.set("vx", self.get("vx") + dvx / dl * am);
            self.set("vz", self.get("vz") + dvz / dl * am);
        } else {
            self.set("vx", vx);
            self.set("vz", vz);
        }
        self.set("x", self.get("x") + self.get("vx") * dt);
        self.set("z", self.get("z") + self.get("vz") * dt);
        self.set("speed", m::hypot2(self.get("vx"), self.get("vz")));
        self.set("y", height(self.get("x"), self.get("z")));
        let face = c["face"].as_f64().unwrap_or_else(|| {
            if self.get("speed") > 0.3 { m::atan2(-self.get("vx"), -self.get("vz")) } else { self.get("yaw") }
        });
        self.set("yaw", self.get("yaw") + clamp(ang_diff(self.get("yaw"), face), -4.5 * dt, 4.5 * dt));
        self.set(
            "gait",
            self.get("gait")
                + dt * if self.get("speed") < 0.1 {
                    0.0
                } else if st == "prone" {
                    3.2
                } else {
                    2.0 * PI * if self.get("speed") < 2.0 { 1.85 } else { 2.6 } * 0.5
                },
        );
        self.state["events"].clone()
    }
}
pub fn seg_cyl(a: [f64; 3], b: [f64; 3], cx: f64, cz: f64, r: f64, y0: f64, y1: f64) -> f64 {
    let [ax, ay, az] = a;
    let [bx, by, bz] = b;
    let dx = bx - ax;
    let dz = bz - az;
    let fx = ax - cx;
    let fz = az - cz;
    let a = dx * dx + dz * dz;
    let b = 2.0 * (fx * dx + fz * dz);
    let c = fx * fx + fz * fz - r * r;
    let (mut t0, mut t1);
    if a < 1e-9 {
        if c > 0.0 {
            return -1.0;
        }
        t0 = 0.0;
        t1 = 1.0;
    } else {
        let d = b * b - 4.0 * a * c;
        if d < 0.0 {
            return -1.0;
        }
        let s = d.sqrt();
        t0 = (-b - s) / (2.0 * a);
        t1 = (-b + s) / (2.0 * a);
    }
    t0 = m::max(0.0, t0);
    t1 = m::min(1.0, t1);
    if t0 > t1 {
        return -1.0;
    }
    let ya = ay + (by - ay) * t0;
    let yb = ay + (by - ay) * t1;
    if ya >= y0 && ya <= y1 {
        return t0;
    }
    if (ya < y0 && yb < y0) || (ya > y1 && yb > y1) {
        return -1.0;
    }
    let yt = if ya < y0 { y0 } else { y1 };
    let d = yb - ya;
    let t = t0 + (t1 - t0) * (yt - ya) / if d != 0.0 { d } else { 1e-9 };
    if t >= t0 && t <= t1 { t } else { -1.0 }
}
pub fn seg_capsule(a: [f64; 3], b: [f64; 3], p: [f64; 3], q: [f64; 3], r: f64) -> f64 {
    let [ax, ay, az] = a;
    let [bx, by, bz] = b;
    let [px, py, pz] = p;
    let [qx, qy, qz] = q;
    let ux = bx - ax;
    let uy = by - ay;
    let uz = bz - az;
    let vx = qx - px;
    let vy = qy - py;
    let vz = qz - pz;
    let wx = ax - px;
    let wy = ay - py;
    let wz = az - pz;
    let a = ux * ux + uy * uy + uz * uz;
    let b = ux * vx + uy * vy + uz * vz;
    let c = vx * vx + vy * vy + vz * vz;
    let d = ux * wx + uy * wy + uz * wz;
    let e = vx * wx + vy * wy + vz * wz;
    let det = a * c - b * b;
    let mut s = if det > 1e-9 { clamp((b * e - c * d) / det, 0.0, 1.0) } else { 0.0 };
    let t = if c > 1e-9 { clamp((b * s + e) / c, 0.0, 1.0) } else { 0.0 };
    s = if a > 1e-9 { clamp((b * t - d) / a, 0.0, 1.0) } else { 0.0 };
    let cx = ax + ux * s - (px + vx * t);
    let cy = ay + uy * s - (py + vy * t);
    let cz = az + uz * s - (pz + vz * t);
    let dist = m::hypot3(cx, cy, cz);
    if dist > r {
        return -1.0;
    }
    let l = a.sqrt();
    let l = if l != 0.0 { l } else { 1.0 };
    let back = m::max(0.0, r * r - dist * dist).sqrt() / l;
    m::max(0.0, s - back)
}
