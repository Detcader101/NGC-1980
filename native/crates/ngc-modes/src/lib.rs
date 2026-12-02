//! Game modes as rulesets over the war's world (`docs/ngc1980/native-briefs/modes1.md`; SWEEP.md, "Design taken from
//! a study of Joint Operations").
//!
//! **Not a port.** The JS game has one ruleset: the war itself (`ngc-war`, held for a program by `ngc-sim`). This
//! crate is a native feature beside it: a mode is a small data definition (zones, spawn sets, win conditions, a score
//! table of named events) read over the same islands, pads and bases, stepped from what the war's snapshots and
//! events say, and answered back to the war only through the calls a player's own actions already use.
//!
//! Engine-free: no renderer, window or audio crate. A program draws a mode's state (the zones' progress, the spawn
//! points on the map, the score) from what this crate publishes.
//!
//! The layers: [`def`] (a mode as data, read from JSON) -> [`resolve`] (its places made coordinates from the world) ->
//! [`state`] (a match, stepped from [`intake::Intake`]s only) -> [`join`] (commands back to the war through calls
//! that exist). The built-in modes are in [`builtin`].

pub mod builtin;
pub mod def;
pub mod intake;
pub mod join;
pub mod record;
pub mod resolve;
pub mod state;

pub use def::{ModeDef, side_name};
pub use intake::{How, Intake, Man, PlayerAt};
pub use join::{Command, apply, apply_answers, apply_thread, apply_thread_answers, attach_sim, attach_thread};
pub use record::MatchRecord;
pub use state::{ModeLine, ModeState, Outcome, SpawnPoint, ZoneEvent, ZoneState};
