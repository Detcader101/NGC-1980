//! The standings of a directory of records.
//!
//! `cargo run -j 2 -p ngc-ladder --example table -- <records dir> [--json <out.json>] [--provisional <rd>]`
//!
//! Prints the Markdown tables; with `--json`, also writes them as canonical JSON. Files that are not records are
//! listed on stderr and skipped; records the ledger refuses are listed in the tables' "Rejected records".

use ngc_ladder::glicko2::Config;
use ngc_ladder::ledger::Ledger;
use ngc_ladder::record::{canonical, load_dir};
use ngc_ladder::standings::build;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut dir = None;
    let mut json = None;
    let mut cfg = Config::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json = args.get(i + 1).map(PathBuf::from);
                i += 1;
            }
            "--provisional" => {
                cfg.provisional_rd = args.get(i + 1).and_then(|s| s.parse().ok()).expect("--provisional <rd>");
                i += 1;
            }
            a => dir = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    let Some(dir) = dir else {
        eprintln!("usage: table <records dir> [--json <out.json>] [--provisional <rd>]");
        std::process::exit(2);
    };
    let (recs, bad) = load_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for b in &bad {
        eprintln!("not a record: {}: {}", b.file, b.why);
    }
    let st = build(&Ledger::from_records(recs), cfg);
    print!("{}", st.to_markdown());
    if let Some(p) = json {
        std::fs::write(&p, canonical(&st.to_json())).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    }
}
