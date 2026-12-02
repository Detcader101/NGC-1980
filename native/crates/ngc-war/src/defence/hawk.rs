//! units/defence/sam_hawk.js `createHawkBattery` (lines 107-172): WESTGATE AFB's Improved HAWK platoon's fire
//! control. It does not search on its own: a host hands it targets (`engage`), it lays the HPIR (the illuminator) on the
//! first job's target or sweeps its sector, lays each job's M192 launcher on its target and fires when it is on, flies
//! the round a plain pursuit to the target point (the visual's simulation: [`super::samfx`]), and reloads each rail on
//! a timer.
//!
//! The battery's model is `ngc_models_ground::sams::HawkBattery` (this crate does not depend on a model crate): the
//! fire control reads its transforms (the launchers' roots, `az`, `el`, slots; the HPIR's root), which it keeps as
//! three.js does in a [`Graph`] with buildHawkBattery's numbers, and gives the program the angles and states to put
//! on the model's handles, named as the model names them: `lnch[i].az` (rotation y = [`M192::az_a`]), `lnch[i].el`
//! (rotation x = [`M192::el_a`]), `lnch[i].msl[k]` (shown while [`M192::msl`]`[k]`), `par.1` / `cwar.1` (rotation y =
//! [`HawkBattery::par`] / [`HawkBattery::cwar`]), `hpir.1` / `hpir.2` (rotation y / x = [`HawkBattery::hpir`]).

use ngc_core::dice::Dice;
use ngc_core::jsmath::{asin, atan2, max, min, sin};
use ngc_core::three::{Euler, Graph, ObjId, Vector3};

use super::samfx::SamVis;
use crate::orders::ang_diff;

/// `HAWK`: the MIM-23B's figures, the round's top speed, the reload and the round's time out.
pub mod hawk_t {
    pub const MSL_L: f64 = 5.03;
    pub const MSL_D: f64 = 0.36;
    pub const SPAN: f64 = 1.19;
    pub const SPEED: f64 = 1500.0;
    pub const RELOAD: f64 = 45.0;
    pub const TIMEOUT: f64 = 16.0;
}
const D2R: f64 = std::f64::consts::PI / 180.0;

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}

/// One M192 launcher: its nodes and what the fire control sets on the model's handles.
#[derive(Clone, Debug, PartialEq)]
pub struct M192 {
    pub root: ObjId,
    pub az: ObjId,
    pub el: ObjId,
    pub slots: [ObjId; 3],
    /// each slot's round (its node: the missile's root on the slot)
    pub rounds: [ObjId; 3],
    /// `L.azA`, `L.elA`: the launcher's laid angles (the model's `az` rotation y, `el` rotation x)
    pub az_a: f64,
    pub el_a: f64,
    /// `L.reloadT`
    pub reload_t: f64,
    /// `L.msl[k]` is there (a round on the rail)
    pub msl: [bool; 3],
}

/// A job: a target being engaged by a launcher (`{ getPos, onKill, L, t }`; the host names the target).
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub target: u64,
    pub l: usize,
    pub t: f64,
}
/// A round in flight.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub p: Vector3,
    pub dir: Vector3,
    pub spd: f64,
    pub age: f64,
    pub vis: SamVis,
    pub job: Job,
}
/// What a step did that the program shows or answers: a round off a rail, a kill (`onKill(p)` and `fx.flak` there).
#[derive(Clone, Debug, PartialEq)]
pub enum HawkEvent {
    /// (launcher, slot, where, which way): the round's visual's launch (`vis.launch(p - 2.6 dir, dir, ground)`)
    Fired { l: usize, k: usize, p: Vector3, dir: Vector3 },
    /// the round reached its target: `fx.flak(p)`, `job.onKill(p)`
    Kill { target: u64, p: Vector3 },
}

/// `createHawkBattery(host, x, y, z, yaw)`.
#[derive(Clone, Debug)]
pub struct HawkBattery {
    pub g: Graph,
    pub group: ObjId,
    pub lnch: Vec<M192>,
    /// the HPIR's root (its world place and heading lay the illuminator)
    pub hpir_root: ObjId,
    /// `t`: the sector search's clock
    pub t: f64,
    /// `hp`: the HPIR's laid angles (the model's `hpir.1` rotation y, `hpir.2` rotation x)
    pub hp: (f64, f64),
    /// the HPIR's handles as last set (`hpir.1` rotation y, `hpir.2` rotation x: `hp` after each update, 0 before)
    pub hpir: (f64, f64),
    /// the PAR's and CWAR's antennas (rotation y)
    pub par: f64,
    pub cwar: f64,
    pub jobs: Vec<Job>,
    pub flights: Vec<Flight>,
    /// visuals of rounds gone whose effects still run (`fading`)
    pub fading: Vec<SamVis>,
}

impl HawkBattery {
    /// The platoon at (x, y, z) turned `yaw` (buildHawkBattery's layout: three M192s at the front, the HPIR behind them).
    pub fn new(x: f64, y: f64, z: f64, yaw: f64) -> HawkBattery {
        let mut g = Graph::new();
        let scene = g.create();
        let group = g.create();
        g.add(scene, group);
        let mut lnch = Vec::new();
        for [lx, lz] in [[-34.0, -26.0], [0.0, -36.0], [34.0, -26.0]] {
            let root = g.create();
            g[root].position = Vector3::new(lx, 0.0, lz);
            g[root].set_rotation(Euler::xyz(0.0, 0.0, 0.0));
            g.add(group, root);
            let az = g.create();
            g[az].position = Vector3::new(0.0, 1.0, 0.0);
            g.add(root, az);
            let el = g.create();
            g[el].position = Vector3::new(0.0, 1.0, 0.0);
            g.add(az, el);
            let mut slots = [az; 3];
            let mut rounds = [az; 3];
            for (k, [sx, sy]) in [[-0.66, 0.3], [0.0, 0.95], [0.66, 0.3]].into_iter().enumerate() {
                let s = g.create();
                g[s].position = Vector3::new(sx, sy - 0.1 - hawk_t::MSL_D / 2.0 - 0.02, -0.9);
                g.add(el, s);
                let m = g.create();
                g.add(s, m);
                slots[k] = s;
                rounds[k] = m;
            }
            // (`L.azA = 0; L.elA = 12 deg; L.el.rotation.x = L.elA`)
            let el_a = 12.0 * D2R;
            g[el].set_rotation(Euler::xyz(el_a, 0.0, 0.0));
            lnch.push(M192 { root, az, el, slots, rounds, az_a: 0.0, el_a, reload_t: 0.0, msl: [true; 3] });
        }
        let hpir_root = g.create();
        g[hpir_root].position = Vector3::new(0.0, 0.0, -6.0);
        g[hpir_root].set_rotation(Euler::xyz(0.0, 0.0, 0.0));
        g.add(group, hpir_root);
        g[group].position = Vector3::new(x, y, z);
        g[group].set_rotation(Euler::xyz(0.0, yaw, 0.0));
        g.update_matrix_world(group, true);
        HawkBattery {
            g,
            group,
            lnch,
            hpir_root,
            t: 0.0,
            hp: (0.0, 0.1),
            hpir: (0.0, 0.0),
            par: 0.0,
            cwar: 0.0,
            jobs: Vec::new(),
            flights: Vec::new(),
            fading: Vec::new(),
        }
    }
    /// The launchers' and the HPIR's laid angles onto the nodes (after a state is loaded).
    pub fn pose(&mut self) {
        for k in 0..self.lnch.len() {
            let (az, el, a, e) = (self.lnch[k].az, self.lnch[k].el, self.lnch[k].az_a, self.lnch[k].el_a);
            self.g[az].set_rotation(Euler::xyz(0.0, a, 0.0));
            self.g[el].set_rotation(Euler::xyz(e, 0.0, 0.0));
        }
    }
    /// `aimLocal(root, dir)`: a world direction as azimuth / elevation in the node's frame.
    fn aim_local(&mut self, root: ObjId, dir: Vector3) -> (f64, f64) {
        let q = self.g.get_world_quaternion(root).invert();
        let w = dir.apply_quaternion(q);
        (atan2(-w.x, -w.z), asin(clamp(w.y, -1.0, 1.0)))
    }
    /// `engage(getPos, onKill)`: a job on the first launcher with a round (true if the target is already engaged; false
    /// when no launcher has one).
    pub fn engage(&mut self, target: u64) -> bool {
        if self.jobs.iter().any(|j| j.target == target) {
            return true;
        }
        let Some(l) = self.lnch.iter().position(|l| l.msl.iter().any(|&m| m)) else { return false };
        self.jobs.push(Job { target, l, t: 0.0 });
        true
    }
    /// `busy()`
    pub fn busy(&self) -> usize {
        self.jobs.len() + self.flights.len()
    }
    /// `rounds()`: rounds on the rails.
    pub fn rounds(&self) -> usize {
        self.lnch.iter().map(|l| l.msl.iter().filter(|&&m| m).count()).sum()
    }

    /// `update(dt)`. `pos`: a target's place now (`getPos()`: None when it is gone); `ground`: `host.ground`; `fx`:
    /// the host has effects (the visuals' dice).
    pub fn update(
        &mut self,
        dt: f64,
        pos: &dyn Fn(u64) -> Option<Vector3>,
        ground: &dyn Fn(f64, f64) -> f64,
        fx: bool,
        d: &mut dyn Dice,
    ) -> Vec<HawkEvent> {
        let mut out = Vec::new();
        self.t += dt;
        // 20 rpm (real), both acquisition radars
        self.par += dt * 2.1;
        self.cwar += dt * 2.1;
        // HPIR: sector search, or on the first job's target
        let j0 = self.jobs.first().or_else(|| self.flights.first().map(|f| &f.job)).map(|j| j.target);
        let mut want = (sin(self.t * 0.3) * 0.6, 0.12);
        if let Some(tp) = j0.and_then(pos) {
            let v = self.g.get_world_position(self.hpir_root);
            want = self.aim_local(self.hpir_root, tp.sub(v).normalize());
        }
        self.hp.0 += clamp(ang_diff(self.hp.0, want.0), -1.2 * dt, 1.2 * dt);
        self.hp.1 += clamp(want.1 - self.hp.1, -0.8 * dt, 0.8 * dt);
        self.hpir = self.hp;
        // jobs: lay the launcher, then fire
        let mut i = self.jobs.len();
        while i > 0 {
            i -= 1;
            let l = self.jobs[i].l;
            let p = pos(self.jobs[i].target);
            self.jobs[i].t += dt;
            let Some(p) = p else {
                self.jobs.remove(i);
                continue;
            };
            let root = self.lnch[l].root;
            let v = self.g.get_world_position(root);
            let (aaz, ael) = self.aim_local(root, p.sub(v).normalize());
            let ael = clamp(ael + 0.1, 10.0 * D2R, 65.0 * D2R);
            let lr = &mut self.lnch[l];
            lr.az_a += clamp(ang_diff(lr.az_a, aaz), -1.0 * dt, 1.0 * dt);
            lr.el_a += clamp(ael - lr.el_a, -0.7 * dt, 0.7 * dt);
            let (az, el, a, e) = (lr.az, lr.el, lr.az_a, lr.el_a);
            self.g[az].set_rotation(Euler::xyz(0.0, a, 0.0));
            self.g[el].set_rotation(Euler::xyz(e, 0.0, 0.0));
            if self.jobs[i].t > 1.2 && ang_diff(a, aaz).abs() < 0.05 && (ael - e).abs() < 0.05 {
                let job = self.jobs.remove(i);
                self.fire(job, fx, d, &mut out);
            }
        }
        // rounds in flight: pure pursuit to the target point (game), drawn by samfx
        let mut i = self.flights.len();
        while i > 0 {
            i -= 1;
            let p = pos(self.flights[i].job.target);
            let f = &mut self.flights[i];
            f.age += dt;
            if let Some(p) = p {
                f.dir = f.dir.lerp(p.sub(f.p).normalize(), min(1.0, dt * 4.0)).normalize();
            }
            f.spd = min(hawk_t::SPEED, f.spd + 900.0 * dt);
            f.p = f.p.add_scaled_vector(f.dir, f.spd * dt);
            f.vis.step(f.p, f.dir, f.spd, dt, fx, ground, d);
            let hit = p.is_some_and(|p| f.p.distance_to(p) < max(40.0, f.spd * dt * 1.2));
            if hit || p.is_none() || f.age > hawk_t::TIMEOUT || f.p.y < ground(f.p.x, f.p.z) {
                let how = if hit {
                    "hit"
                } else if f.p.y < ground(f.p.x, f.p.z) + 2.0 {
                    "ground"
                } else {
                    "self"
                };
                f.vis.end(how, true, fx, d);
                let f = self.flights.remove(i);
                if !f.vis.dead {
                    self.fading.push(f.vis.clone());
                }
                if hit {
                    out.push(HawkEvent::Kill { target: f.job.target, p: f.p });
                }
            }
        }
        let mut i = self.fading.len();
        while i > 0 {
            i -= 1;
            if !self.fading[i].tick(dt, fx, ground, d) {
                self.fading.remove(i);
            }
        }
        // reloads (timed), the rails back to the ready position when idle
        for k in 0..self.lnch.len() {
            let l = &mut self.lnch[k];
            if l.msl.iter().any(|&m| !m) {
                l.reload_t += dt;
                if l.reload_t > hawk_t::RELOAD {
                    l.reload_t = 0.0;
                    let s = l.msl.iter().position(|&m| !m).unwrap();
                    l.msl[s] = true; // (a new round on the rail: buildHawkMissile, the renderer's)
                }
            }
            if !self.jobs.iter().any(|j| j.l == k) {
                let l = &mut self.lnch[k];
                l.el_a += clamp(12.0 * D2R - l.el_a, -0.3 * dt, 0.3 * dt);
                let (el, e) = (l.el, l.el_a);
                self.g[el].set_rotation(Euler::xyz(e, 0.0, 0.0));
            }
        }
        out
    }

    /// `fire(J)`: the first round on the job's launcher off its slot, on its way (`spd` 60), its visual launched.
    fn fire(&mut self, job: Job, fx: bool, d: &mut dyn Dice, out: &mut Vec<HawkEvent>) {
        let l = job.l;
        let Some(k) = self.lnch[l].msl.iter().position(|&m| m) else { return };
        self.lnch[l].msl[k] = false;
        self.lnch[l].reload_t = 0.0;
        let m = self.lnch[l].rounds[k];
        self.g.update_matrix_world(m, true);
        let p = self.g.get_world_position(m);
        let q = self.g.get_world_quaternion(m);
        let dir = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(q);
        let mut vis = SamVis::new("hawk", false, None);
        vis.launch(fx, d);
        out.push(HawkEvent::Fired { l, k, p, dir });
        self.flights.push(Flight { p, dir, spd: 60.0, age: 0.0, vis, job });
    }
}
