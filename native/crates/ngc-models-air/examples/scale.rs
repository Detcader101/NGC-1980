//! Prints the goal-0 scale table (models-audit-air): `cargo run -p ngc-models-air --example scale`.
#[path = "../tests/common/scale.rs"]
mod scale;
fn main() {
    let rows = scale::rows();
    println!("{}", ngc_models_air::measure::table(&rows, 0.03));
}
