//! One RW-3 WASP: port of `game/js/units/air/rotary/waspunit.js` (`createWaspUnit`): the ducted-fan flight model,
//! pilot.js's hands, the waspai.js mind; the weapon is rotary.js's `fire` (the war's game-level rounds). The model is
//! the renderer's: this module keeps its place (`model.group` as last set: the muzzle is read off it) and its muzzle.
//!
//! The model's sensor head moves in saccades on a timer that draws on the war's dice (waspmodel.js `animate`): the
//! timer is kept here (`sacc`), the head's angles are the renderer's.

use super::host::{Kind, Pose, RotWorld, WaspCall, WaspTune};
use super::pilot::{Cmd, Pilot, state_of};
use super::unit::ground;
use super::wasp::{Ctl, Env, WASP_PILOT, Wasp, spec as WS};
use super::waspai::{Me, WaspAi, WaspOpts, WaspTarget, wasp_tilt_limit};
use crate::max;
use ngc_core::dice::{Dice, rnd};
use ngc_core::jsmath as m;
use ngc_core::three::{Quaternion, Vector3};

/// waspmodel.js `MUZZLE` (local).
pub const WASP_MUZZLE: [f64; 3] = [0.18, -0.92, 0.0];

/// The target (`tgt`: `{ x, y, z, vx, vy, vz }`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaspTgt {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
}

/// `createWaspUnit(o)` (`U`).
#[derive(Clone, Debug, PartialEq)]
pub struct WaspUnit {
    pub s: Box<Wasp>,
    pub p: Pilot,
    pub ai: WaspAi,
    pub dead: Option<&'static str>,
    pub cd: f64,
    pub burst: f64,
    pub firing: f64,
    pub target: Option<WaspTgt>,
    pub ev: Option<&'static str>,
    pub pose: Pose,
    /// `o.speed` (the rounds' speed for the lead).
    pub speed: f64,
    /// waspmodel.js's saccade timer.
    pub sacc: f64,
}

/// `v || 0`.
fn or0(v: f64) -> f64 {
    if v != 0.0 && !v.is_nan() { v } else { 0.0 }
}

impl WaspUnit {
    /// `createWaspUnit({ start, home, id, speed })` (the model built: its dice through the world).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        start: [f64; 3],
        yaw: f64,
        home: [f64; 2],
        id: f64,
        speed: f64,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
    ) -> WaspUnit {
        let mut s = Box::new(Wasp::new(9.81));
        let mut p = Pilot::new(WASP_PILOT);
        s.reset(start, yaw, false, None);
        s.power = 0.6 * WS::P_MAX;
        p.reset(0.6);
        // buildWaspMesh() ends with `animate({})` (dt 0): the first saccade, no aim (three dice)
        let mut sacc = 0.0;
        saccade(&mut sacc, 0.0, false, d);
        let _ = (w, Kind::Wasp);
        let ai = WaspAi::new(WaspOpts { id: Some(id), slot: Some(0.0), slots: Some(1.0), home: Some(home) });
        let cd = d.random() * 2.0;
        WaspUnit {
            s,
            p,
            ai,
            dead: None,
            cd,
            burst: 0.0,
            firing: 0.0,
            target: None,
            ev: None,
            pose: Pose::default(),
            speed,
            sacc,
        }
    }

    /// `U.update(dt, time, tgt, ctx)`: the pilot works at >= 30 Hz however long the frame; the weapon fires bursts of
    /// three pulses (rotary.js's `fire`: `side`, the tune's aim error).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        time: f64,
        tgt: Option<WaspTgt>,
        call: &WaspCall,
        side: u8,
        tune: WaspTune,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
    ) {
        self.target = tgt;
        let ns = max(1.0, (dt * 30.0 - 1e-6).ceil());
        let h = dt / ns;
        let gr = ground(w);
        let aiw = super::host::AiWorld(w);
        let mut i = 0.0;
        while i < ns && self.dead.is_none() {
            let st = state_of(&self.s.body);
            let me = Me { x: st.x, y: st.y, z: st.z, vx: st.vx, vy: st.vy, vz: st.vz, yaw: st.yaw };
            let los = match &tgt {
                Some(t) => aiw.los(st.x, st.y, st.z, t.x, t.y + 1.0, t.z),
                None => false,
            };
            let at = tgt.map(|t| WaspTarget { x: t.x, y: t.y, z: t.z, vx: Some(t.vx), vy: Some(t.vy), vz: Some(t.vz) });
            let ctx = call.ai_ctx(time, los);
            let cmd = self.ai.step(&me, at.as_ref(), h, &aiw, &ctx, &mut || d.random());
            let tilt = wasp_tilt_limit(&self.s, st.vy, Some(cmd.vy), 9.81);
            let pc = Cmd {
                vx: Some(cmd.vx),
                vz: Some(cmd.vz),
                vy: Some(cmd.vy),
                hdg: Some(cmd.hdg),
                tilt: Some(tilt),
                ..Cmd::default()
            };
            let c = self.p.step(&st, h, &pc);
            let ctl = Ctl { thr: Some(c.coll), pitch: Some(c.lon), roll: Some(c.lat), yaw: Some(c.ped) };
            self.ev = self.s.step(h, &ctl, &Env { ground: gr.ground(), mods: None, rho: None });
            if let Some(dd) = self.s.dead {
                self.dead = Some(dd);
            }
            // the weapon: bursts of three pulses, game level (the war decides what a hit does)
            self.cd -= h;
            self.firing = max(0.0, self.firing - h);
            if self.ai.fire
                && los
                && !call.peace
                && self.cd <= 0.0
                && let Some(t) = tgt
            {
                let pp = self.pose.to_world(Vector3::new(WASP_MUZZLE[0], WASP_MUZZLE[1], WASP_MUZZLE[2]));
                let dd = m::hypot3(t.x - pp.x, t.y - pp.y, t.z - pp.z);
                let tt = dd / self.speed;
                let dv = Vector3::new(
                    t.x + or0(t.vx) * tt - pp.x,
                    t.y + 0.5 + or0(t.vy) * tt - pp.y,
                    t.z + or0(t.vz) * tt - pp.z,
                )
                .normalize();
                fire(pp, dv, self.target, side, tune, w, d);
                self.burst += 1.0;
                self.firing = 0.15;
                self.cd = if self.burst % 3.0 != 0.0 { 0.16 } else { call.burst_gap.unwrap_or(2.2) + d.random() * 0.8 };
            }
            i += 1.0;
        }
        let b = &self.s.body;
        self.pose =
            Pose { p: Vector3::new(b.pos[0], b.pos[1], b.pos[2]), q: Quaternion::new(b.q[0], b.q[1], b.q[2], b.q[3]) };
        // model.animate: the sensor head looks at the target (the aim from the body) or round about
        let has = match tgt {
            Some(t) => {
                let a = Vector3::new(t.x - b.pos[0], t.y - b.pos[1], t.z - b.pos[2]);
                a.length_sq() > 0.01
            }
            None => false,
        };
        saccade(&mut self.sacc, dt, has, d);
    }
}

/// waspmodel.js `animate`'s saccade clock: still, then a snap to a new fix (on the target, or a random look-round).
fn saccade(sacc: &mut f64, dt: f64, has: bool, d: &mut dyn Dice) {
    *sacc -= dt;
    if *sacc <= 0.0 {
        *sacc = if has { 0.25 + d.random() * 0.35 } else { 0.6 + d.random() * 1.6 };
        if !has {
            d.random(); // tY = (Math.random() - 0.5) * 1.6
            d.random(); // tP = -0.1 + (Math.random() - 0.5) * 0.4
        }
    }
}

/// rotary.js's `fire(p, d, U)`: the war's rounds, cyan, a little spread (more with range).
fn fire(p: Vector3, dv: Vector3, t: Option<WaspTgt>, side: u8, tune: WaspTune, w: &dyn RotWorld, d: &mut dyn Dice) {
    let e = tune.aim
        + tune.aim_per_m
            * (match t {
                Some(t) => m::hypot3(t.x - p.x, t.y - p.y, t.z - p.z),
                None => 60.0,
            });
    let vx = (dv.x + rnd(d, -e, Some(e))) * 90.0;
    let vy = (dv.y + rnd(d, -e, Some(e))) * 90.0;
    let vz = (dv.z + rnd(d, -e, Some(e))) * 90.0;
    w.shoot(side, [p.x, p.y, p.z], [vx, vy, vz], 2.2, Some([0.55, 0.95, 1.0]), d);
    w.fx(super::host::Fx::Spawn(vec![p.x, p.y, p.z, 0.0, 0.0, 0.0, 0.08, 1.6, 1.2, 0.6, 0.95, 1.0, 1.0]));
    if w.hear(p.x, p.y, p.z, 260.0) > 0.0 {
        let g = 0.04 * w.hear(p.x, p.y, p.z, 260.0);
        w.fx(super::host::Fx::Blip { f0: 1800.0, f1: 2600.0, dur: 0.07, wave: "sawtooth", gain: g });
    }
}
