//! game/js/units/wheeled/driver.js: what a player (or an AI) wants turned into vehiclefm pedals and levers (an
//! automatic clutch and gearbox, the semi-automatic and manual modes), the AI's pure-pursuit input, the unsticker
//! (back off and rush it again) and the road follower. Expression by expression; read driver.js beside this file.

use super::spec::Spec;
use super::vehiclefm::{Ctl, Range, VehicleSim, clamp, or0, table};
use ngc_core::jsmath;
use std::f64::consts::PI;
use std::rc::Rc;

const RPM: f64 = 60.0 / (2.0 * PI);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Semi,
    Manual,
}

/// What the player / AI wants (`input`): numbers read with `|| 0`, the pass-through fields only when set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    pub steer_abs: bool,
    pub handbrake: f64,
    pub clutch: f64,
    pub shift_up: bool,
    pub shift_down: bool,
    pub gear: Option<f64>,
    pub range: Option<Range>,
    pub fwd: Option<bool>,
    pub lock: Option<bool>,
    pub ignition: Option<bool>,
    pub starter: Option<bool>,
    pub horn: Option<bool>,
    pub kit: Option<bool>,
}

/// `createDriver(spec, mode)`.
#[derive(Clone, Debug)]
pub struct Driver {
    pub spec: Rc<Spec>,
    pub mode: Mode,
    pub ctl: Ctl,
    pub steer: f64,
    pub shift: f64,
    pub shift_to: f64,
    pub last_shift: f64,
    pub reverse: bool,
    pub rev_hold: f64,
    pub t: f64,
    pub rm: f64,
    pub acc: f64,
    /// `D.v0` (null = None)
    pub v0: Option<f64>,
    pub le: f64,
    /// `D.upT` (undefined until reset: `|| 0` reads it as 0)
    pub up_t: f64,
    /// `D.lastDown ?? -9`
    pub last_down: Option<f64>,
}

impl Driver {
    pub fn new(spec: Rc<Spec>, mode: Mode) -> Driver {
        Driver {
            spec,
            mode,
            ctl: Ctl {
                throttle: 0.0,
                brake: 0.0,
                clutch: Some(0.0),
                steer: 0.0,
                handbrake: 0.0,
                gear: 0.0,
                range: Some(Range::H),
                fwd: false,
                lock: false,
                ignition: true,
                starter: false,
                horn: false,
                kit: false,
            },
            steer: 0.0,
            shift: 0.0,
            shift_to: 0.0,
            last_shift: 0.0,
            reverse: false,
            rev_hold: 0.0,
            t: 0.0,
            rm: 0.0,
            acc: 0.0,
            v0: None,
            le: 0.0,
            up_t: 0.0,
            last_down: None,
        }
    }

    pub fn reset(&mut self, sim: &VehicleSim) {
        self.ctl.gear = sim.gear as f64;
        self.shift = 0.0;
        self.shift_to = 0.0;
        self.reverse = sim.gear < 0;
        self.steer = 0.0;
        self.ctl.range = Some(sim.range);
        self.ctl.fwd = sim.fwd;
        self.le = 0.0;
        self.rm = 0.0;
        self.up_t = 0.0;
        self.acc = 0.0;
        self.v0 = None;
        self.rev_hold = 0.0;
        self.last_shift = self.t;
        self.last_down = Some(-9.0);
        self.ctl.clutch = Some(1.0);
        self.ctl.throttle = 0.0;
        self.ctl.brake = 0.0;
    }

    fn ratio_of(&self, g: f64) -> f64 {
        let gb = &self.spec.gearbox;
        if g < 0.0 {
            gb.reverse
        } else if g > 0.0 {
            gb.ratios.get((g - 1.0) as usize).copied().filter(|_| g.fract() == 0.0).unwrap_or(f64::NAN)
        } else {
            0.0
        }
    }

    /// `D.update(sim, input, dt)`: the controls for this frame (the driver's own `ctl` object, kept between frames).
    pub fn update(&mut self, sim: &VehicleSim, input: &Input, dt: f64) -> &mut Ctl {
        let spec = self.spec.clone();
        let e = &spec.engine;
        let gb = &spec.gearbox;
        let n = gb.ratios.len() as f64;
        let diesel = e.diesel;
        let top = match e.governor {
            Some(g) => g[0],
            None => e.redline * 0.93,
        };
        self.t += dt;
        if dt > 0.0 {
            let a = (sim.speed - self.v0.unwrap_or(sim.speed)) / dt;
            self.acc += (a - self.acc) * jsmath::min(1.0, dt * 3.0);
            self.v0 = Some(sim.speed);
        }
        let rate = 1.6 / jsmath::max(1.0, spec.steer_turns) * 2.0 * (1.0 + 0.5 * (if diesel { 0.0 } else { 1.0 }));
        if input.steer_abs {
            self.steer = clamp(or0(input.steer), -1.0, 1.0);
        } else {
            let s = clamp(or0(input.steer), -1.0, 1.0);
            if s.abs() > 0.01 {
                self.steer = clamp(
                    self.steer + s * rate * dt * (if jsmath::sign(s) != jsmath::sign(self.steer) { 1.6 } else { 1.0 }),
                    -1.0,
                    1.0,
                );
            } else {
                self.steer -= jsmath::sign(self.steer)
                    * jsmath::min(self.steer.abs(), rate * 1.3 * dt * (0.4 + jsmath::min(1.0, sim.speed.abs() / 8.0)));
            }
        }
        self.ctl.steer = self.steer;
        if let Some(v) = input.range {
            self.ctl.range = Some(v);
        }
        if let Some(v) = input.fwd {
            self.ctl.fwd = v;
        }
        if let Some(v) = input.lock {
            self.ctl.lock = v;
        }
        if let Some(v) = input.ignition {
            self.ctl.ignition = v;
        }
        if let Some(v) = input.starter {
            self.ctl.starter = v;
        }
        if let Some(v) = input.horn {
            self.ctl.horn = v;
        }
        if let Some(v) = input.kit {
            self.ctl.kit = v;
        }
        self.ctl.handbrake = or0(input.handbrake);
        if self.mode == Mode::Manual {
            self.ctl.throttle = or0(input.throttle);
            self.ctl.brake = or0(input.brake);
            self.ctl.clutch = Some(or0(input.clutch));
            if let Some(g) = input.gear {
                self.ctl.gear = g;
            }
            if input.shift_up {
                self.ctl.gear = jsmath::min(n, self.ctl.gear + 1.0);
            }
            if input.shift_down {
                self.ctl.gear = jsmath::max(-1.0, self.ctl.gear - 1.0);
            }
            return &mut self.ctl;
        }
        let mut thr = or0(input.throttle);
        let mut brk = or0(input.brake);
        let v = sim.speed;
        let rpm = sim.eng.rpm;
        let idle = e.idle;
        if self.mode == Mode::Auto {
            if v.abs() < 0.6 && brk > 0.5 && thr < 0.05 && !self.reverse {
                self.rev_hold += dt;
                if self.rev_hold > 0.35 {
                    self.reverse = true;
                    self.rev_hold = 0.0;
                }
            } else if v.abs() < 0.6 && thr > 0.5 && self.reverse && brk < 0.05 {
                self.rev_hold += dt;
                if self.rev_hold > 0.2 {
                    self.reverse = false;
                    self.rev_hold = 0.0;
                }
            } else {
                self.rev_hold = 0.0;
            }
            if self.reverse {
                std::mem::swap(&mut thr, &mut brk);
            }
        }
        let w_out = sim.solver.w[1];
        let rpm_in = |d: &Driver, g: f64| (w_out * d.ratio_of(g)).abs() * RPM;
        let mut want = self.ctl.gear;
        let clutch_now = self.ctl.clutch.unwrap_or(f64::NAN);
        if self.mode == Mode::Auto {
            if self.reverse {
                want = -1.0;
            } else if want <= 0.0 {
                want = if thr > 0.02 || v.abs() > 1.0 {
                    1.0
                } else if want < 0.0 {
                    0.0
                } else {
                    want
                };
            } else if self.shift == 0.0 && self.t - self.last_shift > (if diesel { 1.6 } else { 1.0 }) {
                let up = top * (0.62 + 0.33 * thr);
                let down = idle * (if diesel { 1.25 + 0.5 * thr } else { 1.35 + 0.9 * thr });
                let r2 = self.ratio_of(want + 1.0);
                let rng = if sim.range == Range::L {
                    or1(sim.spec.transfer.low.unwrap_or(0.0))
                } else {
                    sim.spec.transfer.high
                };
                let fin = or1(sim.spec.axles.iter().find(|a| a.driven.is_some()).map_or(f64::NAN, |a| a.final_));
                let vv = v.abs();
                let r0 = sim.wheels[0].r;
                let rpm_v = |d: &Driver, g: f64| vv / r0 * fin * rng * d.ratio_of(g) * RPM;
                let rpm2 = rpm_v(self, want + 1.0);
                let need = (sim.mass_now * 9.81 * (jsmath::max(0.0, jsmath::sin(sim.pitch)) + 0.025)
                    + 0.6 * sim.spec.cda * vv * vv)
                    * r0
                    / (fin * rng * 0.9);
                let can = table(&e.curve, rpm2) * e.installed.unwrap_or(1.0) * r2;
                let up_ok = want < n
                    && self.t - self.last_down.unwrap_or(-9.0) > 3.0
                    && rpm_v(self, want) > up
                    && clutch_now < 0.1
                    && thr > 0.05
                    && rpm2 > down * 1.03
                    && (thr < 0.9 || can > need * 1.15);
                self.up_t = if up_ok { or0(self.up_t) + dt } else { 0.0 };
                if up_ok && self.up_t > 0.4 {
                    want += 1.0;
                    self.up_t = 0.0;
                } else if want > 1.0
                    && jsmath::min(rpm, rpm_v(self, want)) < down
                    && rpm_v(self, want - 1.0) < top * 0.9
                    && (gb.synchro.get((want - 2.0) as usize).copied().unwrap_or(false) || w_out.abs() < 0.5)
                {
                    want -= 1.0;
                } else if want > 1.0 && v.abs() < 0.8 && brk > 0.0 && (gb.synchro[0] || w_out.abs() < 0.5) {
                    want = 1.0;
                }
            }
        } else {
            if input.shift_up {
                want = jsmath::min(n, self.ctl.gear + 1.0);
            }
            if input.shift_down {
                want = jsmath::max(-1.0, self.ctl.gear - 1.0);
            }
            if let Some(g) = input.gear {
                want = g;
            }
        }
        let shift_time = if diesel { 0.75 } else { 0.42 };
        if want != self.ctl.gear && self.shift == 0.0 {
            self.shift = shift_time;
            self.shift_to = want;
            self.last_shift = self.t;
            if want < self.ctl.gear && want > 0.0 {
                self.last_down = Some(self.t);
            }
        }
        if self.shift > 0.0 {
            self.shift -= dt;
            self.ctl.clutch = Some(1.0);
            self.ctl.throttle = 0.0;
            if self.shift < shift_time * 0.55 {
                self.ctl.gear = self.shift_to;
                if sim.gear as f64 != self.shift_to {
                    self.ctl.gear = self.shift_to;
                }
                if self.shift_to > 0.0 && rpm_in(self, self.shift_to) > rpm + 150.0 {
                    self.ctl.throttle = clamp((rpm_in(self, self.shift_to) - rpm) / 1200.0, 0.0, 0.8);
                }
            }
            let no_syn = self.shift_to < 0.0
                || (self.shift_to > 0.0 && !gb.synchro.get((self.shift_to - 1.0) as usize).copied().unwrap_or(false));
            if no_syn && w_out.abs() > 0.4 && sim.gear as f64 != self.shift_to {
                self.shift = jsmath::max(self.shift, 0.05);
                self.ctl.gear = or0(sim.gear as f64);
                self.ctl.brake = jsmath::max(brk, 0.8);
                return &mut self.ctl;
            }
            if self.shift <= 0.0 {
                self.shift = 0.0;
                self.rm = 0.35;
            }
            self.ctl.brake = if v.abs() < 0.3 && sim.pitch.abs() > 0.04 { jsmath::max(brk, 0.7) } else { brk };
            return &mut self.ctl;
        }
        let g = self.ctl.gear;
        let ratio = self.ratio_of(g);
        if !sim.eng.running {
            self.ctl.clutch = Some(1.0);
            self.ctl.throttle = thr;
            self.ctl.brake = brk;
            return &mut self.ctl;
        }
        if g == 0.0 {
            self.ctl.clutch = Some(0.0);
            self.ctl.throttle = thr;
            self.ctl.brake = brk;
            return &mut self.ctl;
        }
        let in_rpm = rpm_in(self, g);
        let launch = idle + (if diesel { 350.0 + 650.0 * thr } else { 500.0 + 1500.0 * thr });
        if in_rpm > idle * 1.08 && rpm > idle * 0.98 && rpm - in_rpm < 250.0 {
            self.le = 1.0;
        } else if thr > 0.02 || in_rpm > idle * 0.9 {
            self.le = clamp(
                self.le + dt * (2.2 * (rpm - launch) / jsmath::max(200.0, launch - idle) + 0.25 * in_rpm / launch),
                0.0,
                1.0,
            );
        } else {
            self.le = 0.0;
        }
        if rpm < idle * 0.82 {
            self.le = jsmath::min(self.le, 0.05);
        }
        if brk > 0.3 && in_rpm < idle * 0.95 {
            self.le = 0.0;
        }
        let mut eng = self.le;
        if self.rm > 0.0 {
            self.rm -= dt;
            eng = jsmath::min(eng, 1.0 - self.rm / 0.35 * 0.8);
        }
        let target = 1.0 - (0.08 + 0.62 * eng);
        let c0 = self.ctl.clutch.unwrap_or(f64::NAN);
        let mut cl = c0 + clamp(target - c0, -dt * 4.0, dt * 6.0);
        if eng >= 1.0 {
            cl = jsmath::min(cl, 0.0);
        }
        self.ctl.clutch = Some(cl);
        let mut spin = 0.0;
        let mut nd = 0.0;
        for wh in &sim.wheels {
            if sim.spec.axles[sim.spec.wheels[wh.i].axle].driven.is_some() && wh.contact {
                spin += jsmath::max(0.0, wh.ts.kappa * jsmath::sign(or1(ratio)));
                nd += 1.0;
            }
        }
        spin = if nd != 0.0 { spin / nd } else { 0.0 };
        if spin > 0.35 && eng >= 1.0 {
            thr *= clamp(1.0 - (spin - 0.35) * 1.2, 0.3, 1.0);
        }
        if eng < 1.0 && thr > 0.02 && rpm < launch {
            thr = jsmath::max(
                thr,
                jsmath::min(jsmath::min(1.0, thr + 0.5), (launch - rpm) / (if diesel { 500.0 } else { 700.0 })),
            );
        }
        if v.abs() < 0.4 && sim.pitch.abs() > 0.05 && thr > 0.02 && eng < 0.5 {
            brk = jsmath::max(brk, 0.7 * (1.0 - eng / 0.5));
        }
        self.ctl.throttle = thr;
        self.ctl.brake = brk;
        &mut self.ctl
    }
}

#[inline]
fn or1(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 1.0 } else { x }
}

/// `aiInput(sim, target, vWant, out)`: steer for a point and hold a speed (pure pursuit; throttle / brake).
pub fn ai_input(sim: &VehicleSim, tx: f64, tz: f64, v_want: f64, out: &mut Input) {
    let dx = tx - sim.pos[0];
    let dz = tz - sim.pos[2];
    let fx = sim.fwdv[0];
    let fz = sim.fwdv[2];
    let rx = -fz;
    let rz = fx;
    let along = dx * fx + dz * fz;
    let side = dx * rx + dz * rz;
    let l = or1(jsmath::hypot2(dx, dz));
    let wb = sim.spec.dims.wheelbase;
    let curv = 2.0 * side / (l * l);
    let mut steer = jsmath::atan(curv * wb) / sim.spec.steer_max;
    if along < 0.0 && v_want > 0.0 {
        steer = or1(jsmath::sign(side));
    }
    out.steer = clamp(steer * (if v_want < 0.0 { -1.0 } else { 1.0 }), -1.0, 1.0);
    out.steer_abs = true;
    let v = sim.speed;
    let err = v_want - v;
    if v_want >= 0.0 {
        out.throttle = clamp(err * 0.35 + 0.1, 0.0, 1.0) * (if err > -0.3 { 1.0 } else { 0.0 });
        out.brake = clamp(-err * 0.3, 0.0, 1.0) * (if err < -0.8 { 1.0 } else { 0.0 });
    } else {
        out.throttle = clamp(-err * 0.3, 0.0, 1.0) * (if err > 0.8 { 1.0 } else { 0.0 });
        out.brake = clamp(err * 0.35 + 0.1, 0.0, 1.0) * (if err < 0.3 { 1.0 } else { 0.0 });
    }
    out.handbrake = 0.0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnstickState {
    Drive,
    Back,
    Rush,
}
impl UnstickState {
    pub fn name(self) -> &'static str {
        match self {
            UnstickState::Drive => "drive",
            UnstickState::Back => "back",
            UnstickState::Rush => "rush",
        }
    }
}

/// `createUnstick(opts)`: an AI driver who is stuck backs off and rushes it again.
#[derive(Clone, Debug)]
pub struct Unstick {
    pub wait: f64,
    pub back: f64,
    pub rush: f64,
    pub max_tries: f64,
    pub state: UnstickState,
    pub t0: f64,
    pub stuck: f64,
    /// `U.last` (null = None)
    pub last: Option<f64>,
    pub tries: f64,
}

impl Default for Unstick {
    fn default() -> Self {
        Unstick {
            wait: 2.5,
            back: 2.2,
            rush: 4.0,
            max_tries: 4.0,
            state: UnstickState::Drive,
            t0: 0.0,
            stuck: 0.0,
            last: None,
            tries: 0.0,
        }
    }
}

impl Unstick {
    pub fn update(&mut self, sim: &VehicleSim, inp: &mut Input) {
        let t = sim.t;
        let dt = match self.last {
            None => 0.0,
            Some(l) => jsmath::max(0.0, jsmath::min(0.2, t - l)),
        };
        self.last = Some(t);
        let v = sim.speed.abs();
        if self.state == UnstickState::Drive {
            let spin = sim.wheels.iter().any(|w| w.contact && w.ts.kappa.abs() > 0.4);
            self.stuck = if inp.throttle > 0.25 && v < 0.3 && (spin || sim.eng.rpm > sim.spec.engine.idle * 1.8) {
                self.stuck + dt
            } else {
                jsmath::max(0.0, self.stuck - dt * 2.0)
            };
            if self.stuck > self.wait && self.tries < self.max_tries {
                self.state = UnstickState::Back;
                self.t0 = t;
                self.stuck = 0.0;
                self.tries += 1.0;
            }
            if v > 3.0 {
                self.tries = 0.0;
            }
        }
        if self.state == UnstickState::Back {
            inp.throttle = 0.0;
            inp.brake = 0.7;
            inp.steer = 0.0;
            inp.handbrake = 0.0;
            if t - self.t0 > self.back + 0.6 {
                self.state = UnstickState::Rush;
                self.t0 = t;
            }
        } else if self.state == UnstickState::Rush {
            inp.brake = 0.0;
            inp.throttle = jsmath::max(inp.throttle, 0.75);
            if t - self.t0 > self.rush {
                self.state = UnstickState::Drive;
            }
        }
    }
}

/// A waypoint of a follower's path (`v`: the speed limit there, m/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub x: f64,
    pub z: f64,
    pub v: Option<f64>,
}

/// `createFollower(path, opts)` options.
#[derive(Clone, Copy, Debug)]
pub struct FollowerOpts {
    pub speed: f64,
    pub loop_: bool,
    pub lat_g: f64,
    pub lookahead: f64,
    pub stop_dist: f64,
    pub unstick: bool,
}
impl Default for FollowerOpts {
    fn default() -> Self {
        FollowerOpts { speed: 12.0, loop_: false, lat_g: 0.25, lookahead: 4.0, stop_dist: 4.0, unstick: true }
    }
}

/// `createFollower(path, opts)`: road traffic for the WORLD layer (pure pursuit along a polyline). `gap` is
/// `opts.gap(sim)` (metres to an obstacle on the path, or Infinity), passed per update.
#[derive(Clone, Debug)]
pub struct Follower {
    pub path: Vec<Waypoint>,
    pub o: FollowerOpts,
    pub i: usize,
    pub done: bool,
    pub input: Input,
    pub unstick: Option<Unstick>,
}

impl Follower {
    pub fn new(path: Vec<Waypoint>, o: FollowerOpts) -> Follower {
        Follower {
            path,
            o,
            i: 0,
            done: false,
            input: Input::default(),
            unstick: if o.unstick { Some(Unstick::default()) } else { None },
        }
    }

    pub fn update(&mut self, sim: &VehicleSim, gap: Option<&dyn Fn(&VehicleSim) -> f64>) -> &Input {
        let path = &self.path;
        let o = self.o;
        let px = sim.pos[0];
        let pz = sim.pos[2];
        let n = path.len();
        for _ in 0..4 {
            let a = path[self.i];
            let b = path[(self.i + 1) % n];
            if !o.loop_ && self.i >= n - 1 {
                break;
            }
            let sx = b.x - a.x;
            let sz = b.z - a.z;
            let den = sx * sx + sz * sz;
            let t = ((px - a.x) * sx + (pz - a.z) * sz) / or1(den);
            if t > 1.0 {
                self.i = if o.loop_ { (self.i + 1) % n } else { (n - 1).min(self.i + 1) };
            } else {
                break;
            }
        }
        let v = sim.speed.abs();
        let l = o.lookahead + v * 0.9;
        let mut left = l;
        let mut j = self.i;
        let (qx, qz) = (px, pz);
        let mut tx = path[(n - 1).min(j + 1)].x;
        let mut tz = path[(n - 1).min(j + 1)].z;
        let mut k = 0;
        while k < n && left > 0.0 {
            let (ax, az) = if k == 0 { (qx, qz) } else { (path[j % n].x, path[j % n].z) };
            let b = path[(j + 1) % n];
            if !o.loop_ && j + 1 >= n {
                tx = path[n - 1].x;
                tz = path[n - 1].z;
                break;
            }
            let d = jsmath::hypot2(b.x - ax, b.z - az);
            if d >= left {
                tx = ax + (b.x - ax) * left / d;
                tz = az + (b.z - az) * left / d;
                break;
            }
            left -= d;
            tx = b.x;
            tz = b.z;
            j += 1;
            k += 1;
        }
        let mut vmax = path[self.i].v.unwrap_or(o.speed);
        for k in 1..=3 {
            let a = path[(self.i + k - 1) % n];
            let b = path[(self.i + k) % n];
            let c = path[(self.i + k + 1) % n];
            if !o.loop_ && self.i + k + 1 >= n {
                break;
            }
            let a1 = jsmath::atan2(b.z - a.z, b.x - a.x);
            let a2 = jsmath::atan2(c.z - b.z, c.x - b.x);
            let mut da = (a2 - a1).abs();
            if da > PI {
                da = 2.0 * PI - da;
            }
            let seg = or1(jsmath::hypot2(c.x - b.x, c.z - b.z));
            let r = seg / jsmath::max(1e-3, da);
            vmax = jsmath::min(jsmath::min(vmax, (o.lat_g * 9.81 * r).sqrt()), b.v.unwrap_or(f64::INFINITY));
        }
        if !o.loop_ {
            let end = path[n - 1];
            let de = jsmath::hypot2(end.x - px, end.z - pz);
            vmax = jsmath::min(vmax, jsmath::max(0.0, (de - o.stop_dist) * 0.6));
            self.done = de < o.stop_dist + 1.0 && v < 0.5;
        }
        let gp = match gap {
            Some(g) => g(sim),
            None => f64::INFINITY,
        };
        if gp < f64::INFINITY {
            vmax = jsmath::min(vmax, jsmath::max(0.0, (gp - 6.0) * 0.5));
        }
        ai_input(sim, tx, tz, vmax, &mut self.input);
        if vmax < 0.3 && v < 1.0 {
            self.input.throttle = 0.0;
            self.input.brake = 0.4;
            self.input.handbrake = if v < 0.2 { 1.0 } else { 0.0 };
        } else if let Some(u) = self.unstick.as_mut() {
            u.update(sim, &mut self.input);
        }
        &self.input
    }
}
