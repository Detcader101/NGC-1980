//! viewmodel.js's FIG placement, motion, recoil and landing rules. Geometry/effect lifecycle is separate.
use super::ViewEvent;
use crate::{
    animation::{self, Spring},
    rifleman::Rifleman,
    weapons,
};
use ngc_core::{
    jsmath as m,
    three::{Euler, Order, Quaternion, Vector3},
};
use serde_json::Value;
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn wrap(a: f64) -> f64 {
    ((a + std::f64::consts::PI) % std::f64::consts::TAU + std::f64::consts::TAU) % std::f64::consts::TAU
        - std::f64::consts::PI
}
#[derive(Clone, Debug)]
pub struct PlacementState {
    pub t: f64,
    pub kick: [Spring; 2],
    pub lag: [Spring; 2],
    pub gait: Spring,
    pub land: Spring,
    pub side: Spring,
    pub forward: Spring,
    pub idle: f64,
    pub flash_t: f64,
    pub bolt_t: f64,
    pub swap_y: f64,
    pub last_yaw: Option<f64>,
    pub last_pitch: Option<f64>,
    pub idle_time: Option<f64>,
    pub flash_pending: bool,
    pub shots: u64,
    pub landings: u64,
}
impl Default for PlacementState {
    fn default() -> Self {
        let zero = Spring { position: 0.0, velocity: 0.0 };
        Self {
            t: 0.0,
            kick: [zero; 2],
            lag: [zero; 2],
            gait: zero,
            land: zero,
            side: zero,
            forward: zero,
            idle: 0.0,
            flash_t: 0.0,
            bolt_t: 0.0,
            swap_y: 0.0,
            last_yaw: None,
            last_pitch: None,
            idle_time: None,
            flash_pending: false,
            shots: 0,
            landings: 0,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Placement {
    pub values: [f64; 6],
    pub position: Vector3,
    pub quaternion: Quaternion,
    /// Brass requests, in source order, before placement and hand fitting. The retained presentation host supplies models/RNG.
    pub brass: Vec<&'static str>,
}
impl PlacementState {
    /// `events` is the already-filtered queue drained by EventQueue::take. No gameplay state is changed.
    pub fn step(&mut self, dt: f64, r: &Rifleman, cls: &str, sight: &Value, events: &[ViewEvent]) -> Placement {
        self.step_with_sight_profile(dt, r, cls, sight, events, super::SightProfile::Source)
    }
    /// NativeAligned targets the deployed sight landmarks. Viewmodel::update also deploys/calibrates
    /// the actual M60/M203 parts; a standalone action host must apply those presentation part rotations too.
    pub fn step_with_sight_profile(
        &mut self,
        dt: f64,
        r: &Rifleman,
        cls: &str,
        sight: &Value,
        events: &[ViewEvent],
        profile: super::SightProfile,
    ) -> Placement {
        let dt = if dt.is_finite() { m::max(0.0, dt) } else { 0.0 };
        self.t += dt;
        let s = &r.soldier.state;
        let w = r.cur().expect("placement requires a current weapon");
        let sw = &r.state["swap"];
        self.swap_y = if !sw.is_null() {
            if sw["phase"] == "in" {
                1.0 - clamp((n(sw, "t") - n(sw, "outDur")) / m::max(0.01, n(sw, "dur") - n(sw, "outDur")), 0.0, 1.0)
            } else {
                clamp(n(sw, "t") / m::max(0.01, n(sw, "outDur")), 0.0, 1.0)
            }
        } else {
            m::max(0.0, self.swap_y - dt * 4.0)
        };
        let mut brass = vec![];
        for e in events {
            let ev = &e["ev"];
            if ev["e"] == "land" {
                self.land.velocity -= clamp(n(ev, "v").abs() * 0.035, 0.03, 0.32);
                self.landings += 1;
                continue;
            }
            self.shots += 1;
            let key = e["weapon"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| ev["w"].as_str().filter(|s| !s.is_empty()))
                .unwrap_or_else(|| w.state["key"].as_str().unwrap());
            if key != w.state["key"].as_str().unwrap() {
                continue;
            }
            let def = weapons::definition(key);
            let cls = def["cls"].as_str().unwrap();
            let k = match cls {
                "mg" => 0.72,
                "pistol" => 1.4,
                "gl" => 1.7,
                "law" => 0.35,
                _ => 1.0,
            };
            self.kick[0].velocity += 0.65 * k * if s["bipod"] == true { 0.6 } else { 1.0 };
            self.kick[1].velocity += 0.95 * k * if cls == "pistol" { 1.6 } else { 1.0 };
            self.flash_t = if cls == "gl" { 0.02 } else { 0.045 };
            self.bolt_t = 0.05;
            self.flash_pending = cls != "law";
            if cls != "gl" && cls != "law" {
                brass.push(if cls == "mg" {
                    "case762"
                } else if cls == "pistol" {
                    "case45"
                } else {
                    "case556"
                });
            }
        }
        animation::step_spring(&mut self.kick[0], 0.0, 26.0, 0.82, dt);
        animation::step_spring(&mut self.kick[1], 0.0, 24.0, 0.78, dt);
        animation::step_spring(&mut self.land, 0.0, 18.0, 0.65, dt);
        self.flash_t -= dt;
        self.bolt_t -= dt;
        let gl = cls == "gl";
        let ads = n(s, "ads");
        let ads_e = smooth(ads);
        let prone = lerp(
            if s["stanceFrom"] == "prone" { 1.0 } else { 0.0 },
            if s["stanceTo"] == "prone" { 1.0 } else { 0.0 },
            animation::ease_pose(n(s, "stanceT")),
        );
        let hip = match cls {
            "gl" => [0.09, -0.085, -0.27, 0.04, 0.08, -0.1],
            "mg" => [0.14, -0.16, -0.22, 0.05, 0.06, 0.0],
            "pistol" => [0.06, -0.15, -0.36, 0.0, 0.035, 0.0],
            "law" => [0.11, -0.03, -0.03, 0.0, 0.03, 0.0],
            _ => [0.115, -0.13, -0.2, 0.02, 0.06, 0.0],
        };
        let prone_hip = match cls {
            "mg" => [0.08, -0.12, -0.16, 0.0, 0.03, 0.0],
            "pistol" => [0.05, -0.12, -0.36, 0.0, 0.03, 0.0],
            "law" => [0.1, -0.03, -0.03, 0.0, 0.03, 0.0],
            _ => [0.07, -0.085, -0.15, 0.0, 0.04, 0.0],
        };
        let sprint = match cls {
            "mg" => [0.1, -0.32, -0.2, 0.3, 1.0, -0.5],
            "pistol" => [0.12, -0.3, -0.22, -1.0, 0.1, 0.0],
            "law" => [0.16, -0.12, 0.02, 0.15, 0.1, 0.05],
            _ => [0.03, -0.24, -0.26, 0.45, 0.95, -0.55],
        };
        let low = animation::ease_pose(n(s, "lower"));
        let er = n(sight, "eyeRelief");
        let mut ap = [0.0, 0.0, -er, 0.0, 0.0, 0.0];
        if gl && !sight["quad"].is_null() {
            let rear = &sight["quad"]["rear"];
            ap =
                [-rear[0].as_f64().unwrap(), -rear[1].as_f64().unwrap(), -er - 0.02, w.sight_elevation(None), 0.0, 0.0];
        }
        let dyaw = wrap(n(s, "aimYaw") - n(s, "camYaw"));
        let dp = n(s, "aimPitch") - n(s, "camPitch");
        if profile == super::SightProfile::NativeAligned {
            if let Some(line) = super::SightLine::for_class(cls, sight, if gl { w.sight_elevation(None) } else { 0.0 })
            {
                ap = line.values(dyaw, dp);
            }
        }
        let mut p = [0.0; 6];
        for i in 0..6 {
            p[i] = lerp(lerp(lerp(hip[i], prone_hip[i], prone), ap[i], ads_e), sprint[i], low);
        }
        let mass: f64 = if cls == "mg" {
            1.45
        } else if cls == "pistol" {
            0.7
        } else {
            1.0
        };
        let mut ry = 0.0;
        let mut rp = 0.0;
        if let Some(last) = self.last_yaw.filter(|_| dt > 0.0) {
            ry = wrap(n(s, "camYaw") - last) / dt;
            rp = (n(s, "camPitch") - self.last_pitch.unwrap()) / dt;
        }
        animation::step_spring(&mut self.lag[0], clamp(-ry * 0.012, -0.05, 0.05) * mass, 14.0 / mass.sqrt(), 1.0, dt);
        animation::step_spring(&mut self.lag[1], clamp(-rp * 0.012, -0.05, 0.05) * mass, 14.0 / mass.sqrt(), 1.0, dt);
        self.last_yaw = Some(n(s, "camYaw"));
        self.last_pitch = Some(n(s, "camPitch"));
        let free = 1.0 - ads_e;
        let gait = match s["gait"].as_str().unwrap_or("") {
            "idle" => 0.0,
            "sprint" => 2.2,
            "run" => 1.4,
            _ => 0.8,
        };
        animation::step_spring(&mut self.gait, gait, 15.0, 1.0, dt);
        let lateral = n(&s["vel"], "x") * m::cos(n(s, "yaw")) - n(&s["vel"], "z") * m::sin(n(s, "yaw"));
        let forward = -n(&s["vel"], "x") * m::sin(n(s, "yaw")) - n(&s["vel"], "z") * m::cos(n(s, "yaw"));
        animation::step_spring(&mut self.side, clamp(-lateral * 0.003, -0.012, 0.012), 13.0 / mass.sqrt(), 0.85, dt);
        animation::step_spring(&mut self.forward, clamp(-forward * 0.0018, -0.012, 0.012), 15.0 / mass.sqrt(), 0.8, dt);
        let bob = free * (1.0 - 0.5 * prone);
        let ph = n(s, "gaitPhase");
        let gm = self.gait.position;
        p[0] += m::sin(ph) * 0.006 * gm * bob + (self.lag[0].position * 0.4 + self.side.position) * free;
        p[1] += -(0.5 + 0.5 * m::cos(ph * 2.0)) * 0.008 * gm * bob + self.lag[1].position * 0.4 * free;
        p[1] += m::sin(n(s, "breathPhase")) * 0.0012 * free * (0.5 + n(s, "breathDepth"));
        p[4] += dyaw + (self.lag[0].position * 1.2 + self.side.position * 1.8) * free + m::sin(ph) * 0.01 * gm * bob;
        p[3] += dp + (self.lag[1].position * 1.2 + self.forward.position * 1.8) * free;
        p[5] += (-self.lag[0].position * 0.8 + self.side.position * 2.5) * free + m::sin(ph) * 0.015 * gm * bob;
        self.idle_time =
            Some(if w.state["act"].is_null() && sw.is_null() && n(s, "speed") < 0.15 && s["sprinting"] != true {
                self.idle_time.unwrap_or(0.0) + dt
            } else {
                0.0
            });
        self.idle = animation::active_idle(self.idle_time.unwrap()) * free * (1.0 - low);
        p[0] += self.idle * -0.0028;
        p[1] += self.idle * 0.002;
        p[3] += self.idle * 0.006;
        p[5] -= self.idle * 0.012;
        p[1] += self.land.position * (1.0 - 0.8 * ads_e);
        p[3] -= self.land.position * 0.65 * (1.0 - 0.8 * ads_e);
        p[5] += n(s, "lean") * 0.05 * (1.0 - ads_e);
        p[2] += self.kick[0].position;
        p[3] += self.kick[1].position;
        p[1] -= self.swap_y * 0.4;
        p[3] -= self.swap_y * 1.0;
        Placement {
            values: p,
            position: Vector3::new(p[0], p[1], p[2]),
            quaternion: Quaternion::from_euler(Euler::new(p[3], p[4], p[5], Order::YXZ)),
            brass,
        }
    }
    pub fn rendered(&mut self) {
        self.flash_pending = false;
    }
    pub fn reset(&mut self) {
        let shots = self.shots;
        let landings = self.landings;
        *self = Self { shots, landings, idle_time: Some(0.0), ..Self::default() };
    }
    pub fn fov(base: f64, ads: f64) -> f64 {
        base / (1.0 + 0.18 * smooth(ads))
    }
}
