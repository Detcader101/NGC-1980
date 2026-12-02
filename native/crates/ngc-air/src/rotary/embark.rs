//! Deck / pad loading and the deck crew round a transport: port of `game/js/units/air/rotary/embark.js`
//! (`createEmbark`). The stick waits in two files clear of the rotors, files up the ramp on the troop handler's call,
//! the chock-and-chain men pull the chocks and run clear, the LSE gives the lift-off signal; the airframe is held to
//! its spot (chocked and chained) while the stick boards on a moving deck.
//!
//! What is not this module's: the figures (squad.js, the people's: reached through [`RotWorld`]'s `squad_*` calls by
//! handle), the deck crew's walking and drawing (units/naval/deckcrew.js: `crew_new` / `crew_update` on the members
//! kept here), the crew's group (visual).

use super::host::{CrewId, DeckSpot, Kind, RotWorld, SquadId};
use super::rb::{Body, V3, q_from_ypr, qrot};
use ngc_core::dice::Dice;
use ngc_core::jsmath as m;

/// `LAYOUT[kind]`: where the stick waits, the way in, the cabin floor, where the crew stand (local, metres; x right,
/// z aft).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub muster: [f64; 2],
    pub cabin: [[f64; 3]; 3],
    pub lse: [f64; 2],
    pub chocks: [[f64; 2]; 2],
    pub clear: [[f64; 2]; 2],
    pub gap: f64,
}
pub const CH46_LAYOUT: Layout = Layout {
    muster: [-12.5, 6.0],
    cabin: [[0.0, -0.95, 3.9], [0.3, -0.95, 1.0], [0.45, -0.95, -3.2]],
    lse: [9.0, -17.0],
    chocks: [[2.7, 1.6], [-2.7, 1.6]],
    clear: [[10.0, 2.5], [-10.0, 2.5]],
    gap: 0.45,
};
pub const MV22_LAYOUT: Layout = Layout {
    muster: [-13.0, 5.0],
    cabin: [[0.0, -1.25, 4.6], [0.3, -1.25, 1.0], [0.4, -1.25, -3.0]],
    lse: [6.0, -19.0],
    chocks: [[2.6, 1.0], [-2.6, 1.0]],
    clear: [[4.0, 15.0], [-4.0, 15.0]],
    gap: 0.6,
};
pub fn layout(kind: Kind) -> &'static Layout {
    match kind {
        Kind::Mv22 => &MV22_LAYOUT,
        _ => &CH46_LAYOUT,
    }
}

/// A place in the stick (`{ x, y, z, yaw, g: true }`) or on the way in (`g`: on the deck / ground, the figure follows
/// it rather than the aircraft's attitude), in the aircraft's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StickPt {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub g: bool,
}

/// A deck crew member (`members[i]`), in the deck spot's frame: what embark.js writes and reads. deckcrew.js walks a
/// member along `path` (`seg`, `s`, `speed`) and keeps its own fields besides (its gait phase, where it looks).
#[derive(Clone, Debug, PartialEq)]
pub struct CrewMember {
    pub x: f64,
    pub z: f64,
    pub y: Option<f64>,
    pub yaw: f64,
    pub mode: &'static str,
    pub jersey: &'static str,
    pub hands: bool,
    pub path: Option<[[f64; 2]; 2]>,
    pub seg: Option<f64>,
    pub s: Option<f64>,
    pub speed: Option<f64>,
    pub final_mode: Option<&'static str>,
    pub x0: Option<f64>,
    pub z0: Option<f64>,
    pub yaw0: Option<f64>,
}

/// The modes a member takes (deckcrew.js's).
pub fn mode_str(s: &str) -> &'static str {
    match s {
        "idle" => "idle",
        "kneel" => "kneel",
        "walk" => "walk",
        "signal" => "signal",
        "stand" => "stand",
        "wave" => "wave",
        "point" => "point",
        "crouch" => "crouch",
        "flee" => "flee",
        other => panic!("deck crew mode {other}"),
    }
}

/// `face(x, z, tx, tz)`.
fn face(x: f64, z: f64, tx: f64, tz: f64) -> f64 {
    m::atan2(-(tx - x), -(tz - z))
}
/// `Math.sign`.
fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}
/// `go(p, tx, tz, final)`: walk there (or already there: take the final pose).
fn go(p: &mut CrewMember, tx: f64, tz: f64, fin: &'static str) {
    if m::hypot2(tx - p.x, tz - p.z) < 0.2 {
        p.mode = fin;
        return;
    }
    p.path = Some([[p.x, p.z], [tx, tz]]);
    p.seg = Some(0.0);
    p.s = Some(0.0);
    p.mode = "walk";
    p.final_mode = Some(fin);
    p.speed = Some(2.2);
}

/// `createEmbark(o)`: the loading state (`B`).
#[derive(Clone, Debug, PartialEq)]
pub struct Embark {
    pub kind: Kind,
    pub step: f64,
    pub t: f64,
    pub chocked: bool,
    /// The deck crew (a ship's spot only): LSE + two chock-and-chain men.
    pub members: Option<Vec<CrewMember>>,
    pub crew: Option<CrewId>,
}

impl Embark {
    /// `createEmbark({ kind, U, deck, parent, jersey })`: the stick placed in two files (`squad.stick`), the deck crew
    /// made when the spot is a ship's (`deck`: `o.deck && o.deck()`, asked after the stick is placed, as the JS asks
    /// it). `ramp_end`: the model's `RAMP_END`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: Kind,
        ramp_end: V3,
        squad: SquadId,
        deck: impl FnOnce() -> Option<DeckSpot>,
        jersey: &'static str,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
    ) -> Embark {
        let l = layout(kind);
        let e = ramp_end;
        let gy = e[1];
        // the stick: two files, kneeling side-on to the aircraft, facing the ramp
        let n = w.squad_len(squad);
        let rows = (n / 2.0).ceil();
        let mut stick = Vec::new();
        let mx = e[0] + l.muster[0];
        let mz = e[2] + l.muster[1];
        let mut i = 0.0;
        while i < n {
            let x = mx + sign(l.muster[0]) * (i % 2.0) * 1.5;
            let z = mz + (i / 2.0).floor() * 1.3;
            stick.push(StickPt { x, y: gy, z, yaw: face(x, z, e[0], e[2]), g: true });
            i += 1.0;
        }
        let mut path = vec![
            StickPt { x: e[0] + sign(l.muster[0]) * 2.5, y: gy, z: e[2] + 3.0, yaw: f64::NAN, g: true },
            StickPt { x: e[0], y: gy, z: e[2] + 1.0, yaw: f64::NAN, g: true },
            StickPt { x: e[0], y: e[1] + 0.05, z: e[2], yaw: f64::NAN, g: false },
        ];
        for c in &l.cabin {
            path.push(StickPt { x: c[0], y: c[1], z: c[2], yaw: f64::NAN, g: false });
        }
        let take = ((rows * 2.0) as usize).min(stick.len());
        w.squad_stick(squad, &stick[..take], &path, d);
        // the deck crew (a ship's spot only)
        let (mut members, mut crew) = (None, None);
        if deck().is_some() {
            let j = jersey;
            let blue = if j == "cyan" { "cyan" } else { "blue" };
            let mut ms = vec![CrewMember::new(l.lse[0], l.lse[1], face(l.lse[0], l.lse[1], 0.0, 0.0), j, "idle", true)];
            for c in &l.chocks {
                ms.push(CrewMember::new(c[0], c[1], face(c[0], c[1], 0.0, c[1]), blue, "kneel", false));
            }
            let seed = 7.0 + (d.random() * 50.0).floor();
            crew = Some(w.crew_new(&mut ms, seed, d));
            members = Some(ms);
        }
        Embark { kind, step: 0.0, t: 0.0, chocked: true, members, crew }
    }

    /// `B.hold(cg)`: chocks and chains restrain the airframe throughout boarding (engines and rotors running); released
    /// as soon as the pilot lifts. `spool`: `U.AI.phase === 'spool'`; `dead`: `U.dead || U.S.dead`; `deck`: `o.deck &&
    /// o.deck()` (asked only when the rest holds, as the JS does).
    pub fn hold(&self, cg: f64, spool: bool, dead: bool, deck: impl FnOnce() -> Option<DeckSpot>, b: &mut Body) {
        if !spool || dead {
            return;
        }
        let Some(d) = deck() else { return };
        let att = d.att.unwrap_or_default();
        let pitch = or0(att.pitch);
        let roll = or0(att.roll);
        let cy = m::cos(d.hdg);
        let sy = m::sin(d.hdg);
        b.q = q_from_ypr(d.hdg, pitch, -roll);
        let mut offset = [0.0, 0.0, 0.0];
        offset[1] = cg - 0.02;
        let offset = qrot(b.q, offset);
        b.pos[0] = d.x + offset[0];
        b.pos[1] = d.y + offset[1];
        b.pos[2] = d.z + offset[2];
        let vp = or0(att.v_pitch);
        let vr = or0(att.v_roll);
        let omega =
            [cy * vp + sy * m::cos(pitch) * vr, or0(d.w) - m::sin(pitch) * vr, -sy * vp + cy * m::cos(pitch) * vr];
        b.w = b.to_body(omega);
        b.vel[0] = or0(d.vx) + omega[1] * offset[2] - omega[2] * offset[1];
        b.vel[1] = or0(d.vy) + omega[2] * offset[0] - omega[0] * offset[2];
        b.vel[2] = or0(d.vz) + omega[0] * offset[1] - omega[1] * offset[0];
    }

    /// `B.clear()`: the chock-and-chain men are clear (no crew: clear).
    pub fn clear(&self) -> bool {
        match &self.members {
            None => true,
            Some(ms) => ms[1..].iter().all(|p| p.mode != "walk" && p.mode != "kneel"),
        }
    }

    /// `B.board(ai, dt)`: transportai's 'spool' hook, true when the aircraft may lift. `ai_t`: `ai.t`; `ramp` /
    /// `ramp_t`: `U.ramp` / `U.rampT`.
    #[allow(clippy::too_many_arguments)]
    pub fn board(
        &mut self,
        ai_t: f64,
        dt: f64,
        ramp: f64,
        ramp_t: &mut f64,
        squad: SquadId,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
    ) -> bool {
        let l = layout(self.kind);
        self.t += dt;
        let st = self.step;
        if st == 0.0 {
            // ramp down: the handler calls the stick
            *ramp_t = 1.0;
            if ramp > 0.95 && ai_t > 1.5 {
                w.squad_embark(squad, l.gap, d);
                self.step = 1.0;
            }
        } else if st == 1.0 {
            // all aboard: ramp up, chocks and chains off
            if w.squad_boarded(squad) {
                *ramp_t = 0.0;
                self.step = 2.0;
                if let Some(ms) = &mut self.members {
                    for (k, p) in ms[1..].iter_mut().enumerate() {
                        go(p, l.clear[k][0], l.clear[k][1], "idle");
                    }
                }
            }
        } else if st == 2.0 {
            if ramp < 0.05 && self.clear() {
                self.step = 3.0;
                self.t = 0.0;
            }
        } else if st == 3.0 {
            // the LSE: clear to lift
            if let Some(ms) = &mut self.members {
                ms[0].mode = "signal";
            }
            if self.t > (if self.members.is_some() { 2.0 } else { 0.5 }) {
                self.step = 4.0;
                return true;
            }
        } else {
            return true;
        }
        false
    }

    /// `B.update(dt, time, phase)`: re-tasked mid-load the rest jump in; the deck crew's signals, the chocks going in
    /// once she is down, the walkers finishing their walk, `crew.update`. `deck`: `o.deck()` (asked only with a crew);
    /// `pos`: `U.S.body.pos`.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        time: f64,
        phase: &str,
        deck: impl FnOnce() -> Option<DeckSpot>,
        pos: V3,
        ramp_t: &mut f64,
        squad: SquadId,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
    ) {
        let l = layout(self.kind);
        if phase != "spool" && self.step < 4.0 {
            w.squad_board_now(squad, d);
            *ramp_t = 0.0;
            self.step = 4.0;
        }
        let Some(crew) = self.crew else { return };
        let Some(ds) = deck() else { return }; // (the crew's group hidden: the renderer's)
        let near = m::hypot2(pos[0] - ds.x, pos[2] - ds.z) < 140.0;
        if !near {
            return;
        }
        let ms = self.members.as_mut().unwrap();
        if matches!(phase, "lift" | "sidestep" | "hoverchk2" | "descend2")
            || (phase == "rtb" && m::hypot2(pos[0] - ds.x, pos[2] - ds.z) < 80.0)
        {
            ms[0].mode = "signal";
        } else if phase != "spool" {
            ms[0].mode = "idle";
        }
        if (phase == "parked" || phase == "ground") && !self.chocked {
            // down: chocks and chains in
            self.chocked = true;
            for (k, p) in ms[1..].iter_mut().enumerate() {
                go(p, l.chocks[k][0], l.chocks[k][1], "kneel");
            }
        }
        if phase == "transit" {
            self.chocked = false;
        }
        for p in ms.iter_mut() {
            if p.mode == "walk" && p.seg.is_some_and(|s| s >= 1.0) {
                let pth = p.path.unwrap();
                p.x = pth[1][0];
                p.z = pth[1][1];
                p.mode = p.final_mode.unwrap();
                p.yaw = if p.mode == "kneel" { face(p.x, p.z, 0.0, p.z) } else { face(p.x, p.z, 0.0, 0.0) };
                p.x0 = Some(p.x);
                p.z0 = Some(p.z);
                p.yaw0 = Some(p.yaw);
            }
        }
        w.crew_update(crew, ms, dt, time, d);
    }

    /// `B.crewMode(i)`.
    pub fn crew_mode(&self, i: usize) -> Option<&'static str> {
        self.members.as_ref().map(|ms| ms[i].mode)
    }
}

impl CrewMember {
    fn new(x: f64, z: f64, yaw: f64, jersey: &'static str, mode: &'static str, hands: bool) -> CrewMember {
        CrewMember {
            x,
            z,
            y: None,
            yaw,
            mode,
            jersey,
            hands,
            path: None,
            seg: None,
            s: None,
            speed: None,
            final_mode: None,
            x0: None,
            z0: None,
            yaw0: None,
        }
    }
}

/// `v || 0` for a field a deck's attitude may leave undefined.
fn or0(v: f64) -> f64 {
    if v != 0.0 && !v.is_nan() { v } else { 0.0 }
}
