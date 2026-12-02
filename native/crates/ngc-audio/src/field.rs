//! The war's ground fight heard (a host for `rwaudio`, not a port): groundwar.js `sound()`'s binding (the mailbox's
//! CDX-20261114-034) with the program's departures on top. The program hands it the war's events each frame.
//!
//! **As the JS** (`native = false`): every event within the module's ranges goes to `RwAudio::event` at once, in
//! order, its ammo name unchanged (so the Marines' `m16` / `m60` / `m203` are silent, as in the JS).
//!
//! **Native** (`native = true`; each a departure listed in the findings):
//! - the Marines' `m16` is played as `rifle` and `m60` as `mg` (RwAudio's names; decided by the orchestrator); an
//!   `m203` goes to the infantry module's `shot` with weapon `M203` (its own distance delay and dulling);
//! - **one rule of distance** (the sweep's S2): every event is heard `d / 340` s late (RwAudio plays at once: its call
//!   is held in a queue until then), and every shot, main gun and blast gets the weight layers (`weight`: the body,
//!   the crack dulled by the air, the rolling boom, the space), which carry their own delay; past 150 m a shot's or a
//!   blast's RwAudio burst (bright, the air would have taken it) is left out and the weight layer alone is heard;
//! - shots heard beyond RwAudio's 500 m (out to 2 km: a far gun is a thump) through the weight layer alone.

use crate::infantryaudio::{InfantryAudio, ShotIn};
use crate::rwaudio::{RwAudio, RwEvent};
use crate::weight::{Place, Weight};
use crate::{AudioCtx, Node};

const C_SOUND: f64 = 340.0;

/// A war event as the program reads it (owned: it may wait in the queue).
#[derive(Clone, Debug, Default)]
pub struct FieldEvent {
    pub e: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub z: f64,
    pub v: f64,
    pub stumble: f64,
    pub ammo: String,
    pub big: f64,
    pub unit: bool,
    pub pen: Option<bool>,
    pub kind: Option<String>,
}

impl FieldEvent {
    fn rw(&self) -> RwEvent<'_> {
        RwEvent {
            e: &self.e,
            x: self.x,
            y: self.y,
            z: self.z,
            v: self.v,
            stumble: self.stumble,
            ammo: &self.ammo,
            big: self.big,
            unit: self.unit,
            pen: self.pen,
            kind: self.kind.as_deref(),
        }
    }
}

/// See the module's notes.
pub struct Field {
    pub rw: RwAudio,
    /// the infantry module for the M203s, made at the first one (it keeps a breath voice and a reverb running)
    inf: Option<InfantryAudio>,
    master: Option<Node>,
    native: bool,
    ear: [f64; 3],
    right: [f64; 3],
    queue: Vec<(f64, FieldEvent)>,
    /// events heard so far (for the report): played by RwAudio, by the weight layer, as M203s
    pub heard: [u64; 3],
}

impl Field {
    /// groundwar.js: `new RwAudio(sfx.ctx, sfx.master); rwa.out.gain.value = 0.7`.
    pub fn new(c: &mut AudioCtx, master: Option<Node>, native: bool) -> Field {
        let rw = RwAudio::new(c, master);
        c.set_value(rw.out.gain(), 0.7);
        Field { rw, inf: None, master, native, ear: [0.0; 3], right: [1.0, 0.0, 0.0], queue: Vec::new(), heard: [0; 3] }
    }

    /// The listener (the camera) and its right (for the pan).
    pub fn listener(&mut self, ear: [f64; 3], right: [f64; 3]) {
        self.ear = ear;
        self.right = right;
        self.rw.listener(ear[0], ear[1], ear[2]);
    }

    fn place(&self, e: &FieldEvent) -> Option<(f64, f64)> {
        let x = e.x?;
        let y = e.y.unwrap_or(self.ear[1]);
        let d = [x - self.ear[0], y - self.ear[1], e.z - self.ear[2]];
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if !n.is_finite() {
            return None;
        }
        let pan = if n > 0.5 { (d[0] * self.right[0] + d[1] * self.right[1] + d[2] * self.right[2]) / n } else { 0.0 };
        Some((n, pan))
    }

    /// One event of the war's ground fight, in the step's order.
    pub fn event(&mut self, c: &mut AudioCtx, weight: Option<&mut Weight>, mut ev: FieldEvent) {
        // CDX-034: a step is heard only within 45 m (horizontal)
        if ev.e == "step" {
            let Some(x) = ev.x else { return };
            if (x - self.ear[0]).hypot(ev.z - self.ear[2]) >= 45.0 {
                return;
            }
        }
        if !self.native {
            self.rw.event(c, &ev.rw());
            self.heard[0] += 1;
            return;
        }
        match ev.ammo.as_str() {
            "m16" => ev.ammo = "rifle".into(),
            "m60" => ev.ammo = "mg".into(),
            _ => {}
        }
        let Some((d, pan)) = self.place(&ev) else {
            self.rw.event(c, &ev.rw());
            return;
        };
        let loud = matches!(ev.e.as_str(), "shot" | "mainGun" | "blast");
        if ev.e == "shot" && ev.ammo == "m203" {
            let master = self.master;
            let inf = self.inf.get_or_insert_with(|| {
                let mut a = InfantryAudio::new(master);
                a.init(c);
                a
            });
            inf.shot(c, &ShotIn { weapon: "M203", dist: d.max(2.0), pan, crack: None, echo: true });
            self.heard[2] += 1;
            return;
        }
        if loud && let Some(w) = weight {
            match ev.e.as_str() {
                "blast" => {
                    if d < 2500.0 {
                        let big = if ev.big.is_finite() && ev.big > 0.0 { ev.big } else { 1.0 };
                        w.blast(c, d, big, pan);
                        self.heard[1] += 1;
                    }
                }
                _ => {
                    let weapon = match (ev.e.as_str(), ev.ammo.as_str()) {
                        ("mainGun", _) | (_, "tankgun" | "mbt120" | "mbt125" | "coil120") => "M68",
                        (_, "mg") => "M60",
                        (_, "law") => "M72A2",
                        (_, "rifle" | "xm7") => "M16A1",
                        _ => "",
                    };
                    let range = if weapon == "M68" { 4000.0 } else { 2000.0 };
                    if !weapon.is_empty() && d < range {
                        w.report(c, weapon, d, pan, Place::Open);
                        self.heard[1] += 1;
                    }
                }
            }
        }
        // past 150 m the air has taken RwAudio's bright burst: the weight layer alone
        if loud && d > 150.0 {
            return;
        }
        let due = c.current_time() + d / C_SOUND;
        self.queue.push((due, ev));
    }

    /// Plays the held events whose sound has arrived (call once a frame).
    pub fn tick(&mut self, c: &mut AudioCtx) {
        let now = c.current_time();
        let mut i = 0;
        while i < self.queue.len() {
            if self.queue[i].0 <= now {
                let (_, ev) = self.queue.remove(i);
                self.rw.event(c, &ev.rw());
                self.heard[0] += 1;
            } else {
                i += 1;
            }
        }
    }
}

/// The player on foot: the binding and the player now live in [`crate::onfoot`] (driven by the program since
/// ngc/native-footsound).
pub use crate::onfoot::OnFoot;
