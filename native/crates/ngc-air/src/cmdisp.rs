//! The player's countermeasures dispenser: port of `game/js/units/defence/cm.js` `createDispenser` (the ALE-39 of the
//! HORNET and the TOMCAT). A press queues a program of cartridges; every frame the queue fires one cartridge per `gap`
//! seconds out of the next port. The flare or chaff itself goes into the war's countermeasure lists (cm.js
//! `dropFlare` / `dropChaff`, ported in ngc-war's `Cm`): here it is handed to the caller as a [`DropCm`].
//!
//! cm.js's module state (the flares, chaff and smoke in the air, the RWR picture) is not here: it is the war's.

use crate::min;
use ngc_core::three::{Quaternion, Vector3};
use std::collections::VecDeque;

/// cm.js `CM_RULES.flare.eject` / `CM_RULES.chaff.eject` (m/s out of the port).
pub const FLARE_EJECT: f64 = 24.0;
pub const CHAFF_EJECT: f64 = 14.0;

/// A cartridge kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmKind {
    Flare,
    Chaff,
}
impl CmKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CmKind::Flare => "flare",
            CmKind::Chaff => "chaff",
        }
    }
    pub fn parse(s: &str) -> Option<CmKind> {
        match s {
            "flare" => Some(CmKind::Flare),
            "chaff" => Some(CmKind::Chaff),
            _ => None,
        }
    }
}

/// `createDispenser(o)`'s options: name, loads, cartridges per press, the gap between them, the ports (local) and the
/// ejection directions (local) per kind.
#[derive(Clone, Debug, PartialEq)]
pub struct DispenserSpec {
    pub name: &'static str,
    pub flares: f64,
    pub chaff: f64,
    /// `program: { flare, chaff }` (`?? 1`)
    pub program: [f64; 2],
    /// `gap ?? 0.18`
    pub gap: f64,
    pub ports: Vec<[f64; 3]>,
    /// `eject: { flare, chaff }`
    pub eject: [[f64; 3]; 2],
    /// `o.mirror`: the x of the ejection mirrored for ports on the left
    pub mirror: bool,
}

/// One cartridge out: the countermeasure the war adds (`dropFlare(x, y, z, vx, vy, vz)` / `dropChaff`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropCm {
    pub kind: CmKind,
    pub p: Vector3,
    pub v: Vector3,
}

/// The aircraft's pose the dispenser fires from (`pose`: `toWorld`, `dirWorld`, `vel`).
#[derive(Clone, Copy, Debug)]
pub struct CmPose {
    pub pos: Vector3,
    pub q: Quaternion,
    pub vel: Vector3,
}

/// `createDispenser(o)`: the dispenser's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Dispenser {
    pub spec: DispenserSpec,
    pub flare: f64,
    pub chaff: f64,
    pub queue: VecDeque<CmKind>,
    pub t: f64,
    /// the next port (`D.port`, counts up without wrapping)
    pub port: usize,
    /// `performance.now()` of the last cartridge (ms)
    pub last_t: f64,
    /// `D.last` ('' = none)
    pub last: Option<CmKind>,
    pub armed: bool,
    pub rearm_t: f64,
}

impl Dispenser {
    pub fn new(spec: DispenserSpec) -> Dispenser {
        Dispenser {
            flare: spec.flares,
            chaff: spec.chaff,
            queue: VecDeque::new(),
            t: 0.0,
            port: 0,
            last_t: -99.0,
            last: None,
            armed: true,
            rearm_t: 0.0,
            spec,
        }
    }
    fn count(&self, k: CmKind) -> f64 {
        match k {
            CmKind::Flare => self.flare,
            CmKind::Chaff => self.chaff,
        }
    }
    fn count_mut(&mut self, k: CmKind) -> &mut f64 {
        match k {
            CmKind::Flare => &mut self.flare,
            CmKind::Chaff => &mut self.chaff,
        }
    }
    /// `D.press(kind)`: queue a program; false when disarmed or empty (`say` gets the message).
    pub fn press(&mut self, kind: CmKind, say: &mut dyn FnMut(&str, f64)) -> bool {
        if !self.armed {
            return false;
        }
        if self.count(kind) <= 0.0 {
            say(
                &format!(
                    "{} OUT  -  REARM ON THE CARRIER OR A FRIENDLY PAD",
                    if kind == CmKind::Flare { "FLARES" } else { "CHAFF" }
                ),
                1.4,
            );
            return false;
        }
        let n = min(self.count(kind), self.spec.program[kind as usize]);
        let mut i = 0.0;
        while i < n {
            self.queue.push_back(kind);
            i += 1.0;
        }
        true
    }
    /// `D.update(dt, pose)`: fire the next queued cartridge when the gap has run out. `now` is `performance.now()`.
    pub fn update(&mut self, dt: f64, pose: Option<&CmPose>, now: f64) -> Option<DropCm> {
        self.t -= dt;
        let pose = pose?;
        if self.queue.is_empty() || self.t > 0.0 {
            return None;
        }
        let kind = self.queue.pop_front().unwrap();
        if self.count(kind) <= 0.0 {
            self.queue.clear();
            return None;
        }
        *self.count_mut(kind) -= 1.0;
        self.t = self.spec.gap;
        self.last_t = now;
        self.last = Some(kind);
        let port = self.spec.ports[self.port % self.spec.ports.len()];
        self.port += 1;
        let p = Vector3::new(port[0], port[1], port[2]).apply_quaternion(pose.q).add(pose.pos);
        let ej = self.spec.eject[kind as usize];
        let mx = if port[0] < 0.0 && self.spec.mirror { -1.0 } else { 1.0 };
        let d = Vector3::new(ej[0] * mx, ej[1], ej[2]).normalize().apply_quaternion(pose.q);
        let sp = if kind == CmKind::Flare { FLARE_EJECT } else { CHAFF_EJECT };
        let v = pose.vel;
        Some(DropCm { kind, p, v: Vector3::new(v.x + d.x * sp, v.y + d.y * sp, v.z + d.z * sp) })
    }
    /// `D.rearm(dt)`: a cartridge at a time; true while still loading.
    pub fn rearm(&mut self, dt: f64) -> bool {
        self.rearm_t -= dt;
        if self.flare >= self.spec.flares && self.chaff >= self.spec.chaff {
            return false;
        }
        if self.rearm_t <= 0.0 {
            self.rearm_t = 0.12;
            if self.flare < self.spec.flares {
                self.flare += 1.0;
            } else {
                self.chaff += 1.0;
            }
        }
        true
    }
    /// `D.reset()`.
    pub fn reset(&mut self) {
        self.flare = self.spec.flares;
        self.chaff = self.spec.chaff;
        self.queue.clear();
    }
    /// `D.full()`.
    pub fn full(&self) -> bool {
        self.flare >= self.spec.flares && self.chaff >= self.spec.chaff
    }
}
