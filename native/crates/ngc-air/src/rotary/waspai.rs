//! The RW-3 WASP's mind: port of `game/js/units/air/rotary/waspai.js` (`createWaspAI`, `waspTiltLimit`). Guidance
//! only (a wanted velocity, height and heading for [`super::pilot`]): guard (hold a station, mechanical sensor sweeps),
//! ambush (drop behind cover, wait, pop up), strafe (attack runs on an offset line, break away, come round), snipe
//! (hover at standoff, side-slip), swarm (slots on a ring round the target, attacking in turn); keep clear of the target
//! and the swarm, never into the ground, the weapon's firing window.
//!
//! The JS draws `Math.random` (the sweep timer and look direction, a pass's side, offset and break bearing, the chance
//! of sniping after a pass): the dice are a parameter (`rnd`), drawn in the JS order. The others of the swarm are the
//! JS's `me` objects, compared by identity and skipped until they have a position: `ctx.others` (`None` = no position
//! yet) and `ctx.me_index`.

use super::rb::{clamp, wrap};
use super::wasp::Wasp;
use crate::{max, min, or0, truthy};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;
#[inline]
fn hdg_to(dx: f64, dz: f64) -> f64 {
    m::atan2(-dx, -dz)
}

/// `o`: the drone's place in its group (`id` 0..1, `slot` of `slots`, the `home` station).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaspOpts {
    pub id: Option<f64>,
    pub slot: Option<f64>,
    pub slots: Option<f64>,
    pub home: Option<[f64; 2]>,
}
/// `me` / a member of the swarm: position, velocity, heading.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Me {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub yaw: f64,
}
/// The target (`tgt`): position and velocity (`|| 0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaspTarget {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: Option<f64>,
    pub vy: Option<f64>,
    pub vz: Option<f64>,
}
/// `ctx`: reach, whether to ambush, the clock, the swarm, the line of sight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaspCtx {
    pub reach: Option<f64>,
    pub ambush: bool,
    pub time: Option<f64>,
    pub others: Option<Vec<Option<Me>>>,
    /// the index of `me` among `others` (skipped: `q !== me`)
    pub me_index: Option<usize>,
    /// `ctx.los` (undefined: `None`)
    pub los: Option<bool>,
}
/// The world (`world`): the ground, a line of sight, the highest ground along a line.
pub trait WaspWorld {
    fn ground_y(&self, x: f64, z: f64) -> f64;
    fn los(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool;
    fn floor_along(&self, x: f64, z: f64, ux: f64, uz: f64, l: f64) -> f64;
}

/// `AI.mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WaspMode {
    Guard,
    Ambush,
    Strafe,
    Snipe,
    Swarm,
}
impl WaspMode {
    pub fn as_str(self) -> &'static str {
        match self {
            WaspMode::Guard => "guard",
            WaspMode::Ambush => "ambush",
            WaspMode::Strafe => "strafe",
            WaspMode::Snipe => "snipe",
            WaspMode::Swarm => "swarm",
        }
    }
    pub fn parse(s: &str) -> WaspMode {
        match s {
            "guard" => WaspMode::Guard,
            "ambush" => WaspMode::Ambush,
            "strafe" => WaspMode::Strafe,
            "snipe" => WaspMode::Snipe,
            "swarm" => WaspMode::Swarm,
            _ => panic!("wasp mode {s}"),
        }
    }
}
/// `AI.cmd`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaspCmd {
    pub vx: f64,
    pub vz: f64,
    pub vy: f64,
    pub hdg: f64,
}
/// `AI.pass`: a strafing pass (`done`: the time it ended, false while running).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    pub side: f64,
    pub off: f64,
    pub start: f64,
    pub done: Option<f64>,
    pub bearing: f64,
}
/// `AI.hide`: the ambush spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hide {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// `createWaspAI(o)`.
#[derive(Clone, Debug, PartialEq)]
pub struct WaspAi {
    pub mode: WaspMode,
    pub t: f64,
    pub cmd: WaspCmd,
    pub fire: bool,
    pub aim_ok: bool,
    pub pass: Option<Pass>,
    pub hide: Option<Hide>,
    pub sweep: f64,
    /// `AI.look` (undefined until the first sweep)
    pub look: Option<f64>,
    pub o: WaspOpts,
}
impl WaspAi {
    pub fn new(o: WaspOpts) -> Self {
        WaspAi {
            mode: WaspMode::Guard,
            t: 0.0,
            cmd: WaspCmd::default(),
            fire: false,
            aim_ok: false,
            pass: None,
            hide: None,
            sweep: 0.0,
            look: None,
            o,
        }
    }
    /// `AI.set(m)`.
    pub fn set(&mut self, md: WaspMode) {
        if md != self.mode {
            self.mode = md;
            self.t = 0.0;
            self.pass = None;
        }
    }
    fn pass_done(&self) -> bool {
        self.pass.is_some_and(|p| p.done.is_some_and(truthy))
    }

    /// `AI.step(me, tgt, dt, world, ctx)`.
    pub fn step(
        &mut self,
        me: &Me,
        tgt: Option<&WaspTarget>,
        dt: f64,
        world: &dyn WaspWorld,
        ctx: &WaspCtx,
        rnd: &mut dyn FnMut() -> f64,
    ) -> WaspCmd {
        let o = self.o;
        self.t += dt;
        let mut c = self.cmd;
        self.fire = false;
        self.aim_ok = false;
        let gy = world.ground_y(me.x, me.z);
        let floor_ahead = |ux: f64, uz: f64, l: f64| world.floor_along(me.x, me.z, ux, uz, l);
        let time = or0(ctx.time);
        let id = or0(o.id);
        let Some(tgt) = tgt else {
            // ---- guard: hold the home station, sweep the sensors in steps
            let [hx, hz] = o.home.unwrap_or([me.x, me.z]);
            let ring = if o.slots.is_some_and(|s| s > 1.0) { 18.0 } else { 0.0 };
            let slots = match o.slots {
                Some(s) if truthy(s) => s,
                _ => 1.0,
            };
            let a = or0(o.slot) / max(1.0, slots) * TAU + time * 0.05;
            let px = hx + m::cos(a) * ring;
            let pz = hz + m::sin(a) * ring;
            let hold = max(world.ground_y(px, pz), 0.0) + 26.0 + 3.0 * m::sin(time * 0.3 + id * 6.0);
            let dx = px - me.x;
            let dz = pz - me.z;
            let d = m::hypot2(dx, dz);
            let sp = min(30.0, d * 0.4);
            c.vx = if d > 0.5 { dx / d * sp } else { 0.0 };
            c.vz = if d > 0.5 { dz / d * sp } else { 0.0 };
            c.vy = clamp((hold - me.y) * 0.5, -4.0, 5.0);
            self.sweep -= dt;
            if self.sweep <= 0.0 {
                // mechanical look-round
                self.sweep = 1.8 + rnd() * 2.4;
                let side = if rnd() < 0.5 { -1.0 } else { 1.0 };
                self.look = Some(me.yaw + side * (0.6 + rnd() * 1.2));
            }
            c.hdg = if d > 25.0 { hdg_to(dx, dz) } else { self.look.unwrap_or(me.yaw) };
            self.set(WaspMode::Guard);
            self.cmd = c;
            return c;
        };
        let dx = tgt.x - me.x;
        let dz = tgt.z - me.z;
        let dy = tgt.y - me.y;
        let dh = m::hypot2(dx, dz);
        let d = m::hypot2(dh, dy);
        let dh1 = if truthy(dh) { dh } else { 1.0 };
        let ux = dx / dh1;
        let uz = dz / dh1;
        let reach = ctx.reach.unwrap_or(110.0);
        let low = max(gy, 0.0) + 7.0;
        let swarm = o.slots.is_some_and(|s| s > 1.0);
        // ---- choose the behaviour
        if self.mode == WaspMode::Guard {
            self.set(if ctx.ambush && d > reach * 1.2 {
                WaspMode::Ambush
            } else if swarm {
                WaspMode::Swarm
            } else {
                WaspMode::Strafe
            });
        }
        if self.mode == WaspMode::Ambush && (d < reach * 0.9 || self.t > 25.0 || !ctx.ambush) {
            self.set(WaspMode::Strafe);
        }
        if self.mode == WaspMode::Snipe && self.t > 4.0 + id * 3.0 {
            self.set(if swarm { WaspMode::Swarm } else { WaspMode::Strafe });
        }
        match self.mode {
            WaspMode::Ambush => {
                // find low ground with the terrain between us and the target: hover there, still
                if self.hide.is_none() || self.t % 6.0 < dt {
                    let mut best = None;
                    let mut bs = -1e9;
                    for k in 0..12 {
                        let kf = k as f64;
                        let a = m::atan2(-uz, -ux) + (kf - 5.5) * 0.3;
                        let r = 25.0 + 15.0 * (k % 3) as f64;
                        let px = me.x + m::cos(a) * r;
                        let pz = me.z + m::sin(a) * r;
                        let py = max(world.ground_y(px, pz), 0.0) + 6.0;
                        let hidden = !world.los(px, py, pz, tgt.x, tgt.y, tgt.z);
                        let dist = m::hypot2(tgt.x - px, tgt.z - pz);
                        let s = (if hidden { 100.0 } else { 0.0 }) - (dist - reach * 1.3).abs() * 0.5;
                        if s > bs {
                            bs = s;
                            best = Some(Hide { x: px, y: py, z: pz });
                        }
                    }
                    self.hide = best;
                }
                let h = self.hide.unwrap();
                let hx = h.x - me.x;
                let hz = h.z - me.z;
                let hd = m::hypot2(hx, hz);
                let sp = min(25.0, hd * 0.5);
                c.vx = if hd > 0.5 { hx / hd * sp } else { 0.0 };
                c.vz = if hd > 0.5 { hz / hd * sp } else { 0.0 };
                c.vy = clamp((h.y - me.y) * 0.6, -5.0, 4.0);
                c.hdg = hdg_to(dx, dz); // still, facing where the target will come from
            }
            WaspMode::Strafe => {
                // run in on an offset line, fire, overfly, break and come round from a new bearing
                if self.pass.is_none() {
                    let side = if rnd() < 0.5 { -1.0 } else { 1.0 };
                    let off = 14.0 + rnd() * 10.0;
                    let bearing = m::atan2(dz, dx) + side * (0.4 + rnd() * 0.5);
                    self.pass = Some(Pass { side, off, start: self.t, done: None, bearing });
                }
                let p = self.pass.unwrap();
                let sx = -uz * p.side * p.off;
                let sz = ux * p.side * p.off;
                if !p.done.is_some_and(truthy) {
                    let ax = tgt.x + sx - me.x;
                    let az = tgt.z + sz - me.z;
                    let ad = m::hypot2(ax, az);
                    let sp = clamp(ad * 0.6, 18.0, 42.0);
                    let ad1 = if truthy(ad) { ad } else { 1.0 };
                    c.vx = ax / ad1 * sp + or0(tgt.vx) * 0.5;
                    c.vz = az / ad1 * sp + or0(tgt.vz) * 0.5;
                    c.vy = clamp((max(tgt.y + 12.0, floor_ahead(ux, uz, 60.0) + 14.0) - me.y) * 0.5, -6.0, 6.0);
                    c.hdg = hdg_to(dx, dz);
                    if d < 30.0 || (self.t - p.start) > 14.0 {
                        self.pass.as_mut().unwrap().done = Some(self.t);
                    }
                } else {
                    // break away and open the range before the next pass
                    let bx = m::cos(p.bearing);
                    let bz = m::sin(p.bearing);
                    c.vx = -bx * 34.0;
                    c.vz = -bz * 34.0;
                    c.vy = clamp((max(tgt.y + 22.0, floor_ahead(-bx, -bz, 80.0) + 18.0) - me.y) * 0.5, -5.0, 6.0);
                    c.hdg = hdg_to(-bx, -bz);
                    if self.t - p.done.unwrap() > 3.5 && d > 70.0 {
                        self.pass = None;
                        if rnd() < 0.45 {
                            self.set(WaspMode::Snipe);
                        }
                    }
                }
            }
            WaspMode::Snipe => {
                // hover at standoff, slide sideways, weapon on
                let stand = 70.0 + 15.0 * m::sin(id * 9.0);
                let slide = m::sin(self.t * 0.9 + id * 4.0) * 9.0;
                let px = tgt.x - ux * stand + -uz * slide;
                let pz = tgt.z - uz * stand + ux * slide;
                let ex = px - me.x;
                let ez = pz - me.z;
                c.vx = clamp(ex * 0.8, -22.0, 22.0) + or0(tgt.vx);
                c.vz = clamp(ez * 0.8, -22.0, 22.0) + or0(tgt.vz);
                c.vy = clamp((max(tgt.y + 6.0, low + 4.0) - me.y) * 0.7, -5.0, 5.0);
                c.hdg = hdg_to(dx, dz);
            }
            WaspMode::Swarm => {
                // evenly spaced slots on a ring round the target, turning together; attack in turn
                let slots = match o.slots {
                    Some(s) if truthy(s) => s,
                    _ => 1.0,
                };
                let n = max(1.0, slots);
                let k = or0(o.slot);
                let r = 48.0;
                let w = 0.32;
                let a = time * w + k / n * TAU;
                let px = tgt.x + m::cos(a) * r;
                let pz = tgt.z + m::sin(a) * r;
                let ex = px - me.x;
                let ez = pz - me.z;
                c.vx = clamp(ex * 0.9, -30.0, 30.0) - m::sin(a) * r * w + or0(tgt.vx);
                c.vz = clamp(ez * 0.9, -30.0, 30.0) + m::cos(a) * r * w + or0(tgt.vz);
                c.vy = clamp((max(tgt.y + 10.0 + 4.0 * m::sin(a * 2.0), low + 6.0) - me.y) * 0.6, -5.0, 5.0);
                c.hdg = hdg_to(dx, dz);
                // one at a time breaks off for a strafing pass (whose turn it is rotates every 7 s)
                if (time / 7.0).floor() % n == k && self.t > 3.0 {
                    self.set(WaspMode::Strafe);
                }
            }
            WaspMode::Guard => {}
        }
        // keep clear: of the target (14 m) and of the rest of the swarm (10 m), now and in 1.2 s
        let push = |c: &mut WaspCmd, q: &Me, qv: (f64, f64, f64), r: f64| {
            for la in [0.0, 1.2] {
                let ax = me.x + me.vx * la - (q.x + qv.0 * la);
                let ay = me.y + me.vy * la - (q.y + qv.1 * la);
                let az = me.z + me.vz * la - (q.z + qv.2 * la);
                let dd = m::hypot3(ax, ay, az);
                let dd = if truthy(dd) { dd } else { 1e-3 };
                if dd < r {
                    let k = (r - dd) * 3.2 / dd;
                    c.vx += ax * k;
                    c.vy += ay * k * 0.6;
                    c.vz += az * k;
                }
            }
        };
        let tq = Me { x: tgt.x, y: tgt.y, z: tgt.z, ..Me::default() };
        push(&mut c, &tq, (or0(tgt.vx), or0(tgt.vy), or0(tgt.vz)), 16.0);
        if let Some(others) = &ctx.others {
            for (i, q) in others.iter().enumerate() {
                if Some(i) == ctx.me_index {
                    continue;
                }
                if let Some(q) = q {
                    push(&mut c, q, (q.vx, q.vy, q.vz), 15.0);
                }
            }
        }
        // never into the ground
        let along = |v: f64| {
            let x = m::sign(v) * min(1.0, v.abs() / 10.0);
            if truthy(x) { x } else { 0.0 }
        };
        let fl = floor_ahead(along(c.vx), along(c.vz), 40.0);
        if me.y < fl + 5.0 {
            c.vy = max(c.vy, (fl + 7.0 - me.y) * 1.2);
        }
        // weapon: the nose on the lead point inside reach, a clear line
        let herr = wrap(hdg_to(dx, dz) - me.yaw).abs();
        self.aim_ok = d < reach && herr < 0.35 && self.mode != WaspMode::Ambush && !self.pass_done();
        // JS defect carried: `ctx.los ? ctx.los : true` is true when the line of sight is blocked (false): the
        // firing window ignores the terrain (meant: `ctx.los ?? true`)
        self.fire = self.aim_ok;
        self.cmd = c;
        c
    }
}

/// `waspTiltLimit(S, st, cmd, G)`: never lean further than full power can still hold 1 g (+ margin when sinking).
pub fn wasp_tilt_limit(s: &Wasp, st_vy: f64, cmd_vy: Option<f64>, g: f64) -> f64 {
    let t_max = Wasp::flow_for(260e3, s.rho, 0.0).0;
    let need = s.mass() * g * (1.12 + max(0.0, cmd_vy.unwrap_or(0.0) - st_vy) * 0.04);
    clamp(m::acos(clamp(need / t_max, 0.0, 0.99)), 0.12, 0.9)
}
