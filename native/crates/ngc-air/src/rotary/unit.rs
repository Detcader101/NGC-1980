//! One transport on a mission, the whole thing: port of `game/js/units/air/rotary/ch46unit.js` (`createCH46Unit`) and
//! `mv22unit.js` (`createMV22Unit`): the flight model, the AI pilot's hands, the mission AI, the Marines / machine
//! troopers in the back (the people's squad, by handle), the loading on deck. The exterior model is the renderer's:
//! this module keeps its place (`model.group`'s position and quaternion as last synced: the ramp's path and the door
//! guns are read off it) and the numbers the JS takes from it (the ramp's lip, the gun mounts).
//!
//! The hooks the mission AI calls (transportai.js) are rotary.js's and the unit's together, in the JS's chain: `lz`
//! (`u.lz`), `home` (the deck spot or the home pad), `board` (embark.js), `fouled` (another transport on the zone),
//! `unload` (the unit's ramp and troops; rotary.js's hand-over of the troops to the ground war or to a squad of its
//! own; the casevac's wounded after the landing), `parked`.

use super::ch46::{Ch46, Ctl as Ch46Ctl, Env as Ch46Env, ch46 as C46};
use super::ch46ai::{CH46_AI, fly_ch46};
use super::embark::Embark;
use super::host::{
    AiWorld, Id, Kind, Pose, RotTarget, RotWorld, SquadId, SquadRec, UnitRec, home_of, pad_slots, spot_deck,
};
use super::mv22::{Ctl as Mv22Ctl, Env as Mv22Env, MV22_PILOT, Mv22, spec as M22};
use super::mv22ai::{MV22_AI, fly_mv22};
use super::pilot::{CH46_PILOT, Pilot, state_of};
use super::rb::{Body, Ground, Surf};
use super::tiltpilot::TiltPilot;
use super::transportai::{Phase, SimView, Target, TransportAi, TransportHooks};
use crate::{max, min};
use ngc_core::dice::{Dice, rnd};
use ngc_core::jsmath as m;
use ngc_core::three::{Quaternion, Vector3};

/// ch46model.js `RAMP_END` (the lowered ramp's lip, local).
pub const CH46_RAMP_END: [f64; 3] = [0.0, -1.7949414918153572, 7.2590907218112175];
/// ch46model.js `GUNS` (the door guns' mounts: right crew door, left window; local).
pub const CH46_GUNS: [[f64; 3]; 2] = [[1.1, 0.2, -4.2], [-1.1, 0.2, -3.9]];
/// mv22model.js `RAMP_END`.
pub const MV22_RAMP_END: [f64; 3] = [0.0, -2.22, 7.544333540888328];

/// The ground the flight models fly over (`env`: groundY, water, surfVel), as rb.js's callbacks.
pub struct GroundFns<'a> {
    gy: Box<dyn Fn(f64, f64) -> f64 + 'a>,
    wa: Box<dyn Fn(f64, f64) -> bool + 'a>,
    sv: Box<dyn Fn(f64, f64) -> Option<Surf> + 'a>,
}
impl GroundFns<'_> {
    pub fn ground(&self) -> Ground<'_> {
        Ground { ground_y: &*self.gy, water: Some(&*self.wa), surf_vel: Some(&*self.sv) }
    }
}
pub fn ground(w: &dyn RotWorld) -> GroundFns<'_> {
    GroundFns {
        gy: Box::new(move |x, z| w.ground_y(x, z)),
        wa: Box::new(move |x, z| w.water(x, z)),
        sv: Box::new(move |x, z| w.surf_vel(x, z).map(|s| Surf { vx: s.vx, vz: s.vz, w: s.w, cx: s.cx, cz: s.cz })),
    }
}

/// The airframe, its pilot's hands and their own fields.
#[derive(Clone, Debug, PartialEq)]
pub enum Airframe {
    /// The CH-46E; `c_max`: the pilot's torque ceiling (`P.cMax`); the door gunners' aim and fire (`U.gunAim`,
    /// `U.gunFiring`: set by the war's side, read by the model).
    Ch46 { s: Box<Ch46>, p: Pilot, c_max: Option<f64>, engines: bool, gun_aim: Option<Vector3>, gun_firing: bool },
    /// The MV-22B on its tilt pilot.
    Mv22 { s: Box<Mv22>, p: TiltPilot, c_max: Option<f64> },
}
impl Airframe {
    pub fn body(&self) -> &Body {
        match self {
            Airframe::Ch46 { s, .. } => &s.body,
            Airframe::Mv22 { s, .. } => &s.body,
        }
    }
    pub fn body_mut(&mut self) -> &mut Body {
        match self {
            Airframe::Ch46 { s, .. } => &mut s.body,
            Airframe::Mv22 { s, .. } => &mut s.body,
        }
    }
    pub fn agl(&self) -> f64 {
        match self {
            Airframe::Ch46 { s, .. } => s.agl,
            Airframe::Mv22 { s, .. } => s.agl,
        }
    }
    pub fn dead(&self) -> Option<&'static str> {
        match self {
            Airframe::Ch46 { s, .. } => s.dead,
            Airframe::Mv22 { s, .. } => s.dead,
        }
    }
    pub fn set_eng_ok(&mut self, k: usize, ok: bool) {
        match self {
            Airframe::Ch46 { s, .. } => s.eng[k].ok = ok,
            Airframe::Mv22 { s, .. } => s.eng[k].ok = ok,
        }
    }
    /// What the mission AI reads of the flight model.
    pub fn sim_view(&self) -> SimView {
        match self {
            Airframe::Ch46 { s, .. } => {
                SimView { agl: s.agl, landed: s.landed, contacts: s.body.contacts, coll: Some(s.c.coll) }
            }
            Airframe::Mv22 { s, .. } => {
                SimView { agl: s.agl, landed: s.landed, contacts: s.body.contacts, coll: Some(s.c.tcl) }
            }
        }
    }
}

/// `createCH46Unit(o)` / `createMV22Unit(o)` (`U`).
#[derive(Clone, Debug, PartialEq)]
pub struct TransportUnit {
    pub kind: Kind,
    pub side: u8,
    pub craft: Airframe,
    pub ai: TransportAi,
    pub squad: SquadId,
    /// The stick's size (`o.squad`).
    pub n: f64,
    pub ramp: f64,
    pub ramp_t: f64,
    pub unload_t: f64,
    pub deployed: bool,
    pub time: f64,
    pub dead: Option<&'static str>,
    pub ev: Option<&'static str>,
    pub parked: bool,
    pub squad_external: bool,
    /// The MV-22's stowing (`U.fold`, `U.folding`, `U.parkT`).
    pub fold: f64,
    pub folding: bool,
    pub park_t: Option<f64>,
    /// `o.pad` (x, z): where the troops take their posts.
    pub pad: [f64; 2],
    /// The deck spot (`[lx, lz]`) behind `o.deck`.
    pub spot: Option<[f64; 2]>,
    pub pose: Pose,
    pub embark: Option<Embark>,
    /// The casevac has the unload hook (casevac.js, after the landing).
    pub casevac: bool,
}

/// What rotary.js lends the unit for a frame (the closures over `u` in the JS).
pub struct UnitCtx<'a> {
    pub id: Id,
    pub side: u8,
    pub spot: Option<[f64; 2]>,
    pub lz: Option<Target>,
    pub target: RotTarget,
    /// `u.p` as the war's record has it (the unit's update writes it after).
    pub p: Vector3,
    pub squad_unit: &'a mut Option<Id>,
    pub dead: &'a mut bool,
    pub stowed: &'a mut bool,
    pub squads: &'a mut Vec<SquadRec>,
}

impl TransportUnit {
    /// The unit as `makeCH46` / `makeMV22` build it (`o.board`: always; `o.deck`: when it took a deck spot).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: Kind,
        side: u8,
        start: [f64; 3],
        yaw: f64,
        pad: [f64; 2],
        spot: Option<[f64; 2]>,
        _modex: Option<f64>,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
    ) -> TransportUnit {
        let gr = ground(w);
        let (craft, n, q, ai, ramp_end, jersey) = match kind {
            Kind::Ch46 => {
                let mut s = Box::new(Ch46::new(9.81));
                let mut p = Pilot::new(CH46_PILOT);
                let n = 13.0;
                s.payload = n * C46::MARINE_KG;
                s.reset([start[0], start[1] + C46::CG_H + 0.05, start[2]], yaw, true, Some(&gr.ground()));
                p.reset(0.0);
                w.model(kind, d);
                let q = w.squad_new(1, n, "marine", d);
                let craft = Airframe::Ch46 { s, p, c_max: None, engines: true, gun_aim: None, gun_firing: false };
                (craft, n, q, TransportAi::new(CH46_AI), CH46_RAMP_END, "yellow")
            }
            Kind::Mv22 => {
                let mut s = Box::new(Mv22::new(9.81));
                let n = 12.0;
                s.payload = n * M22::TROOPER_KG;
                s.reset([start[0], start[1] + M22::CG_H + 0.05, start[2]], yaw, true, Some(&gr.ground()), 90.0);
                let mut p = TiltPilot::new(MV22_PILOT);
                p.reset(&s, 0.0);
                w.model(kind, d);
                let q = w.squad_new(2, n, "machine", d);
                (Airframe::Mv22 { s, p, c_max: None }, n, q, TransportAi::new(MV22_AI), MV22_RAMP_END, "cyan")
            }
            k => panic!("no transport unit of kind {k:?}"),
        };
        // loading on the deck / pad before lift-off, with the deck crew on a ship's spot
        let deck = || if spot.is_some() { spot_deck(w, side, spot) } else { None };
        let embark = Some(Embark::new(kind, ramp_end, q, deck, jersey, w, d));
        TransportUnit {
            kind,
            side,
            craft,
            ai,
            squad: q,
            n,
            ramp: 0.0,
            ramp_t: 0.0,
            unload_t: 0.0,
            deployed: false,
            time: 0.0,
            dead: None,
            ev: None,
            parked: false,
            squad_external: false,
            fold: 0.0,
            folding: false,
            park_t: None,
            pad,
            spot,
            pose: Pose::default(),
            embark,
            casevac: false,
        }
    }

    /// `U.sync(dt, time)`: the model to the flight model (the animation's inputs are the renderer's).
    pub fn sync(&mut self) {
        let b = self.craft.body();
        self.pose =
            Pose { p: Vector3::new(b.pos[0], b.pos[1], b.pos[2]), q: Quaternion::new(b.q[0], b.q[1], b.q[2], b.q[3]) };
    }

    fn cg(&self) -> f64 {
        if self.kind == Kind::Mv22 { M22::CG_H } else { C46::CG_H }
    }

    /// `U.embark.hold(CG_H)`.
    fn hold(&mut self, w: &dyn RotWorld) {
        let cg = self.cg();
        let dead = self.dead.is_some() || self.craft.dead().is_some();
        let spool = self.ai.phase == Phase::Spool;
        let (side, spot) = (self.side, self.spot);
        if let Some(e) = &self.embark {
            let deck = || if spot.is_some() { spot_deck(w, side, spot) } else { None };
            e.hold(cg, spool, dead, deck, self.craft.body_mut());
        }
    }

    /// `U.update(dt, time)`: the pilot works at >= 30 Hz however long the frame (a 0.1 s frame = 3 control steps).
    pub fn update(&mut self, dt: f64, time: f64, w: &dyn RotWorld, d: &mut dyn Dice, ctx: &mut UnitCtx) {
        self.time = time;
        let ns = max(1.0, (dt * 30.0 - 1e-6).ceil());
        let h = dt / ns;
        let gr = ground(w);
        let aiw = AiWorld(w);
        let mut i = 0.0;
        while i < ns && self.dead.is_none() {
            self.hold(w);
            let st = state_of(self.craft.body());
            let sim = self.craft.sim_view();
            let casevac = self.casevac;
            let cmd = {
                let TransportUnit {
                    kind,
                    craft,
                    ai,
                    squad,
                    n,
                    ramp,
                    ramp_t,
                    unload_t,
                    deployed,
                    parked,
                    squad_external,
                    folding,
                    park_t,
                    pad,
                    pose,
                    embark,
                    casevac: casevac_next,
                    ..
                } = self;
                let mut hk = Hooks {
                    w,
                    d: &mut *d,
                    kind: *kind,
                    body_pos: craft.body().pos,
                    squad: *squad,
                    n: *n,
                    ramp: *ramp,
                    ramp_t,
                    unload_t,
                    deployed,
                    parked,
                    squad_external,
                    folding,
                    park_t,
                    pad: *pad,
                    pose: *pose,
                    embark: embark.as_mut(),
                    casevac,
                    casevac_next,
                    ctx: &mut *ctx,
                };
                ai.step(&st, &sim, h, &aiw, &mut hk)
            };
            let folding = self.folding;
            let fold = self.fold;
            let e = match &mut self.craft {
                Airframe::Ch46 { s, p, c_max, engines, .. } => {
                    let c = fly_ch46(s, p, c_max, &st, &cmd, h);
                    let mut ctl = Ch46Ctl {
                        coll: Some(c.coll),
                        lon: Some(c.lon),
                        lat: Some(c.lat),
                        ped: Some(c.ped),
                        ..Default::default()
                    };
                    if !*engines {
                        ctl.eng = [Some(false), Some(false)];
                    }
                    s.step(h, &ctl, &Ch46Env { ground: gr.ground(), mods: None, rho: None, floats: false })
                }
                Airframe::Mv22 { s, p, c_max } => {
                    let agl = s.agl;
                    let c = fly_mv22(s, p, c_max, &st, &cmd, h, agl, folding && fold > 0.45);
                    let mut ctl = Mv22Ctl {
                        tcl: Some(c.tcl),
                        lon: Some(c.lon),
                        lat: Some(c.lat),
                        ped: Some(c.ped),
                        nac: Some(c.nac),
                        gear: Some(c.gear),
                        flap: Some(c.flap),
                        ..Default::default()
                    };
                    if folding {
                        // shut down and brake the rotors for the fold
                        ctl.eng = [Some(false), Some(false)];
                        ctl.rotor_brake = true;
                    }
                    s.step(h, &ctl, &Mv22Env { ground: gr.ground(), mods: None, rho: None, floats: false })
                }
            };
            self.ev = e.or(self.ev);
            if let Some(dd) = self.craft.dead() {
                self.dead = Some(dd);
            }
            self.hold(w);
            i += 1.0;
        }
        // stowing on the carrier: rotors spin down, nacelles to 0, blades fold, wing swings round (here 16 s)
        let k = if self.kind == Kind::Mv22 { 3.0 } else { 2.5 };
        if self.kind == Kind::Mv22 && self.folding {
            self.fold = min(1.0, self.fold + dt / 16.0);
            if self.fold >= 1.0 && !self.parked {
                self.parked = true;
                parked_unit(self.side, self.squad, self.squad_external, ctx, w, d);
            }
        }
        self.ramp += max(-dt / k, min(dt / k, self.ramp_t - self.ramp));
        self.sync();
        let phase = self.ai.phase.as_str();
        let (side, spot, pos) = (self.side, self.spot, self.craft.body().pos);
        if let Some(e) = &mut self.embark {
            let deck = || if spot.is_some() { spot_deck(w, side, spot) } else { None };
            e.update(dt, time, phase, deck, pos, &mut self.ramp_t, self.squad, w, d);
        }
        if !self.squad_external {
            w.squad_update(self.squad, dt, time, Some(&self.pose), d);
        }
    }
}

/// rotary.js's `onParked(U)`: stowed below (the unit is done with); the troops still aboard go with her.
fn parked_unit(_side: u8, q: SquadId, external: bool, ctx: &mut UnitCtx, w: &dyn RotWorld, d: &mut dyn Dice) {
    *ctx.dead = true;
    *ctx.stowed = true;
    if !external {
        w.squad_dispose(q, d);
    }
}

/// The mission AI's hooks for one step.
struct Hooks<'a, 'c> {
    w: &'a dyn RotWorld,
    d: &'a mut dyn Dice,
    kind: Kind,
    body_pos: [f64; 3],
    squad: SquadId,
    n: f64,
    ramp: f64,
    ramp_t: &'a mut f64,
    unload_t: &'a mut f64,
    deployed: &'a mut bool,
    parked: &'a mut bool,
    squad_external: &'a mut bool,
    folding: &'a mut bool,
    park_t: &'a mut Option<f64>,
    pad: [f64; 2],
    pose: Pose,
    embark: Option<&'a mut Embark>,
    /// The casevac's wrapper is in the chain for this call (it took the hook at an earlier landing).
    casevac: bool,
    casevac_next: &'a mut bool,
    ctx: &'a mut UnitCtx<'c>,
}

impl Hooks<'_, '_> {
    /// The unit's own unload (ch46unit.js / mv22unit.js): ramp down, the troops out (up the cabin, down the ramp, out
    /// to the pad), ramp up once they are clear.
    fn unit_unload(&mut self, dt: f64) -> bool {
        let ch = self.kind == Kind::Ch46;
        *self.unload_t += dt;
        *self.ramp_t = 1.0;
        if !*self.deployed && self.ramp > 0.95 {
            let l = |x: f64, y: f64, z: f64| self.pose.to_world(Vector3::new(x, y, z));
            let (e, fy) = if ch { (CH46_RAMP_END, -0.95) } else { (MV22_RAMP_END, -1.25) };
            let mut path = [
                l(0.3, fy, 1.0),
                l(0.0, fy, if ch { 3.9 } else { 4.6 }),
                l(e[0], e[1] + 0.05, e[2]),
                l(e[0], e[1], e[2] + 1.2),
            ];
            path[3].y = self.w.ground_y(path[3].x, path[3].z);
            path[2].y = max(path[2].y, self.w.ground_y(path[2].x, path[2].z));
            let pad = self.pad;
            let b = self.body_pos;
            let a0 = m::atan2(b[2] - pad[1], b[0] - pad[0]);
            let p3: Vec<[f64; 3]> = path.iter().map(|p| [p.x, p.y, p.z]).collect();
            let slots = pad_slots(pad[0], pad[1], self.n, 5.0, 8.5, a0);
            self.w.squad_deploy(self.squad, &p3, &slots, self.d);
            *self.deployed = true;
            *self.unload_t = 0.0;
        }
        if *self.deployed
            && *self.unload_t > 3.0
            && self.w.squad_clear(self.squad, self.body_pos[0], self.body_pos[2], if ch { 12.0 } else { 13.0 })
        {
            *self.ramp_t = 0.0;
            return true;
        }
        false
    }
    /// rotary.js's wrapper: the troops become a ground unit of their own when they come off the ramp.
    fn rotary_unload(&mut self, dt: f64) -> bool {
        let done = self.unit_unload(dt);
        if *self.deployed && self.ctx.squad_unit.is_none() {
            let isl = match self.ctx.target {
                RotTarget::Island(i) => Some(i),
                _ => None,
            };
            let su = if self.w.ground_war() {
                // GROUND WAR hook: the Marines fight as a squad, the troopers come off the ramp as STRIDERs
                let l = self.w.landing(self.ctx.id, self.squad, self.ctx.side, isl, self.d);
                *self.casevac_next = l.casevac;
                l.id
            } else {
                add_squad(
                    self.w,
                    self.d,
                    self.squad,
                    self.ctx.side,
                    isl.expect("troops landed for no island"),
                    if self.kind == Kind::Ch46 { 9.0 } else { 10.0 },
                    self.ctx.squads,
                )
            };
            *self.ctx.squad_unit = Some(su);
            *self.squad_external = true;
        }
        done
    }
}

/// `addSquad(Q, side, I, capTime)`: the troops hold the pad as a unit of the war's (no ground war to take them).
pub fn add_squad(
    w: &dyn RotWorld,
    d: &mut dyn Dice,
    q: SquadId,
    side: u8,
    isl: usize,
    cap_time: f64,
    squads: &mut Vec<SquadRec>,
) -> Id {
    let pad = w.island(isl).pad;
    let hp = w.squad_alive(q);
    let hp_max = w.squad_alive(q);
    let cd = rnd(d, 1.0, Some(3.0));
    let rec = UnitRec {
        id: 0,
        ty: "squad".into(),
        kind: None,
        side,
        p: Vector3::new(pad[0], pad[2] + 1.0, pad[1]),
        v: Vector3::default(),
        yaw: 0.0,
        hp,
        hp_max,
        r: 7.0,
        cd,
        ph: f64::NAN,
        state: None,
        landed: false,
        dead: false,
        dying: false,
        gone: false,
        stowed: false,
        target: RotTarget::Island(isl),
        raid: RotTarget::None,
        home: None,
        reinforce: false,
        phase: None,
        retarget: None,
        cap_time: Some(cap_time),
    };
    let id = w.add_squad_unit(&rec, isl, d);
    squads.push(SquadRec { q, u: id, isl, side, t: 0.0, gone: false });
    id
}

impl TransportHooks for Hooks<'_, '_> {
    fn lz(&mut self) -> Option<Target> {
        self.ctx.lz
    }
    fn home(&mut self) -> Option<Target> {
        Some(home_of(self.w, self.ctx.side, self.ctx.spot))
    }
    fn board(&mut self, ai: &TransportAi, dt: f64) -> Option<bool> {
        let e = self.embark.as_deref_mut()?;
        Some(e.board(ai.t, dt, self.ramp, self.ramp_t, self.squad, self.w, self.d))
    }
    fn unload(&mut self, _ai: &TransportAi, dt: f64) -> bool {
        if !self.casevac {
            return self.rotary_unload(dt);
        }
        let done = self.rotary_unload(dt);
        let (r, ramp) = self.w.casevac_unload(self.ctx.id, self.ctx.p.x, self.ctx.p.z, done, dt, self.d);
        if ramp {
            // (ramp stays down while the wounded are carried aboard)
            *self.ramp_t = 1.0;
        }
        r
    }
    fn parked(&mut self, _ai: &TransportAi) {
        if self.kind == Kind::Ch46 {
            *self.parked = true;
            parked_unit(self.ctx.side, self.squad, *self.squad_external, self.ctx, self.w, self.d);
        } else {
            *self.park_t = Some(match *self.park_t {
                Some(t) if crate::truthy(t) => t,
                _ => 0.0,
            });
            *self.folding = true;
        }
    }
    /// `fouled(u)`: another transport sitting on (or just over) the landing zone.
    fn fouled(&mut self) -> bool {
        let Some(z) = self.ctx.lz else { return false };
        let id = self.ctx.id;
        self.w.units().iter().any(|o| {
            o.id != id
                && o.rot_s
                && o.kind.as_deref() != Some("wasp")
                && !o.dead
                && o.p.is_some_and(|p| m::hypot2(p.x - z.x, p.z - z.z) < 16.0 && p.y < z.y + 15.0)
        })
    }
}
