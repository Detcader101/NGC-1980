//! The soldier from the ground up (`docs/ngc1980/SOLDIER.md`; brief `docs/ngc1980/native-briefs/soldier1.md`).
//!
//! **Not a port.** The exact port of the JS game's soldier is `ngc-infantry`; this crate is the stack that replaces it
//! on foot: a controller stepped on a fixed tick of 360 a second from the control table's actions, the same for a
//! person and an AI agent (docs/ngc1980/ARENA.md, F5 and F6), with everything that shapes movement and aim (inertia,
//! lean, sway, recoil) inside the crate and nothing in a camera script. It reads `ngc-infantry` for what is data and
//! right (weapons, ballistics, the medical model, classes, seats, the physiology's numbers) through its public calls.
//!
//! Engine-free: no renderer, window or audio crate.
//!
//! Modules: [`data`] (every number with its source), [`input`] (one tick's input: plain values), [`world`] (the
//! world as the soldier asks it, [`world::SoldierWorld`], and a box world for tests), [`soldier`] (the state, the step,
//! the view), [`step`] (frames into ticks), [`phys`] (the body's physiology, the source's rules typed), [`gun`] (the
//! weapon as far as job 1 needs it: cadence, rounds, a cancellable reload, the sights' curve, the recoil pattern),
//! [`measure`] (the acceptance measurements, new and old alike), [`oldpath`] (the old controller, `ngc-infantry`'s `MarineSim`, driven headless for comparison), [`arena`] (the
//! inputs as the arena's actions and the state as its observation), [`skelfile`] (the skeleton and the clips as
//! committed: `soldier.skel`, `soldier.clips`), [`pose`] (the skeleton's pose from the controller's view: clips,
//! tables, inertialization, inverse kinematics), [`arms`] (arms1: the M21 and its telescope).

pub mod arena;
// arms1: the M21 and its telescope as data (docs/ngc1980/findings/native-arms.md)
pub mod arms;
pub mod data;
pub mod gun;
pub mod input;
pub mod measure;
pub mod oldpath;
pub mod phys;
pub mod pose;
pub mod script;
pub mod skelfile;
pub mod soldier;
pub mod step;
pub mod world;

pub use input::{Buttons, Input, Settings};
pub use soldier::{Event, Soldier, Stance, View};
pub use step::{FrameInput, Stepper};
pub use world::{BoxWorld, SoldierWorld};
