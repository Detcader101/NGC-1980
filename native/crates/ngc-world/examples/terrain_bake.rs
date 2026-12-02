//! Bakes the native terrain's fields into `crates/ngc-world/data/native-ground.bin` (compiled into ngc-world: the
//! program and ngc-sim read the same ground without eroding at load). Run after any change to the generator
//! (`ngc_world::native`, `erode`, `hydro`), and bump `native::GENERATOR` when the fields change shape or meaning.
//!
//!   cargo run --release -j 4 -p ngc-world --example terrain_bake [-- --check]
//!
//! `--check` builds the fields and compares them with the compiled-in asset instead of writing (exit 1 if stale).

use ngc_world::native::{Fields, GENERATOR};

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let t = std::time::Instant::now();
    let mut log = Vec::new();
    let f = Fields::compute(&mut log);
    for l in &log {
        println!("{l}");
    }
    let bytes = f.encode();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/data/native-ground.bin");
    println!(
        "generator {GENERATOR}: {:.1} s, {} bytes ({} raw)",
        t.elapsed().as_secs_f64(),
        bytes.len(),
        f.zone_d.len() * 4 + f.far_d.len() * 3
    );
    if check {
        let old = std::fs::read(path).unwrap_or_default();
        if old == bytes {
            println!("{path}: current");
        } else {
            println!("{path}: STALE ({} bytes on disk): run without --check to bake it", old.len());
            std::process::exit(1);
        }
    } else {
        std::fs::write(path, &bytes).expect("write the asset");
        println!("wrote {path}");
    }
}
