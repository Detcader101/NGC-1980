//! game/js/units/armor/armordriver.js: an AI driver for the tracked vehicles. It turns a goal (a point, a route, a
//! reverse) into the driver inputs a player gives (accelerator, brake, T-bar / laterals, range, parking brake): pure
//! pursuit with a yaw-rate steering loop, a speed controller, obstacle avoidance from the env's obstacle list, and the
//! jam handling (back off a growing distance, go round with a growing offset). Expression by expression.

use super::trackfm::{TrackEnv, TrackSim};
use ngc_core::jsmath;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
fn wrap(a: f64) -> f64 {
    jsmath::atan2(jsmath::sin(a), jsmath::cos(a))
}

/// The driver's controls (`inp`).
#[derive(Clone, Debug, PartialEq)]
pub struct DriveInput {
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    pub range: &'static str,
    pub park: bool,
}

/// The obstacle the driver last fought (`D.jam`).
#[derive(Clone, Debug, PartialEq)]
pub struct Jam {
    pub id: String,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub side: f64,
    pub t: f64,
    pub d: f64,
}

/// `createTrackDriver(V, opt)` options.
#[derive(Clone, Debug, Default)]
pub struct DriverOpts {
    pub fwd: Option<&'static str>,
    pub low: Option<&'static str>,
    pub pivot: Option<bool>,
    pub half_l: Option<f64>,
    pub half_w: Option<f64>,
    pub self_id: Option<String>,
    /// `opt.push`: the force the hull can push trees over with
    pub push: Option<f64>,
}

/// `createTrackDriver(V, opt)`. The env (`opt.env`) is passed to `update`.
#[derive(Clone, Debug)]
pub struct TrackDriver {
    pub fwd: &'static str,
    pub low_r: &'static str,
    pub pivot: bool,
    pub hl: f64,
    pub hw: f64,
    pub rev_same: bool,
    pub self_id: Option<String>,
    pub push: Option<f64>,
    pub inp: DriveInput,
    /// 'idle' | 'driving' | 'arrived' | 'stuck'
    pub state: &'static str,
    pub route: Option<Vec<[f64; 2]>>,
    pub i: usize,
    pub speed: f64,
    pub arrive: f64,
    pub loop_: bool,
    pub dist: f64,
    pub err: f64,
    pub ve: f64,
    pub stuck_t: f64,
    pub back_t: f64,
    pub tries: f64,
    pub rev: f64,
    pub off: f64,
    pub jam: Option<Jam>,
    pub jams: f64,
    pub halt: bool,
    pub prog_t: f64,
    pub best: f64,
    /// `D.low` (undefined until the first forward speed command)
    pub low: Option<bool>,
    pub jam_togo: Option<f64>,
    pub back_d: f64,
    pub back_from: Option<[f64; 2]>,
    pub back_steer: f64,
    pub rev_from: [f64; 3],
    pub avoiding: Option<String>,
    pub avoid_t: f64,
}

const MAX_TRIES: f64 = 12.0;

impl TrackDriver {
    pub fn new(fm: &TrackSim, opt: DriverOpts) -> TrackDriver {
        let x = &fm.p.trans;
        let has = |n: &str| x.range(n).is_some();
        let fwd = opt.fwd.unwrap_or_else(|| {
            if has("H") {
                "H"
            } else if has("1-3") {
                "1-3"
            } else {
                x.ranges.iter().find(|r| r.name != "R" && r.name != "N").map_or("N", |r| r.name)
            }
        });
        let low_r = opt.low.unwrap_or(if has("L") {
            "L"
        } else if has("1-2") {
            "1-2"
        } else {
            fwd
        });
        TrackDriver {
            fwd,
            low_r,
            pivot: opt.pivot.unwrap_or(has("L")),
            hl: opt.half_l.filter(|v| *v != 0.0).unwrap_or(3.5),
            hw: opt.half_w.filter(|v| *v != 0.0).unwrap_or(1.8),
            rev_same: x.steer.ref_input,
            self_id: opt.self_id,
            push: opt.push,
            inp: DriveInput { throttle: 0.0, brake: 0.0, steer: 0.0, range: "N", park: true },
            state: "idle",
            route: None,
            i: 0,
            speed: 6.0,
            arrive: 3.0,
            loop_: false,
            dist: 0.0,
            err: 0.0,
            ve: 0.0,
            stuck_t: 0.0,
            back_t: 0.0,
            tries: 0.0,
            rev: 0.0,
            off: 0.0,
            jam: None,
            jams: 0.0,
            halt: false,
            prog_t: 0.0,
            best: f64::INFINITY,
            low: None,
            jam_togo: None,
            back_d: f64::NAN,
            back_from: None,
            back_steer: f64::NAN,
            rev_from: [0.0; 3],
            avoiding: None,
            avoid_t: f64::NAN,
        }
    }
    pub fn go_to(&mut self, x: f64, z: f64, speed: Option<f64>, arrive: Option<f64>, loop_: bool) {
        self.follow(vec![[x, z]], speed, arrive, loop_);
    }
    pub fn follow(&mut self, pts: Vec<[f64; 2]>, speed: Option<f64>, arrive: Option<f64>, loop_: bool) {
        self.route = Some(pts);
        self.i = 0;
        self.speed = speed.unwrap_or(6.0);
        self.arrive = arrive.unwrap_or(3.0);
        self.loop_ = loop_;
        self.state = "driving";
        self.stuck_t = 0.0;
        self.back_t = 0.0;
        self.tries = 0.0;
        self.ve = 0.0;
        self.rev = 0.0;
        self.off = 0.0;
        self.jam = None;
        self.jams = 0.0;
        self.halt = false;
        self.prog_t = 0.0;
        self.best = f64::INFINITY;
    }
    pub fn reverse(&mut self, fm: &TrackSim, m: f64, speed: Option<f64>) {
        self.rev = m;
        self.rev_from = fm.origin();
        self.speed = speed.unwrap_or(2.0);
        self.state = "driving";
        self.route = None;
    }
    pub fn stop(&mut self) {
        self.route = None;
        self.rev = 0.0;
        self.state = "arrived";
    }
    pub fn hold(&mut self) {
        self.route = None;
        self.rev = 0.0;
        self.state = "idle";
    }

    fn skip(&self, id: &str, break_n: Option<f64>) -> bool {
        if let (Some(b), Some(p)) = (break_n.filter(|b| *b != 0.0), self.push.filter(|p| *p != 0.0)) {
            if b < p {
                return true;
            }
        }
        let _ = id;
        false
    }
    fn is_self(&self, id: &str) -> bool {
        id.starts_with(&format!("craft:{}", self.self_id.as_deref().filter(|s| !s.is_empty()).unwrap_or("-")))
    }

    fn jam_obstacle(&self, env: Option<&mut dyn TrackEnv>, p: &[f64; 3], fx: f64, fz: f64) -> Option<Jam> {
        let env = env?;
        if !env.has_obstacles() {
            return None;
        }
        let mut best: Option<Jam> = None;
        for o in env.obstacles(p[0], p[2], self.hl + 4.0) {
            if self.is_self(&o.id) {
                continue;
            }
            if self.skip(&o.id, o.break_n) {
                continue;
            }
            let r = if o.cyl { o.r } else { jsmath::max(o.hx, o.hz) * 0.85 };
            let ox = o.x - p[0];
            let oz = o.z - p[2];
            let t = ox * fx + oz * fz;
            let side = ox * fz - oz * fx;
            if t < -self.hl * 0.5 || t > self.hl + r + 1.5 || side.abs() > self.hw + r + 1.0 {
                continue;
            }
            let d = jsmath::hypot2(ox, oz) - r;
            if best.as_ref().is_none_or(|b| d < b.d) {
                best = Some(Jam { id: o.id.clone(), x: o.x, z: o.z, r, side, t, d });
            }
        }
        best
    }

    fn unstick(&mut self, env: Option<&mut dyn TrackEnv>, p: &[f64; 3], fx: f64, fz: f64, steer: f64, climbing: bool) {
        let j = self.jam_obstacle(env, p, fx, fz);
        self.tries += 1.0;
        self.jams += 1.0;
        self.stuck_t = 0.0;
        self.prog_t = 0.0;
        self.jam = j.clone();
        if self.tries > MAX_TRIES {
            self.state = "stuck";
            return;
        }
        self.off = jsmath::min(6.0, self.tries * 1.4);
        self.jam_togo = Some(self.dist);
        let back = jsmath::min(10.0, 4.0 + (self.tries - 1.0) * 1.5);
        if climbing && j.is_none() {
            self.back_t = 0.0;
            return;
        }
        self.back_t = if climbing { 2.5 } else { 3.0 + back / 1.8 };
        self.back_d = if climbing { 2.0 } else { back };
        self.back_from = Some([p[0], p[2]]);
        let s = match &j {
            Some(j) => {
                let sd = if j.side != 0.0 && !j.side.is_nan() { j.side } else { 1.0 };
                jsmath::sign(sd)
            }
            None => {
                if steer > 0.0 {
                    -1.0
                } else {
                    1.0
                }
            }
        };
        self.back_steer = clamp(s * 0.6 * (if self.rev_same { 1.0 } else { -1.0 }), -1.0, 1.0);
    }

    fn speed_to(&mut self, fm: &TrackSim, want: f64, dt: f64) {
        let v = fm.out.fwd;
        let e = want.abs() - v.abs();
        self.ve = clamp(self.ve + e * dt * 0.25, -0.3, 0.6);
        if want.abs() < 0.05 {
            self.inp.throttle = 0.0;
            self.inp.brake = if v.abs() > 0.3 { 1.0 } else { 0.6 };
            return;
        }
        let sv = jsmath::sign(v);
        if sv != 0.0 && !sv.is_nan() && sv != jsmath::sign(want) && v.abs() > 0.4 {
            self.inp.throttle = 0.0;
            self.inp.brake = 1.0;
            return;
        }
        if want >= 0.0 {
            self.low = Some(if self.low == Some(true) {
                !(fm.out.pitch < 0.04 && fm.out.fwd.abs() > 5.0)
            } else {
                (fm.out.pitch > 0.08 && fm.out.fwd.abs() < 4.0) || self.tries > 0.0
            });
        }
        self.inp.range = if want < 0.0 {
            "R"
        } else if self.low == Some(true) {
            self.low_r
        } else {
            self.fwd
        };
        self.inp.throttle = clamp(0.35 + 0.18 * e + self.ve, 0.0, 1.0);
        self.inp.brake = if e < -1.2 { clamp(-e * 0.25, 0.0, 0.8) } else { 0.0 };
    }

    /// `D.update(dt)`: the inputs for this frame (before V.step).
    pub fn update(&mut self, fm: &TrackSim, mut env: Option<&mut dyn TrackEnv>, dt: f64) -> DriveInput {
        self.inp.steer = 0.0;
        if self.state == "idle" || self.state == "arrived" || self.state == "stuck" {
            self.speed_to(fm, 0.0, dt);
            if fm.out.fwd.abs() < 0.4 {
                self.inp.park = true;
                self.inp.range = "N";
                self.inp.brake = 0.0;
            }
            return self.inp.clone();
        }
        if !fm.eng.running {
            self.inp.throttle = 0.0;
            self.inp.brake = 1.0;
            self.inp.park = true;
            self.inp.range = "N";
            return self.inp.clone();
        }
        self.inp.park = false;
        let p = fm.origin();
        let hd = fm.out.heading;
        let fx = -jsmath::sin(hd);
        let fz = -jsmath::cos(hd);
        let v = fm.out.fwd;
        if self.back_t > 0.0 {
            self.back_t -= dt;
            self.speed_to(fm, -1.8, dt);
            self.inp.steer = self.back_steer;
            let gone = match self.back_from {
                Some(b) => jsmath::hypot2(p[0] - b[0], p[2] - b[1]),
                None => 0.0,
            };
            let bd = if self.back_d != 0.0 && !self.back_d.is_nan() { self.back_d } else { 4.0 };
            if self.back_t <= 0.0 || gone >= bd {
                self.back_t = 0.0;
                self.stuck_t = 0.0;
                self.prog_t = 0.0;
                self.ve = 0.0;
                self.best = f64::INFINITY;
            }
            return self.inp.clone();
        }
        if self.halt {
            self.speed_to(fm, 0.0, dt);
            if v.abs() < 0.4 {
                self.stop();
                return self.update(fm, env, dt);
            }
            return self.inp.clone();
        }
        if self.rev > 0.0 {
            let gone = jsmath::hypot2(p[0] - self.rev_from[0], p[2] - self.rev_from[2]);
            if gone >= self.rev {
                self.rev = 0.0;
                self.stop();
                self.speed_to(fm, 0.0, dt);
                return self.inp.clone();
            }
            let sp = self.speed;
            self.speed_to(fm, -sp, dt);
            return self.inp.clone();
        }
        let Some(route) = self.route.clone().filter(|r| !r.is_empty()) else {
            self.stop();
            return self.update(fm, env, dt);
        };
        let [mut tx, mut tz] = route[self.i];
        let mut dist = jsmath::hypot2(tx - p[0], tz - p[2]);
        let last = self.i == route.len() - 1;
        if !last && dist < jsmath::max(6.0, v.abs() * 1.6) {
            self.i += 1;
            [tx, tz] = route[self.i];
            dist = jsmath::hypot2(tx - p[0], tz - p[2]);
        }
        if last && dist < self.arrive {
            if self.loop_ {
                self.i = 0;
            } else {
                self.halt = true;
                return self.update(fm, env, dt);
            }
        }
        let mut togo = dist;
        for k in self.i..route.len() - 1 {
            togo += jsmath::hypot2(route[k + 1][0] - route[k][0], route[k + 1][1] - route[k][1]);
        }
        self.dist = togo;
        if togo < self.best - 0.6 {
            self.best = togo;
            self.prog_t = 0.0;
        }
        if self.jam.is_some() && self.jam_togo.is_some_and(|jt| togo < jt - 12.0) {
            self.tries = 0.0;
            self.off = 0.0;
            self.jam = None;
        }
        if let Some(env) = env.as_deref_mut().filter(|e| e.has_obstacles()) {
            let lx = tx - p[0];
            let lz = tz - p[2];
            let l = {
                let h = jsmath::hypot2(lx, lz);
                if h != 0.0 && !h.is_nan() { h } else { 1.0 }
            };
            let ux = lx / l;
            let uz = lz / l;
            let hw = self.hw;
            struct W {
                t: f64,
                side: f64,
                need: f64,
                id: String,
            }
            let mut worst: Option<W> = None;
            for o in env.obstacles(p[0], p[2], jsmath::min(l, 30.0) + self.hl) {
                if self.skip(&o.id, o.break_n) {
                    continue;
                }
                if self.is_self(&o.id) {
                    continue;
                }
                let r = if o.cyl { o.r } else { jsmath::max(o.hx, o.hz) * 0.85 };
                let ox = o.x - p[0];
                let oz = o.z - p[2];
                let t = ox * ux + oz * uz;
                if t < -self.hl || t > jsmath::min(l + r, 25.0) {
                    continue;
                }
                let jammed = self.jam.as_ref().is_some_and(|j| j.id == o.id);
                let side = ox * uz - oz * ux;
                let need = r + hw + 0.7 + (if jammed { self.off } else { jsmath::min(self.off, 1.4) });
                if side.abs() < need && worst.as_ref().is_none_or(|w| t.abs() < w.t.abs()) {
                    worst = Some(W { t, side, need, id: o.id.clone() });
                }
            }
            if let Some(w) = worst {
                let s = if w.side > 0.0 { -1.0 } else { 1.0 };
                let ta = jsmath::max(w.t, self.hl + 3.0);
                let ax = p[0] + ux * ta;
                let az = p[2] + uz * ta;
                let lat = w.side + w.need * s;
                tx = ax + uz * lat;
                tz = az - ux * lat;
                self.avoiding = Some(w.id);
                self.avoid_t = w.t;
            } else {
                self.avoiding = None;
            }
        }
        let want = jsmath::atan2(-(tx - p[0]), -(tz - p[2]));
        let err = wrap(want - hd);
        self.err = err;
        let mut vs = self.speed * jsmath::max(0.15, jsmath::pow(jsmath::cos(jsmath::min(err.abs(), 1.4)), 2.0));
        if !self.loop_ {
            vs = jsmath::min(vs, (2.0 * 0.9 * jsmath::max(0.0, togo - self.arrive * 0.5)).sqrt() + 0.4);
        }
        if self.avoiding.is_some() && self.avoid_t < 14.0 {
            vs = jsmath::min(vs, if self.off > 0.0 { 2.2 } else { 3.0 });
        }
        let want_rate = clamp(err * 0.9, -0.55, 0.55);
        let rate = fm.out.yaw_rate;
        let narrow = clamp(
            1.0 - v.abs() * 3.6 / (if self.pivot { 45.0 } else { 34.0 }),
            if self.pivot { 0.3 } else { 0.22 },
            1.0,
        );
        let mut steer = clamp(-(want_rate * 1.5 + (want_rate - rate) * 2.2), -1.0, 1.0) * narrow;
        if err.abs() > 1.0 && v.abs() < 2.5 {
            if self.pivot {
                self.inp.range = "N";
                self.inp.throttle = 0.45;
                self.inp.brake = 0.0;
                self.inp.steer = clamp(-jsmath::sign(err), -1.0, 1.0);
                if fm.out.yaw_rate.abs() < 0.03 {
                    self.stuck_t += dt;
                }
                if self.stuck_t > 4.0 {
                    let st = self.inp.steer;
                    self.unstick(env, &p, fx, fz, st, false);
                }
                return self.inp.clone();
            }
            vs = 1.6;
            steer = -jsmath::sign(err);
        }
        self.inp.steer = steer;
        self.speed_to(fm, vs, dt);
        if vs > 0.8 && v.abs() < 0.25 {
            self.stuck_t += dt;
        } else {
            self.stuck_t = jsmath::max(0.0, self.stuck_t - dt * 0.5);
        }
        if vs > 0.8 && self.best < f64::INFINITY {
            self.prog_t += dt;
        }
        if self.stuck_t > 4.0 || self.prog_t > 5.0 {
            self.unstick(env, &p, fx, fz, steer, fm.out.pitch > 0.12);
            if self.state == "stuck" {
                return self.update(fm, None, dt);
            }
        }
        self.inp.clone()
    }
}
