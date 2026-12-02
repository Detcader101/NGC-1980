//! The Marines in the back of the player's CH-46: port of `game/js/units/air/rotary/ch46troops.js`
//! (`createCH46Troops`): a stick of 13 boards by the ramp (the two files wait clear of the rotors, embark.js's layout,
//! and file up the ramp on the troop handler's call), rides, and comes off by the ramp at a landing zone, where the
//! ground war takes them over (`on_deployed`: groundwar.js GW.landing, the same hand-off as the AI Sea Knights').
//! The figures are squad.js's (the people's, by handle through [`Squads`]); their seats in the cabin are the
//! renderer's. Counting is the flight host's (`P.marines`, the payload).

use super::embark::StickPt;
use super::host::{Pose, SquadId, Squads, pad_slots};
use super::unit::CH46_RAMP_END;
use crate::max;
use ngc_core::dice::Dice;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::Vector3;

/// Where the stick waits and the way in (aircraft frame: x right, z aft; embark.js's CH-46 layout).
const MUSTER: [f64; 2] = [-12.5, 6.0];
const CABIN: [[f64; 3]; 3] = [[0.0, -0.95, 3.9], [0.3, -0.95, 1.0], [0.45, -0.95, -3.2]];

/// What the troops ask of the world besides the squads.
pub trait TroopsWorld: Squads {
    /// The ground under a point (`o.groundY`).
    fn ground_y(&self, x: f64, z: f64) -> f64;
    /// `o.onDeployed(Q, n, I)`: true when something else (the ground war) now updates the squad.
    fn on_deployed(&self, q: SquadId, n: f64, isl: Option<usize>, d: &mut dyn Dice) -> bool;
}

/// `TR.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TroopState {
    Empty,
    Boarding,
    Aboard,
    Deploying,
}
impl TroopState {
    pub fn as_str(self) -> &'static str {
        match self {
            TroopState::Empty => "empty",
            TroopState::Boarding => "boarding",
            TroopState::Aboard => "aboard",
            TroopState::Deploying => "deploying",
        }
    }
    pub fn parse(s: &str) -> TroopState {
        match s {
            "empty" => TroopState::Empty,
            "boarding" => TroopState::Boarding,
            "aboard" => TroopState::Aboard,
            "deploying" => TroopState::Deploying,
            o => panic!("troop state {o}"),
        }
    }
}

/// What the troops read of the player's CH-46 (ch46play.js `P`) and its model, and the count they keep (`P.marines`).
pub struct TroopsCtx<'a> {
    /// `P.S.landed`, `P.S.body.contacts`, `P.ramp`, `P.rampCmd`, `P.S.body.pos`.
    pub landed: bool,
    pub contacts: f64,
    pub ramp: f64,
    pub ramp_cmd: f64,
    pub pos: [f64; 3],
    /// The model's place (`model.group`).
    pub pose: Pose,
    pub marines: &'a mut f64,
}

/// `createCH46Troops(o)` (`TR`).
#[derive(Clone, Debug, PartialEq)]
pub struct Ch46Troops {
    pub state: TroopState,
    pub q: Option<SquadId>,
    pub last_squad: Option<SquadId>,
    /// The squads this module updates (not those the ground war took).
    pub own: Vec<SquadId>,
    pub n: f64,
    pub call_t: Option<f64>,
    pub island: Option<usize>,
    pub external: Option<bool>,
}
impl Default for Ch46Troops {
    fn default() -> Self {
        Self::new()
    }
}

fn face(x: f64, z: f64, tx: f64, tz: f64) -> f64 {
    m::atan2(-(tx - x), -(tz - z))
}

impl Ch46Troops {
    pub fn new() -> Ch46Troops {
        Ch46Troops {
            state: TroopState::Empty,
            q: None,
            last_squad: None,
            own: Vec::new(),
            n: 0.0,
            call_t: None,
            island: None,
            external: None,
        }
    }

    /// `TR.board(n)`: '' or why not.
    pub fn board(&mut self, n: f64, c: &mut TroopsCtx, w: &dyn TroopsWorld, d: &mut dyn Dice) -> String {
        if self.state != TroopState::Empty {
            return if self.state == TroopState::Aboard {
                format!("{} MARINES ALREADY ABOARD", js_num_str(*c.marines))
            } else {
                "THE TROOPS ARE STILL MOVING".into()
            };
        }
        if !c.landed || c.contacts < 3.0 {
            return "ON THE WHEELS FIRST".into();
        }
        if c.ramp < 0.9 {
            return "LOWER THE RAMP FIRST (R)".into();
        }
        let q = w.squad_new(1, n, "marine", d);
        self.own.push(q);
        self.q = Some(q);
        let e = CH46_RAMP_END;
        let rows = (n / 2.0).ceil();
        let mut stick = Vec::new();
        let mx = e[0] + MUSTER[0];
        let mz = e[2] + MUSTER[1];
        let gy = e[1];
        let mut i = 0.0;
        while i < n {
            let x = mx - (i % 2.0) * 1.5;
            let z = mz + (i / 2.0).floor() * 1.3;
            stick.push(StickPt { x, y: gy, z, yaw: face(x, z, e[0], e[2]), g: true });
            i += 1.0;
        }
        let mut path = vec![
            StickPt { x: e[0] - 2.5, y: gy, z: e[2] + 3.0, yaw: f64::NAN, g: true },
            StickPt { x: e[0], y: gy, z: e[2] + 1.0, yaw: f64::NAN, g: true },
            StickPt { x: e[0], y: e[1] + 0.05, z: e[2], yaw: f64::NAN, g: false },
        ];
        for cb in &CABIN {
            path.push(StickPt { x: cb[0], y: cb[1], z: cb[2], yaw: f64::NAN, g: false });
        }
        let take = ((rows * 2.0) as usize).min(stick.len());
        w.squad_stick(q, &stick[..take], &path, d);
        // the stick kneels in its files; the troop handler calls them in a moment
        self.state = TroopState::Boarding;
        self.n = n;
        self.call_t = Some(2.5);
        String::new()
    }

    /// `TR.dismount(I)`: '' or why not. The dead of cabin hits stay aboard; the living file out to the pad behind.
    pub fn dismount(&mut self, isl: Option<usize>, c: &mut TroopsCtx, w: &dyn TroopsWorld, d: &mut dyn Dice) -> String {
        if self.state != TroopState::Aboard || *c.marines <= 0.0 {
            return "NO TROOPS ABOARD".into();
        }
        if !c.landed || c.contacts < 3.0 {
            return "ON THE WHEELS FIRST".into();
        }
        if c.ramp < 0.9 {
            return "LOWER THE RAMP FIRST (R)".into();
        }
        let q = self.q.expect("troops aboard without a squad");
        w.squad_keep_aboard(q, *c.marines);
        let e = CH46_RAMP_END;
        let l = |x: f64, y: f64, z: f64| c.pose.to_world(Vector3::new(x, y, z));
        let mut path = [l(0.3, -0.95, 1.0), l(0.0, -0.95, 3.9), l(e[0], e[1] + 0.05, e[2]), l(e[0], e[1], e[2] + 1.2)];
        path[3].y = w.ground_y(path[3].x, path[3].z);
        path[2].y = max(path[2].y, w.ground_y(path[2].x, path[2].z));
        let behind = l(0.0, 0.0, e[2] + 14.0);
        let a0 = m::atan2(c.pos[2] - behind.z, c.pos[0] - behind.x);
        let n = w.squad_len(q);
        let slots = pad_slots(behind.x, behind.z, n, 5.0, 8.5, a0);
        let p3: Vec<[f64; 3]> = path.iter().map(|p| [p.x, p.y, p.z]).collect();
        w.squad_deploy(q, &p3, &slots, d);
        self.state = TroopState::Deploying;
        self.island = isl;
        let out = w.squad_count(q, &["queue"]);
        let ext = w.on_deployed(q, out, isl, d);
        self.external = Some(ext);
        if ext && let Some(k) = self.own.iter().position(|&o| o == q) {
            self.own.remove(k);
        }
        String::new()
    }

    /// `TR.lost()`: whoever is aboard (or still on the ramp) dies with the aircraft.
    pub fn lost(&mut self, marines: &mut f64, w: &dyn TroopsWorld, d: &mut dyn Dice) {
        if let Some(q) = self.q
            && self.state != TroopState::Deploying
        {
            w.squad_kill_all(q, d);
        }
        *marines = 0.0;
        self.state = TroopState::Empty;
        self.q = None;
    }

    /// `TR.reset()`.
    pub fn reset(&mut self, marines: &mut f64, w: &dyn TroopsWorld, d: &mut dyn Dice) {
        for &q in &self.own {
            w.squad_dispose(q, d);
        }
        self.own.clear();
        self.q = None;
        self.last_squad = None;
        self.state = TroopState::Empty;
        *marines = 0.0;
    }

    /// `TR.update(dt, time)`: the squads this module owns move; the count aboard follows the figures.
    pub fn update(&mut self, dt: f64, time: f64, c: &mut TroopsCtx, w: &dyn TroopsWorld, d: &mut dyn Dice) {
        for &s in &self.own {
            w.squad_update(s, dt, time, Some(&c.pose), d); // (a deployed squad the ground war took is updated there)
        }
        let Some(q) = self.q else { return };
        if self.state == TroopState::Boarding {
            if let Some(t) = self.call_t
                && t > 0.0
            {
                let t = t - dt;
                self.call_t = Some(t);
                if t <= 0.0 {
                    w.squad_embark(q, 0.45, d);
                }
            }
            *c.marines = w.squad_count(q, &["aboard"]);
            if w.squad_boarded(q) {
                self.state = TroopState::Aboard;
            }
            if c.ramp_cmd < 0.5 && !w.squad_boarded(q) {
                // ramp up mid-load: the rest jump in
                w.squad_board_now(q, d);
                self.state = TroopState::Aboard;
                *c.marines = w.squad_count(q, &["aboard"]);
            }
        }
        if self.state == TroopState::Deploying {
            *c.marines = w.squad_count(q, &["aboard", "queue"]);
            if *c.marines == 0.0 {
                self.state = TroopState::Empty;
                self.last_squad = Some(q);
                self.q = None;
            }
        }
        // seated: the living in the red troop seats, facing across the cabin (the figures' places are the people's)
        if matches!(self.state, TroopState::Aboard | TroopState::Boarding | TroopState::Deploying) {
            w.squad_seat(q, &c.pose, d);
        }
    }
}
