//! `game/js/units/naval/deckops.js`: flight-deck operations on the ALBATROSS: one launch queue for every fixed-wing
//! aircraft aboard, launched one at a time off cat 1 in order, with a taxi simulation between (spotted, taxied by a
//! yellow-shirt director past the island to the hold-short line, handed to the cat director, onto the shuttle with the
//! JBD up, the shot, the cat cleared for the next one), cycle operations (nothing moves into the landing area while
//! someone wants to land; the pattern holds while anything is in it), the two directors, the crew's avoidance.
//!
//! The JS entries carry the caller's aircraft (`e.A`) and callbacks. Here an [`Entry`] carries the aircraft's deck
//! state ([`DeckAircraft`]: `A.tow`, `A.cat`'s state, `A.sweepMode`): the caller copies the aircraft's catapult state
//! in before an update and the tow out after it; the callbacks are [`DeckHooks`].
//!
//! Deck frame (albatross.js): x starboard, z aft, bow at -z, metres.

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin};

/// A point and heading in the deck frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub lx: f64,
    pub lz: f64,
    pub hdg: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
}
/// `DECK_OPS`.
pub struct DeckOpsTune {
    pub cat: (f64, f64, f64),
    pub spots: [Spot; 2],
    pub helo_start: [f64; 2],
    pub lane: [[f64; 2]; 2],
    pub hold: Spot,
    pub entry: [[f64; 2]; 1],
    pub taxi_v: f64,
    pub turn: f64,
    pub spot_t: f64,
    pub hold_t: f64,
    pub cat_gap: f64,
    pub land_area: Area,
    pub cat_lane: Area,
    pub jet_r: f64,
}
/// `DECK_OPS` (`CAT` = (x, z0, z1) of cat 1).
pub const DECK_OPS: DeckOpsTune = DeckOpsTune {
    cat: (-2.5, -6.0, -50.0),
    spots: [Spot { lx: 10.5, lz: 27.0, hdg: 0.0 }, Spot { lx: 10.5, lz: 46.0, hdg: 0.0 }],
    helo_start: [-5.5, 32.0],
    lane: [[7.5, 21.0], [4.2, 15.5]],
    hold: Spot { lx: 2.4, lz: 10.5, hdg: -0.55 },
    entry: [[-1.6, 3.5]],
    taxi_v: 3.2,
    turn: 0.9,
    spot_t: 6.0,
    hold_t: 2.0,
    cat_gap: 8.0,
    land_area: Area { x0: -13.0, x1: 7.6, z0: -2.0, z1: 62.0 },
    cat_lane: Area { x0: -13.0, x1: 7.6, z0: -56.0, z1: 6.0 },
    jet_r: 6.0,
};
const O: &DeckOpsTune = &DECK_OPS;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn wrap(a: f64) -> f64 {
    atan2(sin(a), cos(a))
}
#[inline]
fn in_box(b: &Area, x: f64, z: f64, m: f64) -> bool {
    x > b.x0 - m && x < b.x1 + m && z > b.z0 - m && z < b.z1 + m
}

/// Where an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Hangar,
    Spot,
    Moveup,
    Taxi,
    Hold,
    Oncat,
    Tension,
    Shot,
    Gone,
}
impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Hangar => "hangar",
            State::Spot => "spot",
            State::Moveup => "moveup",
            State::Taxi => "taxi",
            State::Hold => "hold",
            State::Oncat => "oncat",
            State::Tension => "tension",
            State::Shot => "shot",
            State::Gone => "gone",
        }
    }
}

/// The aircraft being towed (`A.tow`): where it is on deck, its heading (0 = nose to -z, + to starboard), its speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tow {
    pub lx: f64,
    pub lz: f64,
    pub hdg: f64,
    pub v: f64,
}
/// What deck ops read and write of an aircraft (`e.A`): the tow, the catapult (`A.cat`: `None` = off it; its
/// `state`, deck ops only asks for 'stroke'), the swing wings' mode (`A.sweepMode`: `None` = undefined, no wings).
#[derive(Clone, Debug, PartialEq)]
pub struct DeckAircraft {
    pub tow: Option<Tow>,
    pub cat: Option<String>,
    pub sweep_mode: Option<String>,
}

/// A request in the queue (`D.entries[i]`): the caller's request fields (`name`, `player`, `kind`, `prio`) and the
/// queue's (`seq`, `state`, `t`, `s`, `spotI`, the taxi path, `asked`, `why`, `skip`) and the aircraft.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The caller's handle (the JS entry object's identity).
    pub id: u64,
    pub name: String,
    pub player: bool,
    pub kind: String,
    pub a: DeckAircraft,
    pub seq: f64,
    pub prio: f64,
    pub state: State,
    pub t: f64,
    pub s: f64,
    pub spot_i: i32,
    pub path: Vec<[f64; 2]>,
    pub k: usize,
    pub hdg_end: f64,
    pub asked: f64,
    pub why: String,
    pub skip: bool,
}

/// A deck director (`D.directors[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Director {
    pub lx: f64,
    pub lz: f64,
    pub yaw: f64,
    pub mode: &'static str,
    pub on: bool,
    pub home: [f64; 3],
    /// `P.walking` (undefined until the first update).
    pub walking: Option<bool>,
}

/// Something on deck in the way (`world.obstacles[i]`): where, how big, and why the deck is fouled.
#[derive(Clone, Debug, PartialEq)]
pub struct Obstacle {
    pub lx: f64,
    pub lz: f64,
    pub r: f64,
    pub why: Option<String>,
}

/// `D.log` entries.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub name: String,
    pub t: f64,
    pub wait: f64,
}
/// `D.stats`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub launched: u32,
    pub cancelled: u32,
    pub max_wait: f64,
}

/// The callbacks of a request and of `createDeckOps` (`feed`, `now`).
pub trait DeckHooks {
    /// `e.attach(e)`: put the aircraft on the catapult (it sets `e.a.cat`); false when it cannot.
    fn attach(&mut self, e: &mut Entry) -> bool;
    fn on_airborne(&mut self, _e: &Entry) {}
    fn on_cancel(&mut self, _e: &Entry, _why: &str) {}
    fn on_spot(&mut self, _e: &Entry) {}
    fn on_unspot(&mut self, _e: &Entry) {}
    fn feed(&mut self, _msg: &str) {}
    fn now(&self) -> f64;
    /// (sim5) The deck as it stands, just before `on_spot`, `on_unspot`, `on_cancel` or `on_airborne` is called:
    /// for a host whose callbacks read the deck while a call of it holds it (airwar.js's `onSpot` reads
    /// `W.deck.place(e)`, the live deck). The default does nothing.
    fn seen(&mut self, _deck: &DeckOps) {}
}

/// The deck (`createDeckOps`'s `D`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeckOps {
    pub entries: Vec<Entry>,
    pub log: Vec<Launch>,
    pub jbd: f64,
    pub cat_gap: f64,
    pub why: String,
    pub stats: Stats,
    pub landing: bool,
    pub seq: f64,
    pub directors: [Director; 2],
}

/// The request (`D.request(r)`'s `r`).
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: u64,
    pub name: String,
    pub player: bool,
    pub kind: String,
    pub prio: Option<f64>,
    pub a: DeckAircraft,
}

fn director(home: [f64; 3]) -> Director {
    Director { lx: home[0], lz: home[1], yaw: home[2], mode: "idle", on: false, home, walking: None }
}

impl Default for DeckOps {
    fn default() -> Self {
        DeckOps::new()
    }
}

impl DeckOps {
    /// `createDeckOps({ feed, now })`.
    pub fn new() -> DeckOps {
        DeckOps {
            entries: Vec::new(),
            log: Vec::new(),
            jbd: 0.0,
            cat_gap: 0.0,
            why: String::new(),
            stats: Stats::default(),
            landing: false,
            seq: 0.0,
            directors: [director([6.3, -3.8, 2.8]), director([-9.6, -1.0, 0.6])],
        }
    }
    fn idx(&self, id: u64) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }
    pub fn entry(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn spot_free(&self, i: usize, obstacles: &[Obstacle]) -> bool {
        let s = O.spots[i];
        !self.entries.iter().any(|e| {
            e.spot_i >= i as i32 || e.a.tow.is_some_and(|t| hypot2(t.lx - s.lx, t.lz - s.lz) < 2.0 * O.jet_r + 1.0)
        }) && !obstacles.iter().any(|o| hypot2(o.lx - s.lx, o.lz - s.lz) < o.r + O.jet_r)
    }
    fn busy(&self, st: State) -> Option<usize> {
        self.entries.iter().position(|e| e.state == st)
    }
    /// `order()`: the entries' ids by priority, then first come first served.
    pub fn order(&self) -> Vec<u64> {
        let mut v: Vec<&Entry> = self.entries.iter().collect();
        v.sort_by(|a, b| {
            let d = b.prio - a.prio;
            let d = if d != 0.0 && !d.is_nan() { d } else { a.seq - b.seq };
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        v.iter().map(|e| e.id).collect()
    }
    /// `D.place(e)`: 1-based place in the line (0: not in it).
    pub fn place(&self, id: u64) -> usize {
        self.order().iter().position(|&x| x == id).map_or(0, |i| i + 1)
    }
    /// `D.status(e)`.
    pub fn status(&self, id: u64) -> String {
        let Some(e) = self.entry(id) else { return String::new() };
        let n = self.place(id);
        let why = if e.why.is_empty() { String::new() } else { format!("  -  {}", e.why) };
        match e.state {
            State::Hangar => format!("NUMBER {n} FOR CAT 1  -  IN THE HANGAR, WAITING FOR A SPOT{why}"),
            State::Moveup => format!("NUMBER {n} FOR CAT 1  -  MOVING UP TO SPOT 1"),
            State::Spot => format!(
                "NUMBER {n} FOR CAT 1  -  ON THE SPOT, CHAINED{}",
                if !e.why.is_empty() {
                    why
                } else if n > 1 {
                    String::new()
                } else {
                    "  -  TAXI CLEARED SHORTLY".into()
                }
            ),
            State::Taxi => format!("NUMBER {n} FOR CAT 1  -  TAXIING, FOLLOW THE DIRECTOR"),
            State::Hold => format!("NUMBER {n} FOR CAT 1  -  HOLD SHORT{why}"),
            State::Oncat => "TAXIING ONTO CAT 1  -  THE CAT DIRECTOR HAS YOU".into(),
            _ => String::new(),
        }
    }

    fn set_path(e: &mut Entry, pts: Vec<[f64; 2]>, hdg_end: f64) {
        e.path = pts;
        e.k = 0;
        e.hdg_end = hdg_end;
        e.a.tow.as_mut().unwrap().v = 0.0;
    }
    /// `follow(e, dt)`: taxi along the path; true when there (and turned to the end heading).
    fn follow(e: &mut Entry, dt: f64) -> bool {
        let t = e.a.tow.as_mut().unwrap();
        if e.k >= e.path.len() {
            t.v = 0.0;
            t.hdg += clamp(wrap(e.hdg_end - t.hdg), -O.turn * dt, O.turn * dt);
            return wrap(e.hdg_end - t.hdg).abs() < 0.03;
        }
        let [tx, tz] = e.path[e.k];
        let dx = tx - t.lx;
        let dz = tz - t.lz;
        let d = hypot2(dx, dz);
        let want = atan2(dx, -dz);
        let err = wrap(want - t.hdg); // hdg 0 = nose to -z, + to starboard
        t.hdg += clamp(err, -O.turn * dt, O.turn * dt);
        let v = O.taxi_v * clamp(1.0 - err.abs() / 1.2, 0.15, 1.0) * clamp(d / 3.0 + 0.3, 0.3, 1.0);
        let step = min(d, v * dt);
        if d > 1e-6 {
            t.lx += sin(t.hdg) * step;
            t.lz -= cos(t.hdg) * step;
        }
        t.v = step / max(dt, 1e-6);
        e.s += step;
        if d < 0.35 {
            e.k += 1;
        }
        false
    }
    /// `pathOk(pts, obstacles)`: '' or why the way is fouled.
    fn path_ok(pts: &[[f64; 2]], obstacles: &[Obstacle]) -> String {
        for o in obstacles {
            for i in 0..pts.len().saturating_sub(1) {
                let [ax, az] = pts[i];
                let [bx, bz] = pts[i + 1];
                let vx = bx - ax;
                let vz = bz - az;
                let mut l2 = vx * vx + vz * vz;
                if l2 == 0.0 || l2.is_nan() {
                    l2 = 1.0;
                }
                let t = clamp(((o.lx - ax) * vx + (o.lz - az) * vz) / l2, 0.0, 1.0);
                let d = hypot2(ax + vx * t - o.lx, az + vz * t - o.lz);
                if d < o.r + O.jet_r {
                    return o.why.clone().filter(|w| !w.is_empty()).unwrap_or_else(|| "THE DECK IS FOULED".into());
                }
            }
        }
        String::new()
    }
    /// `parked(me)`: the other spotted jets as obstacles.
    fn parked(&self, me: u64) -> Vec<Obstacle> {
        self.entries
            .iter()
            .filter(|o| o.id != me && o.a.tow.is_some() && (o.state == State::Spot || o.state == State::Moveup))
            .map(|o| {
                let t = o.a.tow.unwrap();
                Obstacle { lx: t.lx, lz: t.lz, r: O.jet_r + 3.0, why: Some(format!("{} IS IN THE WAY", o.name)) }
            })
            .collect()
    }

    /// `D.request(r)`: the aircraft is spotted at once or waits in the hangar; the player's jet bumps the last AI jet
    /// spotted back down. Returns the entry's id.
    pub fn request(&mut self, r: Request, h: &mut dyn DeckHooks) -> u64 {
        self.seq += 1.0;
        let e = Entry {
            id: r.id,
            name: r.name,
            player: r.player,
            kind: r.kind,
            a: r.a,
            seq: self.seq,
            prio: match r.prio {
                Some(p) if p != 0.0 && !p.is_nan() => p,
                _ => 0.0,
            },
            state: State::Hangar,
            t: 0.0,
            s: 0.0,
            spot_i: -1,
            path: Vec::new(),
            k: 0,
            hdg_end: 0.0,
            asked: h.now(),
            why: String::new(),
            skip: false,
        };
        let id = e.id;
        self.entries.push(e);
        let player = self.entries.last().unwrap().player;
        if !self.spot(id, &[], h) && player {
            let mut c: Vec<&Entry> =
                self.entries.iter().filter(|o| o.id != id && !o.player && o.state == State::Spot).collect();
            c.sort_by(|a, b| (b.spot_i - a.spot_i).cmp(&0));
            let mx = self.entries.iter().map(|x| x.spot_i).max().unwrap_or(i32::MIN);
            if let Some(oid) = c.first().filter(|o| o.spot_i == mx).map(|o| o.id) {
                let oi = self.idx(oid).unwrap();
                let o = &mut self.entries[oi];
                o.state = State::Hangar;
                o.spot_i = -1;
                o.a.tow = None;
                h.seen(self);
                h.on_unspot(&self.entries[oi]);
                if self.spot(id, &[], h) {
                    let m = self
                        .entries
                        .iter()
                        .filter(|x| x.state == State::Hangar)
                        .map(|x| x.seq)
                        .fold(f64::INFINITY, min);
                    let ei = self.idx(id).unwrap();
                    self.entries[ei].seq = m - 0.5; // (and goes ahead of the ones sent down)
                }
            }
        }
        id
    }
    /// `spot(e, obstacles)`: up from the hangar onto a free spot.
    fn spot(&mut self, id: u64, obstacles: &[Obstacle], h: &mut dyn DeckHooks) -> bool {
        for i in 0..O.spots.len() {
            if self.spot_free(i, obstacles) {
                let s = O.spots[i];
                let ei = self.idx(id).unwrap();
                let e = &mut self.entries[ei];
                e.spot_i = i as i32;
                e.state = State::Spot;
                e.t = 0.0;
                e.s = 0.0;
                e.a.tow = Some(Tow { lx: s.lx, lz: s.lz, hdg: s.hdg, v: 0.0 });
                e.a.cat = None;
                if e.a.sweep_mode.is_some() {
                    e.a.sweep_mode = Some("over".into()); // a Tomcat waits and taxis in oversweep
                }
                h.seen(self);
                h.on_spot(&self.entries[ei]);
                return true;
            }
        }
        false
    }
    /// `D.catFreeNow()`: nobody on the cat, in the gap, on the way or waiting ahead, and the deck open.
    pub fn cat_free_now(&self) -> bool {
        !self
            .entries
            .iter()
            .any(|e| matches!(e.state, State::Oncat | State::Tension | State::Shot | State::Hold | State::Taxi))
            && self.cat_gap <= 0.0
            && !self.landing
    }
    /// `D.quick(e)`: straight to the cat when it is free now and this one is first in line.
    pub fn quick(&mut self, id: u64, h: &mut dyn DeckHooks) -> bool {
        if !self.cat_free_now() || self.order().first() != Some(&id) {
            return false;
        }
        self.onto_cat(id, h)
    }
    fn onto_cat(&mut self, id: u64, h: &mut dyn DeckHooks) -> bool {
        let ei = self.idx(id).unwrap();
        let e = &mut self.entries[ei];
        e.a.tow = None;
        e.spot_i = -1;
        if e.a.sweep_mode.as_deref() == Some("over") {
            e.a.sweep_mode = Some("auto".into());
        }
        if !h.attach(e) {
            e.state = State::Hangar;
            return false;
        }
        e.state = State::Tension;
        e.t = 0.0;
        true
    }
    /// `D.bump(e)`: the commander's priority: first in line, straight onto the cat when it is free.
    pub fn bump(&mut self, id: u64, h: &mut dyn DeckHooks) -> bool {
        let Some(ei) = self.idx(id) else { return false };
        let mx = self.entries.iter().map(|o| o.prio).fold(0.0, max);
        let e = &mut self.entries[ei];
        e.prio = 1.0 + mx;
        e.skip = true;
        if e.state == State::Spot || e.state == State::Hangar {
            return self.quick(id, h);
        }
        false
    }
    /// `D.cancel(e, why)`.
    pub fn cancel(&mut self, id: u64, why: &str, h: &mut dyn DeckHooks) {
        let Some(i) = self.idx(id) else { return };
        let mut e = self.entries.remove(i);
        self.stats.cancelled += 1;
        if e.a.tow.is_some() {
            e.a.tow = None;
        }
        if matches!(e.state, State::Tension | State::Shot | State::Oncat) {
            self.cat_gap = max(self.cat_gap, 2.0);
        }
        h.seen(self);
        h.on_cancel(&e, why);
    }

    /// `D.update(dt, world)`: the deck, once a frame. `ship`: `world.ship` (`Some(false)`: no deck, every entry is
    /// cancelled); `obstacles`; `landing`: someone wants to land.
    pub fn update(
        &mut self,
        dt: f64,
        ship: Option<bool>,
        obstacles: &[Obstacle],
        landing: bool,
        h: &mut dyn DeckHooks,
    ) {
        self.landing = landing;
        self.cat_gap = max(0.0, self.cat_gap - dt);
        if ship == Some(false) {
            let ids: Vec<u64> = self.entries.iter().map(|e| e.id).collect();
            for id in ids {
                self.cancel(id, "NO DECK", h);
            }
            return;
        }
        self.why.clear();
        for i in 0..O.spots.len() - 1 {
            // move up: spot i empty, the jet behind it taxis forward
            let Some(ei) = self.entries.iter().position(|o| o.spot_i == i as i32 + 1 && o.state == State::Spot) else {
                continue;
            };
            if self.entries.iter().any(|o| o.spot_i == i as i32) {
                continue;
            }
            let t = self.entries[ei].a.tow.unwrap();
            let s = O.spots[i];
            if Self::path_ok(&[[t.lx, t.lz], [s.lx, s.lz]], obstacles).is_empty() {
                let e = &mut self.entries[ei];
                e.spot_i = i as i32;
                e.state = State::Moveup;
                Self::set_path(e, vec![[s.lx, s.lz]], s.hdg);
            }
        }
        for id in self.order() {
            let Some(ei) = self.idx(id) else { continue }; // (the JS walks a snapshot; an entry gone since is skipped)
            {
                let e = &mut self.entries[ei];
                e.t += dt;
                e.why.clear();
            }
            match self.entries[ei].state {
                State::Hangar => {
                    // (bumped: up on the lift and straight to the cat)
                    if self.entries[ei].skip && self.quick(id, h) {
                        continue;
                    }
                    if !self.spot(id, obstacles, h) {
                        let ei = self.idx(id).unwrap();
                        self.entries[ei].why = "ALL SPOTS TAKEN".into();
                    }
                }
                State::Spot => {
                    let e = &self.entries[ei];
                    if e.t < O.spot_t && !e.skip {
                        continue;
                    }
                    // someone spotted before me goes first
                    if self.order().into_iter().find(|&o| self.entry(o).unwrap().state == State::Spot) != Some(id) {
                        continue;
                    }
                    // the commander's jet goes next
                    if self.entries.iter().any(|o| {
                        o.skip && o.id != id && o.prio > e.prio && (o.state == State::Hangar || o.state == State::Spot)
                    }) {
                        continue;
                    }
                    if self.busy(State::Taxi).is_some() || self.busy(State::Hold).is_some() {
                        continue;
                    }
                    if self.entries[ei].skip && self.quick(id, h) {
                        continue;
                    }
                    let ei = self.idx(id).unwrap();
                    if self.landing {
                        self.why = "RECOVERY IN PROGRESS".into();
                        self.entries[ei].why = self.why.clone();
                        continue;
                    }
                    let e = &self.entries[ei];
                    let mut pts: Vec<[f64; 2]> =
                        O.spots[..e.spot_i.max(0) as usize].iter().rev().map(|s| [s.lx, s.lz]).collect();
                    pts.extend_from_slice(&O.lane);
                    pts.push([O.hold.lx, O.hold.lz]);
                    let t = e.a.tow.unwrap();
                    let mut way = vec![[t.lx, t.lz]];
                    way.extend_from_slice(&pts);
                    let mut obs = obstacles.to_vec();
                    obs.extend(self.parked(id));
                    let f = Self::path_ok(&way, &obs);
                    if !f.is_empty() {
                        self.why = f.clone();
                        self.entries[ei].why = f;
                        continue;
                    }
                    let e = &mut self.entries[ei];
                    e.state = State::Taxi;
                    e.t = 0.0;
                    e.s = 0.0;
                    Self::set_path(e, pts, O.hold.hdg);
                    if e.player {
                        let m = format!("{}: TAXI  -  FOLLOW THE YELLOW SHIRT TO CAT 1", e.name);
                        h.feed(&m);
                    }
                }
                State::Moveup => {
                    if Self::follow(&mut self.entries[ei], dt) {
                        self.entries[ei].state = State::Spot;
                    }
                }
                State::Taxi => {
                    let e = &mut self.entries[ei];
                    if e.s > 9.0 {
                        e.spot_i = -1;
                    }
                    if Self::follow(e, dt) {
                        e.state = State::Hold;
                        e.t = 0.0;
                        e.a.tow.as_mut().unwrap().v = 0.0;
                        if e.a.sweep_mode.as_deref() == Some("over") {
                            e.a.sweep_mode = Some("auto".into()); // (wings spread at the hold-short line)
                        }
                    }
                }
                State::Hold => {
                    if self.entries[ei].t < O.hold_t {
                        continue;
                    }
                    if self.entries.iter().any(|o| matches!(o.state, State::Oncat | State::Tension | State::Shot))
                        || self.cat_gap > 0.0
                    {
                        self.entries[ei].why =
                            if self.cat_gap > 0.0 { "THE CAT IS BEING RESET".into() } else { "CAT 1 IS BUSY".into() };
                        continue;
                    }
                    let mut pts: Vec<[f64; 2]> = O.entry.to_vec();
                    pts.push([O.cat.0, O.cat.1]);
                    let mut way = vec![[O.hold.lx, O.hold.lz]];
                    way.extend_from_slice(&pts);
                    let f = Self::path_ok(&way, obstacles);
                    if !f.is_empty() {
                        self.why = f.clone();
                        self.entries[ei].why = f;
                        continue;
                    }
                    let e = &mut self.entries[ei];
                    e.state = State::Oncat;
                    e.t = 0.0;
                    Self::set_path(e, pts, 0.0); // (allowed in a recovery: it takes her out of the landing area)
                }
                State::Oncat => {
                    if Self::follow(&mut self.entries[ei], dt) && !self.onto_cat(id, h) {
                        self.cancel(id, "COULD NOT HOOK UP", h);
                    }
                }
                State::Tension => match self.entries[ei].a.cat.as_deref() {
                    None => self.cancel(id, "OFF THE CAT", h),
                    Some("stroke") => {
                        let e = &mut self.entries[ei];
                        e.state = State::Shot;
                        e.t = 0.0;
                    }
                    _ => {}
                },
                State::Shot => {
                    if self.entries[ei].a.cat.is_none() {
                        // off the bow
                        let mut e = self.entries.remove(ei);
                        self.cat_gap = O.cat_gap;
                        self.stats.launched += 1;
                        let now = h.now();
                        let wait = now - e.asked;
                        self.stats.max_wait = max(self.stats.max_wait, wait);
                        self.log.push(Launch { name: e.name.clone(), t: now, wait });
                        e.state = State::Gone;
                        h.seen(self);
                        h.on_airborne(&e);
                    }
                }
                State::Gone => {}
            }
        }
        // the JBD: up while a jet is on the shuttle or running onto it past the panel
        let up = self.entries.iter().any(|e| {
            e.state == State::Tension
                || e.state == State::Shot
                || (e.state == State::Oncat && e.a.tow.is_some_and(|t| t.lz < 2.6))
        });
        self.jbd = clamp(self.jbd + (if up { 1.0 } else { -1.0 }) * dt * 0.7, 0.0, 1.0);
        self.update_directors(dt);
    }

    /// `directors(dt)`: the taxi director walks ahead of the jet on the lane, the cat director takes her at the
    /// hold-short line and brings her onto the shuttle; off duty they stand at their posts.
    fn update_directors(&mut self, dt: f64) {
        let busy_taxi = self.busy(State::Taxi).is_some();
        let busy_hold = self.busy(State::Hold).is_some();
        let taxi = self.entries.iter().find(|e| e.state == State::Taxi).or_else(|| {
            self.entries.iter().find(|e| e.state == State::Spot && e.t > O.spot_t - 2.0 && !busy_taxi && !busy_hold)
        });
        let cat = self.entries.iter().find(|e| matches!(e.state, State::Oncat | State::Hold | State::Tension));
        let t0 = taxi.and_then(|e| e.a.tow);
        let tension = cat.is_some_and(|c| c.state == State::Tension);
        let t1 = cat.map(|c| c.a.tow.unwrap_or(Tow { lx: O.cat.0, lz: O.cat.1, hdg: 0.0, v: 0.0 }));
        Self::aim(&mut self.directors[0], t0, 9.0, -4.5, dt);
        Self::aim(&mut self.directors[1], t1, if tension { 0.0 } else { 9.0 }, if tension { -8.2 } else { -4.5 }, dt);
    }
    /// `aim(P, T, ahead, side, dt)`: stand `ahead` m in front of the nose and `side` m to its port side, facing it.
    fn aim(p: &mut Director, t: Option<Tow>, ahead: f64, side: f64, dt: f64) {
        let (tx, tz, ty);
        if let Some(t) = t {
            let s = sin(t.hdg);
            let c = -cos(t.hdg);
            tx = t.lx + s * ahead + (-c) * side;
            tz = t.lz + c * ahead + s * side;
            ty = atan2(-(t.lx - tx), -(t.lz - tz));
            p.mode = "signal";
        } else {
            [tx, tz, ty] = p.home;
            p.mode = "idle";
        }
        let dx = tx - p.lx;
        let dz = tz - p.lz;
        let d = hypot2(dx, dz);
        let sp = min(d, 2.6 * dt);
        if d > 0.05 {
            p.lx += dx / d * sp;
            p.lz += dz / d * sp;
        }
        let walking = d > 0.4;
        p.walking = Some(walking);
        p.yaw = if walking { atan2(-dx, -dz) } else { ty };
        p.on = t.is_some();
    }

    /// `D.crewAvoid(lx, lz)`: the deck crew out of a moving jet's way, and off the cat lane while a jet is on it.
    pub fn crew_avoid(&self, lx: f64, lz: f64) -> Option<[f64; 2]> {
        for e in &self.entries {
            if let Some(t) = e.a.tow
                && e.state != State::Spot
                && e.state != State::Hangar
            {
                let dx = lx - t.lx;
                let dz = lz - t.lz;
                let r = hypot2(dx, dz);
                if r < O.jet_r + 1.5 {
                    return Some([if dx == 0.0 || dx.is_nan() { 0.1 } else { dx }, dz]);
                }
            }
            if matches!(e.state, State::Tension | State::Shot | State::Oncat)
                && in_box(&O.cat_lane, lx, lz, 0.0)
                && lx > -12.0
                && lx < 7.0
            {
                return Some([if lx > O.cat.0 { 1.0 } else { -1.0 }, 0.0]);
            }
        }
        None
    }
    /// `D.isDirector(lx, lz)`.
    pub fn is_director(&self, lx: f64, lz: f64) -> bool {
        self.directors.iter().any(|p| p.on && hypot2(p.lx - lx, p.lz - lz) < 0.8)
    }
    /// `D.deckClear()`: '' or why an aircraft may not come down now (ours in the landing area).
    pub fn deck_clear(&self) -> String {
        match self.entries.iter().find(|e| {
            matches!(e.state, State::Taxi | State::Hold | State::Oncat)
                && e.a.tow.is_some_and(|t| in_box(&O.land_area, t.lx, t.lz, O.jet_r - 2.0))
        }) {
            Some(e) => format!("FOUL DECK  -  {} IN THE LANDING AREA", e.name),
            None => String::new(),
        }
    }
    /// `D.inLandingArea(lx, lz, r = 0)`.
    pub fn in_landing_area(&self, lx: f64, lz: f64, r: f64) -> bool {
        in_box(&O.land_area, lx, lz, r)
    }
    /// `D.reset()`.
    pub fn reset(&mut self) {
        self.entries.clear();
        self.log.clear();
        self.jbd = 0.0;
        self.cat_gap = 0.0;
        self.why.clear();
        self.stats = Stats::default();
        for p in self.directors.iter_mut() {
            [p.lx, p.lz, p.yaw] = p.home;
            p.on = false;
            p.mode = "idle";
        }
    }
}
