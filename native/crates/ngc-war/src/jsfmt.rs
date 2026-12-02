//! JS number formatting the war's records depend on: `Number.prototype.toFixed` lives in `ngc_core::jsutil` since the
//! integration of this crate; this module keeps the old paths.

pub use ngc_core::jsutil::{to_fixed, to_fixed_num};
