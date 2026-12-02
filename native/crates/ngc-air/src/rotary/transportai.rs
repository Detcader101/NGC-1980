//! The mission brain of an AI transport (CH-46, MV-22): port of `game/js/units/air/rotary/transportai.js` (`approach`,
//! `hold`, `createTransportAI`). Lift off a (moving) deck, fly to the landing zone over the terrain, a decelerating
//! approach down a glide path with approach gates and wave-offs, a hover check, a vertical descent, unload, lift off,
//! fly home, recover to a hover off the ship's port quarter, sidestep over the spot and land.
//!
//! It only produces guidance (a world velocity, a climb rate, a heading, a feed-forward acceleration); the aircraft's
//! own pilot ([`super::pilot`], [`super::tiltpilot`], via [`super::ch46ai`] / [`super::mv22ai`]) does the flying.
//!
//! The JS hooks (`lz`, `home`, `board`, `unload`, `parked`, `fouled`, `waveoff`) are the [`TransportHooks`] trait, the
//! world (`floorAlong`, `groundY`) [`TransportWorld`]. `AI.cmd` is one object the JS keeps between frames (fields
//! not written in a phase keep their last values: the bench reads `cmd.dist` in any phase): [`TCmd`], kept the same way.

use super::pilot::{Cmd, State};
use super::rb::{clamp, wrap};
use crate::jsfmt::to_fixed_num;
use crate::{max, min, truthy};
use ngc_core::jsmath as m;

/// `o`: the mission profile (`??` options are `Option`s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransportOpts {
    pub cruise: f64,
    pub a_dec: f64,
    pub stop: f64,
    pub glide: f64,
    pub flat: f64,
    pub hover: f64,
    pub agl: f64,
    pub clear: f64,
    pub kh: f64,
    pub v_desc: f64,
    pub v_climb: f64,
    pub hdg_dist: f64,
    pub lift_agl: f64,
    pub spool: f64,
    pub steep_k: Option<f64>,
    pub kpos: Option<f64>,
    pub flare_d: Option<f64>,
    pub flare_k: Option<f64>,
    /// `o.flareTilt` (tested for truth)
    pub flare_tilt: Option<f64>,
    pub flare_a: Option<f64>,
    pub v_desc_slow: Option<f64>,
    pub lift_check: Option<f64>,
    pub hover_check: Option<f64>,
    pub go_round: Option<f64>,
    pub vy_rate: Option<f64>,
    pub quarter_aft: Option<f64>,
    pub quarter_port: Option<f64>,
}
impl TransportOpts {
    /// Every option undefined.
    #[allow(clippy::too_many_arguments)]
    pub const fn base(
        cruise: f64,
        a_dec: f64,
        stop: f64,
        glide: f64,
        flat: f64,
        hover: f64,
        agl: f64,
        clear: f64,
        kh: f64,
        v_desc: f64,
        v_climb: f64,
        hdg_dist: f64,
        lift_agl: f64,
        spool: f64,
    ) -> Self {
        TransportOpts {
            cruise,
            a_dec,
            stop,
            glide,
            flat,
            hover,
            agl,
            clear,
            kh,
            v_desc,
            v_climb,
            hdg_dist,
            lift_agl,
            spool,
            steep_k: None,
            kpos: None,
            flare_d: None,
            flare_k: None,
            flare_tilt: None,
            flare_a: None,
            v_desc_slow: None,
            lift_check: None,
            hover_check: None,
            go_round: None,
            vy_rate: None,
            quarter_aft: None,
            quarter_port: None,
        }
    }
}

/// A target: the landing zone, the home spot (`{ x, y (ground), z, hdg, vx, vz }`), a held point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Target {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub hdg: Option<f64>,
    pub vx: Option<f64>,
    pub vz: Option<f64>,
    pub vy: Option<f64>,
    pub vx0: Option<f64>,
    pub vz0: Option<f64>,
}
impl Target {
    fn vx(&self) -> f64 {
        crate::or0(self.vx)
    }
    fn vz(&self) -> f64 {
        crate::or0(self.vz)
    }
    fn vy(&self) -> f64 {
        crate::or0(self.vy)
    }
}

/// `AI.cmd`: the guidance (undefined fields are `None`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TCmd {
    pub vx: Option<f64>,
    pub vz: Option<f64>,
    pub vy: Option<f64>,
    pub hdg: Option<f64>,
    pub ax: Option<f64>,
    pub az: Option<f64>,
    pub speed: Option<f64>,
    pub dist: Option<f64>,
    pub closing: Option<f64>,
    pub h_des: Option<f64>,
    pub tilt: Option<f64>,
    pub a_max: Option<f64>,
    pub coll_fix: Option<f64>,
    pub pitch: Option<f64>,
    pub roll: Option<f64>,
    pub ground: bool,
    pub turning: bool,
}
impl TCmd {
    /// What the rotary pilot reads of it.
    pub fn pilot_cmd(&self) -> Cmd {
        Cmd {
            vx: self.vx,
            vz: self.vz,
            vy: self.vy,
            hdg: self.hdg,
            ax: self.ax,
            az: self.az,
            tilt: self.tilt,
            coll_fix: self.coll_fix,
            kv: None,
            a_max: self.a_max,
            pitch: self.pitch,
            roll: self.roll,
        }
    }
}

/// The world as the transport AI reads it.
pub trait TransportWorld {
    fn ground_y(&self, x: f64, z: f64) -> f64;
    /// The highest ground from (x, z) along (ux, uz) for L metres.
    fn floor_along(&self, x: f64, z: f64, ux: f64, uz: f64, l: f64) -> f64;
}

/// `approach(st, tgt, o, world, out)`: the closing speed from the distance, the height from the glide path near the
/// LZ and the terrain ahead far from it, the heading, the braking fed forward.
pub fn approach(st: &State, tgt: &Target, o: &TransportOpts, world: &dyn TransportWorld, out: &mut TCmd) {
    let dx = tgt.x - st.x;
    let dz = tgt.z - st.z;
    let d = m::hypot2(dx, dz);
    let d = if truthy(d) { d } else { 1e-6 };
    let ux = dx / d;
    let uz = dz / d;
    // too high above the hover point to get down in time at vDesc: slow down (a steep approach, flown slowly)
    let above = st.y - (tgt.y + o.hover);
    let steep = if above > 8.0 { max(4.0, (d - o.stop) * o.v_desc * o.steep_k.unwrap_or(1.6) / above) } else { 1e9 };
    let vs = (2.0 * o.a_dec * max(0.0, d - o.stop)).sqrt();
    let vc = min(min(min(o.cruise, vs), d * o.kpos.unwrap_or(0.22)), steep);
    out.vx = Some(tgt.vx() + ux * vc);
    out.vz = Some(tgt.vz() + uz * vc);
    let kp = o.kpos.unwrap_or(0.22);
    let brake = if vc == vs && vs < o.cruise && d > 12.0 {
        o.a_dec * (if d < o.flare_d.unwrap_or(70.0) && vc > 5.0 { o.flare_k.unwrap_or(1.5) } else { 1.0 })
    } else if vc == d * kp && vc < o.cruise {
        kp * vc
    } else {
        0.0
    };
    out.ax = Some(-ux * brake);
    out.az = Some(-uz * brake);
    out.dist = Some(d);
    out.closing = Some(vc);
    let fl =
        brake > 0.0 && o.flare_tilt.is_some_and(truthy) && m::hypot2(st.vx - tgt.vx(), st.vz - tgt.vz()) > vc + 0.5;
    out.tilt = if fl { o.flare_tilt } else { None };
    out.a_max = if fl { o.flare_a } else { None };
    // terrain floor along the way (look-ahead grows with speed) and close round the aircraft
    let look = min(d, 60.0 + 6.0 * m::hypot2(st.vx, st.vz));
    let clr = o.hover - 1.0 + (o.clear - o.hover + 1.0) * clamp((d - o.flat) / 120.0, 0.0, 1.0);
    let floor = world.floor_along(st.x, st.z, ux, uz, look) + clr;
    let glide = tgt.y + o.hover + max(0.0, d - o.flat) * m::tan(o.glide);
    let gs0 = m::hypot2(st.vx, st.vz);
    let cruise_h = max(floor, world.floor_along(st.x, st.z, ux, uz, min(d, max(400.0, gs0 * 14.0))) + o.agl);
    let h_des = max(min(cruise_h, glide), floor);
    out.h_des = Some(h_des);
    {
        let need = h_des - st.y;
        if need > 25.0 && d > o.flat {
            let k = clamp(1.0 - (need - 25.0) / 120.0, 0.3, 1.0);
            if vc > o.cruise * k {
                out.vx = Some(tgt.vx() + ux * o.cruise * k);
                out.vz = Some(tgt.vz() + uz * o.cruise * k);
            }
        }
    }
    // ground ahead above the aircraft: the forward speed is held to what the climb rate clears in time
    if d > o.flat {
        let l = min(d, max(400.0, gs0 * 14.0));
        let mut d_obst = -1.0;
        let mut h_max = -1e9;
        let mut s = 12.0;
        while s <= l {
            let gy = world.ground_y(st.x + ux * s, st.z + uz * s);
            if gy > h_max {
                h_max = gy;
            }
            if d_obst < 0.0 && gy > st.y - 2.0 {
                d_obst = s;
            }
            s += 12.0;
        }
        if d_obst > 0.0 {
            let t_climb = max(0.1, (h_max + o.clear - st.y) / o.v_climb);
            let v_safe = max(2.0, (d_obst - 15.0) / t_climb);
            let v_now = m::hypot2(out.vx.unwrap() - tgt.vx(), out.vz.unwrap() - tgt.vz());
            if v_now > v_safe {
                out.vx = Some(tgt.vx() + ux * v_safe);
                out.vz = Some(tgt.vz() + uz * v_safe);
            }
        }
    }
    // descent limit: below ~40 kt keep it under vDescSlow (vortex ring)
    let vd = if m::hypot2(st.vx - tgt.vx(), st.vz - tgt.vz()) < 20.0 {
        min(o.v_desc, o.v_desc_slow.unwrap_or(3.5))
    } else {
        o.v_desc
    };
    out.vy = Some(clamp((h_des - st.y) * o.kh, -vd, o.v_climb) + tgt.vy());
    // heading: along the track while far, the landing heading in the last part
    let track_hdg = m::atan2(-out.vx.unwrap() + tgt.vx(), -out.vz.unwrap() + tgt.vz());
    out.hdg = if d > o.hdg_dist { if vc > 3.0 { Some(track_hdg) } else { None } } else { tgt.hdg };
    if out.hdg.is_none() {
        out.hdg = Some(st.yaw);
    }
    // slow and pointing the wrong way (just off the deck): turn onto the track in the hover first, then go
    let gs = m::hypot2(st.vx - tgt.vx(), st.vz - tgt.vz());
    let herr = wrap(track_hdg - st.yaw).abs();
    if d > o.hdg_dist && gs < 12.0 && herr > 0.5 {
        out.hdg = Some(track_hdg);
        out.vx = Some(tgt.vx0.unwrap_or(st.vx * 0.9));
        out.vz = Some(tgt.vz0.unwrap_or(st.vz * 0.9));
        out.ax = Some(0.0);
        out.az = Some(0.0);
        out.turning = true;
    }
    out.speed = Some(vc);
}

/// `hold(st, tgt, vy, k, out)`: hold a point (relative to a moving deck) while climbing or descending.
pub fn hold(st: &State, tgt: &Target, vy: f64, k: f64, out: &mut TCmd) {
    out.vx = Some(tgt.vx() + clamp((tgt.x - st.x) * k, -4.0, 4.0));
    out.vz = Some(tgt.vz() + clamp((tgt.z - st.z) * k, -4.0, 4.0));
    out.vy = Some(vy);
    out.hdg = Some(tgt.hdg.unwrap_or(st.yaw));
    out.ax = Some(0.0);
    out.az = Some(0.0);
    out.speed = Some(0.0);
}

/// `AI.phase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Spool,
    Lift,
    Lift2,
    Transit,
    Rtb,
    Waveoff,
    Hoverchk,
    Hoverchk2,
    Sidestep,
    Descend,
    Descend2,
    Ground,
    Parked,
    Hover,
}
impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Spool => "spool",
            Phase::Lift => "lift",
            Phase::Lift2 => "lift2",
            Phase::Transit => "transit",
            Phase::Rtb => "rtb",
            Phase::Waveoff => "waveoff",
            Phase::Hoverchk => "hoverchk",
            Phase::Hoverchk2 => "hoverchk2",
            Phase::Sidestep => "sidestep",
            Phase::Descend => "descend",
            Phase::Descend2 => "descend2",
            Phase::Ground => "ground",
            Phase::Parked => "parked",
            Phase::Hover => "hover",
        }
    }
    pub fn parse(s: &str) -> Phase {
        match s {
            "spool" => Phase::Spool,
            "lift" => Phase::Lift,
            "lift2" => Phase::Lift2,
            "transit" => Phase::Transit,
            "rtb" => Phase::Rtb,
            "waveoff" => Phase::Waveoff,
            "hoverchk" => Phase::Hoverchk,
            "hoverchk2" => Phase::Hoverchk2,
            "sidestep" => Phase::Sidestep,
            "descend" => Phase::Descend,
            "descend2" => Phase::Descend2,
            "ground" => Phase::Ground,
            "parked" => Phase::Parked,
            "hover" => Phase::Hover,
            _ => panic!("transport phase {s}"),
        }
    }
}

/// The hooks (`hooks`): `lz()` / `home()` -> a target or none; `board(ai, dt)` -> ready (absent: ready);
/// `unload(ai, dt)` -> done; `parked(ai)`; `fouled()` (absent: false); `waveoff(ai)`.
pub trait TransportHooks {
    fn lz(&mut self) -> Option<Target>;
    fn home(&mut self) -> Option<Target> {
        None
    }
    fn board(&mut self, _ai: &TransportAi, _dt: f64) -> Option<bool> {
        None
    }
    fn unload(&mut self, ai: &TransportAi, dt: f64) -> bool;
    fn parked(&mut self, _ai: &TransportAi) {}
    fn fouled(&mut self) -> bool {
        false
    }
    fn waveoff(&mut self, _ai: &TransportAi) {}
}

/// What the AI reads of the flight model (`sim`): `agl`, `landed`, the wheels on the ground (`sim.body.contacts`),
/// the collective at touchdown (`sim.c.coll ?? sim.c.tcl`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SimView {
    pub agl: f64,
    pub landed: bool,
    pub contacts: f64,
    pub coll: Option<f64>,
}

/// `AI.ta`: the landing spot's filtered acceleration.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Track {
    pub vx: f64,
    pub vz: f64,
    pub ax: f64,
    pub az: f64,
    pub ok: bool,
}
/// `AI.spot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub z: f64,
    /// (a home target without a heading writes it undefined: then held at the present heading)
    pub hdg: Option<f64>,
}
/// `AI.landedAt`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandedAt {
    pub x: f64,
    pub z: f64,
    pub off: f64,
    pub t: f64,
}
/// A line of `AI.woLog`: why, distance, relative speed, closing speed, height above the plan (each `+x.toFixed(n)`).
#[derive(Clone, Debug, PartialEq)]
pub struct WaveoffLine {
    pub why: &'static str,
    pub dist: f64,
    pub rel: f64,
    pub closing: f64,
    pub high: f64,
}

/// `createTransportAI(o, hooks)` (the hooks are passed to every step).
#[derive(Clone, Debug, PartialEq)]
pub struct TransportAi {
    pub phase: Phase,
    pub t: f64,
    pub cmd: TCmd,
    pub o: TransportOpts,
    pub spot: Option<Spot>,
    pub landed_at: Option<LandedAt>,
    /// `[+tAll.toFixed(1), phase]`
    pub log: Vec<(f64, Phase)>,
    pub t_all: f64,
    pub ta: Track,
    // added on first use
    pub chk: Option<f64>,
    pub gate_off: bool,
    pub waveoffs: Option<f64>,
    pub why: Option<&'static str>,
    pub wo_log: Vec<WaveoffLine>,
    pub wo_hdg: Option<f64>,
    pub c0: Option<f64>,
}

impl TransportAi {
    pub fn new(o: TransportOpts) -> Self {
        TransportAi {
            phase: Phase::Spool,
            t: 0.0,
            cmd: TCmd::default(),
            o,
            spot: None,
            landed_at: None,
            log: Vec::new(),
            t_all: 0.0,
            ta: Track::default(),
            chk: None,
            gate_off: false,
            waveoffs: None,
            why: None,
            wo_log: Vec::new(),
            wo_hdg: None,
            c0: None,
        }
    }
    /// `AI.set(p)`.
    pub fn set(&mut self, p: Phase) {
        if p != self.phase {
            self.log.push((to_fixed_num(self.t_all, 1), p));
            self.phase = p;
            self.t = 0.0;
        }
    }
    /// `AI.track(tgt, dt)`: the landing spot's acceleration, filtered from its velocity.
    pub fn track(&mut self, tgt: &Target, dt: f64) -> Track {
        let t = &mut self.ta;
        let vx = tgt.vx();
        let vz = tgt.vz();
        if t.ok && dt > 0.0 {
            let k = min(1.0, dt / 0.8);
            t.ax += (clamp((vx - t.vx) / dt, -3.0, 3.0) - t.ax) * k;
            t.az += (clamp((vz - t.vz) / dt, -3.0, 3.0) - t.az) * k;
        } else {
            t.ax = 0.0;
            t.az = 0.0;
        }
        t.vx = vx;
        t.vz = vz;
        t.ok = true;
        *t
    }
    /// `AI.homing()`.
    pub fn homing(&self) -> bool {
        matches!(self.phase, Phase::Rtb | Phase::Sidestep | Phase::Hoverchk2 | Phase::Descend2 | Phase::Parked)
    }
    /// `AI.goHome()`.
    pub fn go_home(&mut self) {
        if !self.homing() {
            self.set(if matches!(self.phase, Phase::Ground | Phase::Spool) { Phase::Lift2 } else { Phase::Rtb });
        }
    }
    /// `AI.quarter(t)`: the hover point off a ship's port quarter, at the hover height.
    pub fn quarter(&self, t: &Target) -> Target {
        let h = t.hdg.unwrap_or(0.0);
        let fx = -m::sin(h);
        let fz = -m::cos(h);
        let lx = -fz * -1.0;
        let lz = fx * -1.0;
        let aft = self.o.quarter_aft.unwrap_or(26.0);
        let port = self.o.quarter_port.unwrap_or(22.0);
        Target { x: t.x - fx * aft + lx * port, z: t.z - fz * aft + lz * port, hdg: Some(h), ..*t }
    }

    /// `AI.step(st, sim, dt, world)`.
    pub fn step(
        &mut self,
        st: &State,
        sim: &SimView,
        dt: f64,
        world: &dyn TransportWorld,
        hooks: &mut dyn TransportHooks,
    ) -> TCmd {
        let o = self.o;
        self.t += dt;
        self.t_all += dt;
        let mut c = self.cmd;
        c.coll_fix = None;
        c.ground = false;
        c.pitch = None;
        c.roll = None;
        c.tilt = None;
        c.a_max = None;
        c.turning = false;
        let vy_prev = c.vy.unwrap_or(0.0);
        match self.phase {
            Phase::Spool => {
                // engines to flight rpm, rotors spinning up on the deck
                if self.spot.is_none() {
                    self.spot = Some(Spot { x: st.x, z: st.z, hdg: Some(st.yaw) });
                }
                let h = hooks.home();
                if let Some(h) = h {
                    // Object.assign(AI.spot, { x, z, hdg })
                    self.spot = Some(Spot { x: h.x, z: h.z, hdg: h.hdg });
                }
                let sp = self.spot.unwrap();
                let t = Target {
                    x: sp.x,
                    z: sp.z,
                    hdg: sp.hdg,
                    vx: h.map_or(Some(0.0), |h| h.vx),
                    vz: h.map_or(Some(0.0), |h| h.vz),
                    ..Target::default()
                };
                hold(st, &t, 0.0, 0.0, &mut c);
                c.coll_fix = Some(0.0);
                c.ground = true;
                self.cmd = c;
                let ready = hooks.board(self, dt).unwrap_or(true);
                if self.t > o.spool && ready {
                    self.set(Phase::Lift);
                }
            }
            Phase::Lift | Phase::Lift2 => {
                // straight up off the deck / pad, keeping station over it, then away
                let h = if self.phase == Phase::Lift { hooks.home() } else { None };
                let sp = self.spot.expect("lift without a spot");
                let tgt = h.unwrap_or(Target {
                    x: sp.x,
                    z: sp.z,
                    hdg: sp.hdg,
                    vx: Some(0.0),
                    vz: Some(0.0),
                    ..Target::default()
                });
                let vy = if sim.agl < 1.0 { 1.2 } else { clamp((o.lift_agl + 2.0 - sim.agl) * 0.6, 0.5, 3.0) };
                hold(st, &tgt, vy, 0.22, &mut c);
                if let Some(h) = h {
                    let t = self.track(&h, dt);
                    c.ax = Some(c.ax.unwrap() + t.ax);
                    c.az = Some(c.az.unwrap() + t.az);
                    c.vy = Some(c.vy.unwrap() + h.vy());
                }
                if sim.agl > o.lift_agl {
                    self.chk = Some(crate::or0(self.chk) + dt);
                    if self.chk.unwrap() > o.lift_check.unwrap_or(1.2) {
                        self.chk = Some(0.0);
                        self.set(if self.phase == Phase::Lift { Phase::Transit } else { Phase::Rtb });
                    }
                }
            }
            Phase::Transit | Phase::Rtb => 'arm: {
                let tgt = if self.phase == Phase::Transit { hooks.lz() } else { hooks.home() };
                let Some(mut tgt) = tgt else {
                    self.set(Phase::Hover);
                    break 'arm;
                };
                // ship recovery: come to a hover off the deck's port quarter first (then sidestep over the spot)
                let ship = self.phase == Phase::Rtb && m::hypot2(tgt.vx(), tgt.vz()) > 0.5;
                if ship {
                    tgt = self.quarter(&tgt);
                }
                approach(st, &tgt, &o, world, &mut c);
                {
                    let t = self.track(&tgt, dt);
                    c.ax = Some(c.ax.unwrap() + t.ax);
                    c.az = Some(c.az.unwrap() + t.az);
                }
                let rel = m::hypot2(st.vx - tgt.vx(), st.vz - tgt.vz());
                let dist = c.dist.unwrap();
                // approach gates: established and not far above the glide path at ~250 m; slow enough at short final; a clear zone
                if self.phase == Phase::Transit && !self.gate_off && self.t > 6.0 {
                    let toward =
                        ((st.vx - tgt.vx()) * (tgt.x - st.x) + (st.vz - tgt.vz()) * (tgt.z - st.z)) / max(dist, 1.0);
                    let closing = c.closing.unwrap();
                    let h_des = c.h_des.unwrap();
                    let why = if dist < 280.0 && dist > 150.0 && st.y - h_des > 40.0 {
                        Some("high")
                    } else if dist < 40.0 && toward > 1.6 * closing + 5.0 {
                        Some("fast")
                    } else if dist < 140.0 && hooks.fouled() {
                        Some("fouled")
                    } else {
                        None
                    };
                    if let Some(why) = why {
                        self.waveoffs = Some(crate::or0(self.waveoffs) + 1.0);
                        self.why = Some(why);
                        self.wo_log.push(WaveoffLine {
                            why,
                            dist: to_fixed_num(dist, 0),
                            rel: to_fixed_num(rel, 1),
                            closing: to_fixed_num(closing, 1),
                            high: to_fixed_num(st.y - h_des, 1),
                        });
                        let wx = if truthy(st.vx) { st.vx } else { 1e-3 };
                        let wz = if truthy(st.vz) { st.vz } else { 1e-3 };
                        self.wo_hdg = Some(m::atan2(-wx, -wz));
                        self.set(Phase::Waveoff);
                        break 'arm;
                    }
                }
                if dist < o.stop + 1.5 && rel < 1.5 && (st.y - (tgt.y + o.hover)).abs() < 3.0 {
                    self.set(if self.phase == Phase::Transit {
                        Phase::Hoverchk
                    } else if ship {
                        Phase::Sidestep
                    } else {
                        Phase::Hoverchk2
                    });
                }
            }
            Phase::Waveoff => {
                // power on, straight ahead, climb away; then round again (climb first, then accelerate)
                let wh = self.wo_hdg.unwrap_or(f64::NAN);
                let fx = -m::sin(wh);
                let fz = -m::cos(wh);
                let sp = min(o.cruise * 0.6, 30.0) * clamp((self.t - 1.5) / 4.0, 0.25, 1.0);
                c.vx = Some(fx * sp);
                c.vz = Some(fz * sp);
                c.ax = Some(0.0);
                c.az = Some(0.0);
                c.hdg = Some(wh);
                let floor = world.floor_along(st.x, st.z, fx, fz, 120.0);
                c.vy = Some(clamp((max(floor + o.clear + 10.0, st.y + 10.0) - st.y) * 0.5, 2.5, o.v_climb));
                let lz = hooks.lz();
                let far = match lz {
                    None => true,
                    Some(lz) => m::hypot2(lz.x - st.x, lz.z - st.z) > o.go_round.unwrap_or(320.0),
                };
                if self.t > 9.0 && st.y > floor + o.clear && (far || self.t > 45.0) {
                    self.gate_off = crate::or0(self.waveoffs) >= 2.0 && self.waveoffs.is_some();
                    self.cmd = c;
                    hooks.waveoff(self);
                    self.set(Phase::Transit);
                }
            }
            Phase::Hoverchk | Phase::Hoverchk2 => 'arm: {
                // stabilized hover over the spot: power check, then set it down
                let tgt = if self.phase == Phase::Hoverchk { hooks.lz() } else { hooks.home() };
                let Some(tgt) = tgt else {
                    self.set(Phase::Hover);
                    break 'arm;
                };
                hold(st, &tgt, clamp((tgt.y + o.hover - st.y) * 0.6, -1.0, 1.0), 0.25, &mut c);
                let off = m::hypot2(tgt.x - st.x, tgt.z - st.z);
                let rel = m::hypot2(st.vx - tgt.vx(), st.vz - tgt.vz());
                let next = if self.phase == Phase::Hoverchk { Phase::Descend } else { Phase::Descend2 };
                if self.t > o.hover_check.unwrap_or(2.0) && off < 2.0 && rel < 0.8 {
                    self.set(next);
                }
                if self.t > 12.0 {
                    self.set(next);
                }
            }
            Phase::Sidestep => 'arm: {
                // from the hover off the port quarter, slide across and over the spot, matching the deck
                let Some(tgt) = hooks.home() else {
                    self.set(Phase::Hover);
                    break 'arm;
                };
                hold(st, &tgt, clamp((tgt.y + o.hover - st.y) * 0.6, -1.0, 1.0), 0.3, &mut c);
                if m::hypot2(tgt.x - st.x, tgt.z - st.z) < 2.5 {
                    self.set(Phase::Hoverchk2);
                }
            }
            Phase::Descend | Phase::Descend2 => 'arm: {
                // vertical descent over the spot, slowing toward the ground
                let tgt = if self.phase == Phase::Descend { hooks.lz() } else { hooks.home() };
                let Some(tgt) = tgt else {
                    self.set(Phase::Hover);
                    break 'arm;
                };
                let agl = sim.agl;
                let off = m::hypot2(tgt.x - st.x, tgt.z - st.z);
                let rel = m::hypot2(st.vx - tgt.vx(), st.vz - tgt.vz());
                // hold ~3 m until settled over a moving / turning spot, then put it down
                let t = self.track(&tgt, dt);
                let settled = off < 2.5 && rel < 0.7 && (m::hypot2(t.ax, t.az) < 0.2 || self.t > 25.0);
                let vy = if settled || agl > 3.5 {
                    -clamp(0.25 + agl * 0.3, 0.3, 2.2)
                } else {
                    clamp((3.0 - agl) * 0.6, -0.4, 0.8)
                };
                hold(st, &tgt, vy, 0.22, &mut c);
                c.ax = Some(t.ax);
                c.az = Some(t.az);
                if off > 6.0 && agl > 2.0 {
                    // blown off the spot: go round
                    self.set(if self.phase == Phase::Descend { Phase::Transit } else { Phase::Rtb });
                }
                // down: on the wheels (or any wheel on, low): stop flying the spot, collective down
                let wheels = sim.contacts;
                if sim.landed || wheels >= 3.0 || (wheels >= 1.0 && agl < 0.4) {
                    self.landed_at = Some(LandedAt { x: st.x, z: st.z, off, t: self.t_all });
                    self.spot = Some(Spot { x: st.x, z: st.z, hdg: Some(st.yaw) });
                    self.c0 = Some(sim.coll.unwrap_or(0.35));
                    // (the phase may have just been changed to transit / rtb above: the JS then lands as 'parked')
                    self.set(if self.phase == Phase::Descend { Phase::Ground } else { Phase::Parked });
                }
            }
            Phase::Ground | Phase::Parked => {
                // collective down, sit on the wheels; unload / stow
                let tgt = if self.phase == Phase::Parked { hooks.home() } else { None };
                let t = Target {
                    x: st.x,
                    z: st.z,
                    hdg: Some(st.yaw),
                    vx: tgt.map_or(Some(0.0), |t| t.vx),
                    vz: tgt.map_or(Some(0.0), |t| t.vz),
                    ..Target::default()
                };
                hold(st, &t, -0.5, 0.0, &mut c);
                // collective down from where it was at touchdown
                c.coll_fix = Some(max(0.0, min(self.c0.unwrap_or(0.35), 0.7) - self.t * 0.3));
                c.ground = true;
                self.cmd = c;
                if self.phase == Phase::Ground && self.t > 1.5 && hooks.unload(self, dt) {
                    self.spot = Some(Spot { x: st.x, z: st.z, hdg: Some(st.yaw) });
                    self.set(Phase::Lift2);
                }
                if self.phase == Phase::Parked && self.t > 1.5 {
                    hooks.parked(self);
                }
            }
            Phase::Hover => {
                // nothing to do: hold here
                let t = Target { x: st.x, z: st.z, hdg: Some(st.yaw), ..Target::default() };
                hold(st, &t, clamp((20.0 - sim.agl) * 0.3, -1.0, 1.0), 0.3, &mut c);
                if self.t > 1.0 && hooks.home().is_some() {
                    self.set(Phase::Rtb);
                }
            }
        }
        // no steps in the climb / descent command
        let r = o.vy_rate.unwrap_or(1.5) * dt;
        c.vy = Some(vy_prev + clamp(c.vy.unwrap_or(0.0) - vy_prev, -r, r));
        self.cmd = c;
        c
    }
}
