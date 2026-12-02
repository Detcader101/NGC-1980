//! The JS runtime behaviours the world code depends on (V8's sort order, how a number prints, reading past the end
//! of an array) live in ngc-core since the integration of this crate; this module keeps the old paths.

pub(crate) use ngc_core::jsutil::{at_or_nan, js_num_str, v8_sort};
