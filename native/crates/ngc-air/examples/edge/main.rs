//! The behaviour harness (heli-edge1; docs/ngc1980/QUALITY.md part 6, findings/native-heli-edge.md): edge cases as
//! data, flown headless on the exact port and on each native option at 60, 144 and 360 frames a second, one table.
//!
//!     cargo run --release -p ngc-air --example edge                       # every craft, every case
//!     cargo run --release -p ngc-air --example edge -- uh1h --md          # one craft, as markdown
//!     cargo run --release -p ngc-air --example edge -- uh1h --only slip,auto --trace /tmp/x   # some cases; CSV traces
//!
//! A craft: a module with `cases()` and `run(case, option, rate) -> form::Trace` (see form.rs's header).
#[path = "../../tests/hueypilot/mod.rs"]
mod hueypilot;

#[allow(dead_code)] // the form is a library each craft uses part of
mod form;
mod uh1h;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let md = args.iter().any(|a| a == "--md");
    let val = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let only: Option<Vec<String>> = val("--only").map(|s| s.split(',').map(String::from).collect());
    let trace_dir = val("--trace");
    let crafts: Vec<&str> =
        args.iter().filter(|a| !a.starts_with("--")).map(|s| s.as_str()).filter(|s| *s == "uh1h").collect();
    let all = crafts.is_empty();
    let t0 = std::time::Instant::now();
    let mut keep = |case: &str, opt: &str, rate: f64, tr: &form::Trace| {
        if let Some(d) = &trace_dir {
            let _ = std::fs::create_dir_all(d);
            let name = format!("{d}/{case}.{}.{rate:.0}.csv", opt.replace('+', "p"));
            let _ = std::fs::write(name, tr.csv());
        }
    };
    if all || crafts.contains(&"uh1h") {
        let cases = uh1h::cases();
        let rows = form::fly(&cases, only.as_deref(), uh1h::run, &mut keep);
        print!("{}", form::table("UH-1H (ngc_air::huey + heli::assist)", &rows, md));
    }
    eprintln!("({:.1} s)", t0.elapsed().as_secs_f64());
}
