//! The ships as data: the meshes the JS builds for the fleet, for the program to draw (`ngc_geo::Model`, world-kit
//! builds), at parity with the JS (docs/ngc1980/findings/native-models-naval.md).
//!
//! - [`navkit`]: units/naval/navkit.js (the coloured-geometry kit, decal sheets, baking a model);
//! - [`albatross`] with [`cv41plan`]: the carrier (hull, flight deck, island, lifts, deck gear, the deck contract,
//!   the named places, the animation); [`escort`]: ships.js's Tomcat it parks on a lift;
//! - [`mounts`] with [`defence`]: the ships' weapon mounts (Phalanx, Sea Sparrow, RAM, laser);
//! - [`kraken`], [`leviathan`], [`containership`]: the RUNAWAY carrier, monitor and supply ship;
//! - [`lcm8`], [`lcac`] on [`rwkit`]: the landing craft;
//! - [`shipint`], [`shipgeo`]: the carrier's interior (plan, queries, geometry, the bridge's live parts), [`bridgegear`]:
//!   the bridge's instrument faces.
//!
//! Engine-free: the output is `ngc_geo` data (`BufferGeometry`, `Model`, `Material`, `GeoBuild`).

pub mod albatross;
pub mod bridgegear;
pub mod containership;
pub mod cv41plan;
pub mod defence;
pub mod escort;
pub mod kraken;
pub mod lcac;
pub mod lcm8;
pub mod lcm8stations;
pub mod leviathan;
pub mod mounts;
pub mod navkit;
pub mod pbrmodel;
pub mod pbrtrace;
pub mod rwkit;
pub mod shipgeo;
pub mod shipint;
pub mod warships;
