//! The motor pool by HOME ISLAND's pad: the row where the M151A2 (slot 0), the M35A2 (1), the M60A3 (2) and the
//! M113A2 (3) stand. All four are drivable and spawned by drive.rs (the wheeled two) and tanks.rs (the tracked two);
//! this file keeps the row's place.

/// Where the row starts, from HOME ISLAND's centre (the helicopter stands at +46, +10), and its spacing (m).
pub const ROW: [f64; 2] = [70.0, -4.0];
pub const STEP: [f64; 2] = [0.0, 9.0];
