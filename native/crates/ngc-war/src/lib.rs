//! NGC-1980 native: the war. A port of the JS game's campaign simulation, expression by expression, against golden
//! traces (`tools/golden/war/`, `native/golden/war/`; contract `docs/ngc1980/NATIVE.md`).
//!
//! - [`zone`]: SIM MODE's ground (`sim/zone.js`): islandH with the bases, pads and the landing hards
//!   ([`landinghard`]: `units/armor/landinghard.js`). This is main.js's `terrainH`.
//! - [`techtree`]: the tech tree and the research policy; [`doctrine`], [`policy`]: SIM MODE's doctrines.
//! - [`war`]: war.js's state and own rules (economy, capture, expansion, research tick, sight, launch points);
//!   [`think`]: the RUNAWAY commander (war.js think, spawnGunship), [`redai`]: its doctrine copy;
//!   [`commanderai`]: the TASK FORCE's CPU commander; [`fleet`]: the fleet ledger.
//!   [`strike`]: SIM MODE's AI Hornet strike wing (`sim/strike.js`).
//! - [`telemetry`]: what a CPU vs CPU war records; [`damagecore`]: the component damage core.
//! - [`dice`]: `Math.random` for the war (one generator, drawn in the JS order); [`jsfmt`]: `toFixed`.

pub mod awwar;
pub mod commanderai;
pub use ngc_core::damagecore;
pub mod damagefx;
pub mod defence;
pub use ngc_core::dice;
pub mod doctrine;
pub mod fleet;
pub mod groundwar;
pub mod heliai;
pub mod islands;
pub mod jsfmt;
pub mod landinghard;
pub mod orders;
pub mod policy;
pub mod prof;
pub mod redai;
pub mod report;
pub mod rotwar;
pub mod runaway;
pub mod squad;
pub mod strike;
pub mod techtree;
pub mod telemetry;
pub mod think;
pub mod tick;
pub mod update;
pub mod war;
pub mod wingman;
pub mod zone;

pub use zone::SimZone;
