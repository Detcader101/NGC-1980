//! The arena: a match of the simulation played from text (`docs/ngc1980/ARENA.md`; brief
//! `docs/ngc1980/native-briefs/arena1.md`).
//!
//! **Not a port.** The JS game has one player in one process and draws what he sees. This crate is a native feature
//! beside the simulation: a session stepped on a fixed tick from each seat's controls, a perception filter that
//! answers "what can this seat see, hear and read now", a feed that gives that answer as YAML (and JSON) frames, and
//! an intake for actions, so that an AI agent and a person can play the same match with the same information and the
//! same controls.
//!
//! Engine-free: no renderer, window or audio crate, and no network beyond what its examples open on localhost.

pub mod action;
pub mod feed;
pub mod harness;
pub mod perception;
pub mod pilot;
// policy1: the house pilot as a small trained network (begin)
pub mod policy;
// policy1 (end)
pub mod session;
pub mod watch;
pub mod wire;
pub mod world;
pub mod yaml;

pub use action::{Action, Press};
pub use feed::{Feed, Snapshot, snapshot};
pub use perception::{Perceiver, PerceptionRules};
pub use session::{EventDef, Outcome, Record, Session, SessionConfig, TICK_HZ};
pub use watch::{Watch, WatchConfig};
