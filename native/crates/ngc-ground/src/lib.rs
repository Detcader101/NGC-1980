//! NGC-1980 native: the ground vehicles (trucks, jeeps, civilian cars, tanks, APCs).
//!
//! A port of the JS reference build, expression by expression (docs/ngc1980/NATIVE.md):
//! - [`wheeled`]: game/js/units/wheeled/** — the tyre model (tyre.js), the vehicle dynamics (vehiclefm.js), the
//!   vehicle tables (m151.js, m35.js, civilian.js), the driver (driver.js), damage (vehicledamage.js), ...
//! - [`armor`]: game/js/units/armor/** — the track dynamics (trackfm.js), the M60A3 and M113A2 tables, ballistics,
//!   gunnery, damage, the vehicles themselves.
//!
//! Findings, golden coverage and what is left for the renderer: docs/ngc1980/findings/native-ground.md.

pub mod armor;
pub mod lvtp7;
pub mod play;
pub mod root;
pub mod wheeled;
