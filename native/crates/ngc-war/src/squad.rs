//! units/air/rotary/squad.js: the troops a transport carries (they file out of the cabin, run to positions round the
//! pad and hold it; Marines run, spread and kneel facing out; RUNAWAY machine troopers march in lock-step), as the
//! rotary module's [`Squads`] host. Port of the simulation: each figure's state, place and clocks, the squad's state,
//! every die the JS draws (`Math.random`) in its order.
//!
//! The figures themselves (figures.js FIGURES: `f.group`, `f.pose`, `f.setDetail`) are the program's: SIM MODE draws
//! their three.js UUIDs from a stream of their own (tools/sim/headless.mjs), so they draw none of the war's dice. A
//! program shows a figure at [`Fig`]'s place and yaw, posed by its state (`FigSt::pose`), and builds it with
//! `ngc_infantry::figures::FigureLibrary::build_counted` (CDX-20261113-028).
//!
//! The JS hands `stick()` the aircraft's `toWorld` and `yaw` (its group's transform, read when the squad updates);
//! here the transform is the [`Pose`] each `update` is given (the last one is kept for an update given none).

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use ngc_air::rotary::embark::StickPt;
use ngc_air::rotary::host::{Pose, SquadId};
use ngc_core::dice::Dice;
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Order as EulerOrder, Vector3};

use crate::groundwar::groundwar::{Fig as StickFig, Stick};

/// A figure's state (`F.st`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FigSt {
    Aboard,
    Stick,
    Embark,
    Queue,
    Path,
    Run,
    Hold,
    Guard,
    Fall,
    Dead,
    /// ch46troops.js: a man aboard the dead of cabin hits leave behind
    Gone,
}
impl FigSt {
    pub fn as_str(self) -> &'static str {
        match self {
            FigSt::Aboard => "aboard",
            FigSt::Stick => "stick",
            FigSt::Embark => "embark",
            FigSt::Queue => "queue",
            FigSt::Path => "path",
            FigSt::Run => "run",
            FigSt::Hold => "hold",
            FigSt::Guard => "guard",
            FigSt::Fall => "fall",
            FigSt::Dead => "dead",
            FigSt::Gone => "gone",
        }
    }
    pub fn parse(s: &str) -> FigSt {
        match s {
            "aboard" => FigSt::Aboard,
            "stick" => FigSt::Stick,
            "embark" => FigSt::Embark,
            "queue" => FigSt::Queue,
            "path" => FigSt::Path,
            "run" => FigSt::Run,
            "hold" => FigSt::Hold,
            "guard" => FigSt::Guard,
            "fall" => FigSt::Fall,
            "dead" => FigSt::Dead,
            "gone" => FigSt::Gone,
            o => panic!("squad.js: a figure's state {o}"),
        }
    }
}

/// A figure (`figs[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Fig {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub st: FigSt,
    pub wp: usize,
    /// `F.path`: the deploy path (world points), shared by the squad's figures
    pub path: Option<Rc<Vec<[f64; 3]>>>,
    /// `F.slot`: `{ x, z, yaw }`
    pub slot: Option<[f64; 3]>,
    pub t: f64,
    pub ph: f64,
    pub delay: f64,
    pub fall: f64,
    /// `F.l`, `F.lyaw`, `F.lpath`: the stick's place in the aircraft's frame and its path up the ramp
    pub l: [f64; 3],
    pub lyaw: f64,
    pub lpath: Vec<StickPt>,
    /// `F.f.group.visible`
    pub visible: bool,
    /// the figure's size (figures.js `buildFigure`: `o.scale ?? 0.95 + Math.random() * 0.1`, a die of the war's)
    pub scale: f64,
    /// the pose the JS gives the figure (`F.f.pose(state, phase)`): for the program
    pub pose: (&'static str, f64),
    /// `F.gw`: taken by the ground war (the man is a ground war unit now)
    pub gw: bool,
}

/// A squad (`createSquad(o)`).
#[derive(Clone, Debug)]
pub struct Squad {
    pub figs: Vec<Fig>,
    pub side: u8,
    pub machine: bool,
    pub state: String,
    pub dead_t: f64,
    /// the aircraft's transform for a squad in the stick (`Q.toWorld`, `Q.yaw0`)
    pub pose: Option<Pose>,
}

const TAU: f64 = 2.0 * PI;
/// `ang(a, b)`
fn ang(a: f64, b: f64) -> f64 {
    let mut d = (b - a) % TAU;
    if d > PI {
        d -= TAU;
    }
    if d < -PI {
        d += TAU;
    }
    d
}

impl Squad {
    /// `createSquad({ side, n, kind })` (the figures' builds draw none of the war's dice: see the module)
    pub fn new(side: u8, n: f64, kind: &str, d: &mut dyn Dice) -> Squad {
        let mut figs = Vec::new();
        let mut i = 0.0;
        while i < n {
            // (FIGURES[kind]({ variant: i }): the figure's scale is the one die its build draws from the war's stream)
            let scale = 0.95 + d.random() * 0.1;
            figs.push(Fig {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                yaw: 0.0,
                st: FigSt::Aboard,
                wp: 0,
                path: None,
                slot: None,
                t: 0.0,
                ph: d.random() * 6.0,
                delay: 0.0,
                fall: 0.0,
                l: [0.0; 3],
                lyaw: 0.0,
                lpath: Vec::new(),
                visible: false,
                scale,
                pose: ("stand", 0.0),
                gw: false,
            });
            i += 1.0;
        }
        Squad { figs, side, machine: kind == "machine", state: "aboard".into(), dead_t: 0.0, pose: None }
    }
    fn speed(&self) -> f64 {
        if self.machine { 3.1 } else { 4.3 }
    }
    /// `Q.alive`
    pub fn alive(&self) -> f64 {
        self.figs.iter().filter(|f| f.st != FigSt::Fall && f.st != FigSt::Dead).count() as f64
    }
    /// `Q.holding`
    pub fn holding(&self) -> f64 {
        self.figs.iter().filter(|f| f.st == FigSt::Hold).count() as f64
    }
    /// `Q.deploy(path, slots, gap)`
    pub fn deploy(&mut self, path: &[[f64; 3]], slots: &[[f64; 3]], gap: Option<f64>) {
        let gap = gap.unwrap_or(if self.machine { 0.55 } else { 0.4 });
        self.state = "deploying".into();
        let path = Rc::new(path.to_vec());
        for (i, f) in self.figs.iter_mut().enumerate() {
            if f.st != FigSt::Aboard {
                continue;
            }
            f.st = FigSt::Queue;
            f.delay = i as f64 * gap;
            f.path = Some(path.clone());
            f.wp = 0;
            f.slot = Some(slots[i % slots.len()]);
            f.x = path[0][0];
            f.y = path[0][1];
            f.z = path[0][2];
        }
    }
    /// `Q.stick(stick, path, toWorld, yaw)`
    pub fn stick(&mut self, stick: &[StickPt], path: &[StickPt], d: &mut dyn Dice) {
        self.state = "boarding".into();
        for (i, f) in self.figs.iter_mut().enumerate() {
            let s = stick[i % stick.len()];
            f.st = FigSt::Stick;
            f.l = [s.x, s.y, s.z];
            f.lyaw = s.yaw;
            let mut lp = vec![s];
            lp.extend_from_slice(path);
            f.lpath = lp;
            f.wp = 0;
            f.visible = true;
            f.t = d.random() * 3.0;
        }
    }
    /// `Q.embark(gap)`
    pub fn embark(&mut self, gap: f64) {
        let mut k = 0.0;
        for f in &mut self.figs {
            if f.st == FigSt::Stick {
                f.st = FigSt::Embark;
                f.delay = k * gap;
                k += 1.0;
            }
        }
    }
    /// `Q.boarded`
    pub fn boarded(&self) -> bool {
        !self.figs.iter().any(|f| f.st == FigSt::Stick || f.st == FigSt::Embark)
    }
    /// `Q.boardNow()`
    pub fn board_now(&mut self) {
        for f in &mut self.figs {
            if f.st == FigSt::Stick || f.st == FigSt::Embark {
                f.st = FigSt::Aboard;
                f.visible = false;
            }
        }
        if self.state == "boarding" {
            self.state = "aboard".into();
        }
    }
    /// `Q.clear(x, z, r)`
    pub fn clear(&self, x: f64, z: f64, r: f64) -> bool {
        for f in &self.figs {
            if f.st == FigSt::Queue || f.st == FigSt::Path || (f.st == FigSt::Run && m::hypot2(f.x - x, f.z - z) < r) {
                return false;
            }
        }
        true
    }
    /// `Q.center(out)`: how many, and where (None: `out` left as it was)
    pub fn center(&self) -> (f64, Option<Vector3>) {
        let (mut n, mut sx, mut sz, mut sy) = (0.0, 0.0, 0.0, 0.0);
        for f in &self.figs {
            if f.st != FigSt::Aboard && f.st != FigSt::Dead && f.st != FigSt::Fall {
                sx += f.x;
                sy += f.y;
                sz += f.z;
                n += 1.0;
            }
        }
        if n != 0.0 { (n, Some(Vector3::new(sx / n, sy / n, sz / n))) } else { (n, None) }
    }
    /// `Q.hit(n)`: kill n of the living, nearest the front first
    pub fn hit(&mut self, n: f64) {
        let mut n = n;
        for f in &mut self.figs {
            if n <= 0.0 {
                break;
            }
            if f.st == FigSt::Aboard || f.st == FigSt::Fall || f.st == FigSt::Dead {
                continue;
            }
            f.st = FigSt::Fall;
            f.fall = 0.0;
            n -= 1.0;
        }
    }
    /// `Q.killAll(aboardToo = true)`
    pub fn kill_all(&mut self, aboard_too: bool) {
        for f in &mut self.figs {
            if f.st == FigSt::Aboard {
                if aboard_too {
                    f.st = FigSt::Dead;
                    f.visible = false;
                }
                continue;
            }
            if f.st != FigSt::Dead {
                f.st = FigSt::Fall;
                f.fall = 0.0;
            }
        }
    }
    /// `Q.garrison()`
    pub fn garrison(&mut self, d: &mut dyn Dice) {
        self.state = "garrison".into();
        for f in &mut self.figs {
            if f.st == FigSt::Hold || f.st == FigSt::Run {
                f.st = FigSt::Guard;
                f.t = d.random() * 10.0;
            }
        }
    }
    /// rotary.js's shooter: `Q.figs.find(F => F.st === 'hold' && Math.random() < 0.5) || Q.figs.find(F => F.st === 'hold')`
    pub fn shooter(&self, d: &mut dyn Dice) -> [f64; 3] {
        let f = self
            .figs
            .iter()
            .find(|f| f.st == FigSt::Hold && d.random() < 0.5)
            .or_else(|| self.figs.iter().find(|f| f.st == FigSt::Hold));
        f.map_or([f64::NAN; 3], |f| [f.x, f.y, f.z])
    }
    /// `Q.figs.filter(F => states.includes(F.st)).length`
    pub fn count(&self, states: &[&str]) -> f64 {
        self.figs.iter().filter(|f| states.contains(&f.st.as_str())).count() as f64
    }
    /// ch46troops.js's dismount: the first `alive` figures aboard stay aboard to file out, the rest are gone
    pub fn keep_aboard(&mut self, alive: f64) {
        let mut alive = alive;
        for f in &mut self.figs {
            if f.st == FigSt::Aboard {
                if alive > 0.0 {
                    alive -= 1.0;
                } else {
                    f.st = FigSt::Gone;
                    f.visible = false;
                }
            }
        }
    }
    /// `Q.update(dt, time)`; `ground`: `o.groundY(x, z)`
    pub fn update(
        &mut self,
        dt: f64,
        time: f64,
        pose: Option<&Pose>,
        ground: &mut dyn FnMut(f64, f64) -> f64,
        d: &mut dyn Dice,
    ) {
        if let Some(p) = pose {
            self.pose = Some(*p);
        }
        let machine = self.machine;
        let speed = self.speed();
        let gph = time * if machine { 7.2 } else { 9.5 };
        let yaw0 = self.pose.map(|p| Euler::from_quaternion(p.q, EulerOrder::YXZ).y);
        for f in &mut self.figs {
            match f.st {
                FigSt::Aboard => {
                    f.visible = false;
                    continue;
                }
                FigSt::Stick | FigSt::Embark => {
                    let mut moving = false;
                    if f.st == FigSt::Embark && {
                        f.delay -= dt;
                        f.delay <= 0.0
                    } {
                        let p = &f.lpath;
                        let b = p[f.wp + 1];
                        let (dx, dz) = (b.x - f.l[0], b.z - f.l[2]);
                        let dd = m::hypot2(dx, dz);
                        let inside = f.wp + 4 >= p.len();
                        let v = speed * if inside { 0.6 } else { 0.85 } * dt;
                        moving = true;
                        if dd <= v {
                            f.l = [b.x, b.y, b.z];
                            f.wp += 1;
                            if f.wp >= p.len() - 1 {
                                f.st = FigSt::Aboard;
                                f.visible = false;
                                continue;
                            }
                        } else {
                            let a = p[f.wp];
                            let ll = m::hypot2(b.x - a.x, b.z - a.z);
                            let ll = if ll != 0.0 && !ll.is_nan() { ll } else { 1.0 };
                            f.l[0] += dx / dd * v;
                            f.l[2] += dz / dd * v;
                            f.l[1] = a.y + (b.y - a.y) * m::max(0.0, m::min(1.0, 1.0 - (dd - v) / ll));
                            f.lyaw += ang(f.lyaw, m::atan2(-dx, -dz)) * m::min(1.0, 10.0 * dt);
                        }
                    }
                    let pose = self.pose.expect("squad.js: a stick updated before its aircraft's transform");
                    let w = pose.to_world(Vector3::new(f.l[0], f.l[1], f.l[2]));
                    f.x = w.x;
                    f.y = w.y;
                    f.z = w.z;
                    f.yaw = f.lyaw + yaw0.unwrap();
                    if f.lpath[f.wp].g && (f.st == FigSt::Stick || f.lpath[f.wp + 1].g) {
                        f.y = ground(f.x, f.z);
                    }
                    if moving {
                        f.ph += dt * if machine { 7.2 } else { 9.5 };
                        f.pose = (if machine { "walk" } else { "run" }, if machine { gph } else { f.ph });
                    } else {
                        f.t += dt;
                        f.pose = (if machine { "stand" } else { "kneel" }, 0.0);
                    }
                }
                FigSt::Queue => {
                    f.delay -= dt;
                    f.visible = false;
                    if f.delay <= 0.0 {
                        f.st = FigSt::Path;
                        f.visible = true;
                    }
                    continue;
                }
                FigSt::Path | FigSt::Run => {
                    let path = f.path.clone().unwrap();
                    let tgt = if f.st == FigSt::Path {
                        let p = path[f.wp + 1];
                        [p[0], p[2]]
                    } else {
                        let s = f.slot.unwrap();
                        [s[0], s[1]]
                    };
                    let (dx, dz) = (tgt[0] - f.x, tgt[1] - f.z);
                    let dd = m::hypot2(dx, dz);
                    let v = if f.st == FigSt::Path { speed * 0.7 } else { speed } * dt;
                    if dd <= v {
                        f.x = tgt[0];
                        f.z = tgt[1];
                        if f.st == FigSt::Path {
                            f.wp += 1;
                            if f.wp >= path.len() - 1 {
                                f.st = FigSt::Run;
                            }
                        } else {
                            f.st = FigSt::Hold;
                            f.t = 0.0;
                        }
                    } else {
                        f.x += dx / dd * v;
                        f.z += dz / dd * v;
                        f.yaw += ang(f.yaw, m::atan2(-dx, -dz)) * m::min(1.0, 10.0 * dt);
                    }
                    if f.st == FigSt::Path && f.wp + 1 < path.len() {
                        let (a, b) = (path[f.wp], path[f.wp + 1]);
                        let ll = m::hypot2(b[0] - a[0], b[2] - a[2]);
                        let ll = if ll != 0.0 && !ll.is_nan() { ll } else { 1.0 };
                        let k = 1.0 - m::hypot2(b[0] - f.x, b[2] - f.z) / ll;
                        f.y = a[1] + (b[1] - a[1]) * m::max(0.0, m::min(1.0, k));
                    } else {
                        f.y = ground(f.x, f.z);
                    }
                    f.ph += dt * if machine { 7.2 } else { 9.5 };
                    f.pose = (if machine { "walk" } else { "run" }, if machine { gph } else { f.ph });
                }
                FigSt::Hold => {
                    f.t += dt;
                    f.y = ground(f.x, f.z);
                    let s = f.slot.unwrap();
                    let want = s[2] + if machine { m::sin(time * 0.7) * 0.9 } else { 0.0 };
                    f.yaw += ang(f.yaw, want) * m::min(1.0, if machine { 6.0 } else { 4.0 } * dt);
                    f.pose = (if machine { "stand" } else { "kneel" }, 0.0);
                }
                FigSt::Guard => {
                    f.t += dt;
                    f.y = ground(f.x, f.z);
                    if !machine && f.t % 9.0 < dt {
                        let s = f.slot.unwrap();
                        f.slot = Some([s[0], s[1], s[2] + (d.random() - 0.5) * 1.6]);
                    }
                    let s = f.slot.unwrap();
                    f.yaw +=
                        ang(f.yaw, s[2] + if machine { m::sin(time * 0.7) * 0.9 } else { 0.0 }) * m::min(1.0, 2.0 * dt);
                    f.pose = ("stand", 0.0);
                }
                FigSt::Fall => {
                    f.fall += dt * 1.6;
                    f.pose = ("fall", f.fall);
                    if f.fall >= 1.0 {
                        f.st = FigSt::Dead;
                    }
                }
                FigSt::Dead => f.pose = ("dead", 1.0),
                FigSt::Gone => {}
            }
        }
        if self.state == "boarding" && self.boarded() {
            self.state = "aboard".into();
        }
        if self.state != "aboard" && self.alive() == 0.0 {
            self.dead_t += dt;
        }
    }
}

/// The war's squads by handle (the rotary module's [`Squads`] host keeps them: one pool for the whole war).
#[derive(Clone, Debug, Default)]
pub struct SquadPool {
    /// (handle, squad), in the order they were made
    pub squads: Vec<(SquadId, Squad)>,
    pub next: SquadId,
}
impl SquadPool {
    /// A new squad's handle (the JS's squads are numbered from 1 in the order they are made).
    pub fn make(&mut self, side: u8, n: f64, kind: &str, d: &mut dyn Dice) -> SquadId {
        self.next += 1;
        let q = Squad::new(side, n, kind, d);
        self.squads.push((self.next, q));
        self.next
    }
    pub fn get(&self, q: SquadId) -> &Squad {
        &self.squads.iter().find(|(k, _)| *k == q).unwrap_or_else(|| panic!("squad.js: no squad {q}")).1
    }
    pub fn get_mut(&mut self, q: SquadId) -> &mut Squad {
        &mut self.squads.iter_mut().find(|(k, _)| *k == q).unwrap_or_else(|| panic!("squad.js: no squad {q}")).1
    }
    /// `Q.dispose()`: the squad leaves the scene (its figures are the program's to drop); the rotary module may still
    /// hold it (a squad the ground war took goes on being updated), so it stays in the pool
    pub fn dispose(&mut self, q: SquadId) {
        let _ = self.get(q);
    }
}

/// A landing's stick in the ground war (groundwar.js's `L.Q`): the same squad as the rotary module's, by its handle.
#[derive(Debug)]
pub struct PoolStick {
    pub pool: Rc<RefCell<SquadPool>>,
    pub q: SquadId,
}
impl Stick for PoolStick {
    fn update(&mut self, dt: f64, t: f64, ground: &mut dyn FnMut(f64, f64) -> f64, d: &mut dyn Dice) {
        self.pool.borrow_mut().get_mut(self.q).update(dt, t, None, ground, d);
    }
    fn figs(&self) -> Vec<StickFig> {
        self.pool
            .borrow()
            .get(self.q)
            .figs
            .iter()
            .map(|f| StickFig { st: f.st.as_str().into(), x: f.x, z: f.z, yaw: f.yaw, gw: f.gw })
            .collect()
    }
    fn take(&mut self, k: usize) {
        let mut p = self.pool.borrow_mut();
        let f = &mut p.get_mut(self.q).figs[k];
        f.gw = true;
        f.st = FigSt::Gone;
    }
    fn trim(&mut self, keep: usize) {
        let mut p = self.pool.borrow_mut();
        for f in p.get_mut(self.q).figs.iter_mut().skip(keep) {
            f.st = FigSt::Gone;
            f.gw = true;
        }
    }
    fn kill_all(&mut self) {
        self.pool.borrow_mut().get_mut(self.q).kill_all(true);
    }
    fn dispose(&mut self) {
        self.pool.borrow_mut().dispose(self.q);
    }
}
