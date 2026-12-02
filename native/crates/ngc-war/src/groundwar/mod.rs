//! units/groundwar/**: the ground war: the battle maps, the seized MBTs on tracks, the host loop, casualty evacuation.

pub mod casevac;
pub mod groundsim;
#[allow(clippy::module_inception)]
pub mod groundwar;
pub mod gwmap;
pub mod infantry;
pub mod marines;
pub mod mbttrack;
pub mod onwar;
