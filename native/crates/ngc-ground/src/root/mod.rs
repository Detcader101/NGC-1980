//! The root files the vehicles hang on: game/js/damage.js (the helicopter's component damage), game/js/platform.js
//! (platform-relative motion on ship decks) and game/js/ground.js (the on-foot / vehicle ground host).
//! game/js/vehicle.js (createVehicleCraft: the craft glue around a vehicle's model, camera and HUD) is the program's
//! port: see findings/native-ground.md.

pub mod damage;
pub mod ground;
pub mod platform;
