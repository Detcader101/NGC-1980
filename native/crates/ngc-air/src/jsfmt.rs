//! Numbers as JS prints them into the AI pilots' and the air war's messages: `Number.prototype.toFixed` lives in
//! `ngc_core::jsutil` since the integration of this crate; this module keeps the old paths.

pub use ngc_core::jsutil::{to_fixed, to_fixed_num};
