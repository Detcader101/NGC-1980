//! The flight models against the real aircraft: every row is a published figure (with its document, page or figure)
//! and what the model does when it is flown to the same condition (trimmed points found by the model itself with the
//! bench autopilots, scripted manoeuvres with a stated pilot input, small-perturbation derivatives on a held airframe).
//!
//!   cd native && cargo run --release -j 4 -p ngc-air --example validate [uh1h|fa18|f14|ah1t|all] [--md] [--rows id,id]
//!
//! Two model columns where the aircraft has a native option: "port" is the exact port of the JS (what the goldens
//! pin), "native" the model with the validated option the program should pass. The documents are listed in
//! native/tools/flightdata/SOURCES.md (fetch.mjs downloads them); findings in docs/ngc1980/findings/native-fm-audit.md.
#![allow(clippy::type_complexity)]

#[path = "../../tests/hueypilot/mod.rs"]
#[allow(unused_imports)]
mod hueypilot;

pub mod ah1t;
pub mod jets;
pub mod uh1h;

mod table;
pub use table::{Model, Row, Tol};

fn fmt_v(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => {
            let a = x.abs();
            if a >= 100.0 {
                format!("{x:.0}")
            } else if a >= 10.0 {
                format!("{x:.1}")
            } else if a >= 1.0 {
                format!("{x:.2}")
            } else {
                format!("{x:.3}")
            }
        }
        Some(_) => "NaN".into(),
        None => "-".into(),
    }
}
fn diff(r: &Row, m: Option<f64>) -> String {
    match m {
        Some(x) if x.is_finite() => {
            let d = x - r.publ;
            if let Tol::Rel(_) = r.tol {
                format!("{:+.1}%", d / r.publ.abs().max(1e-12) * 100.0)
            } else {
                format!("{d:+.2}")
            }
        }
        _ => "-".into(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let md = args.iter().any(|a| a == "--md");
    let only: Option<Vec<String>> = args
        .iter()
        .position(|a| a == "--rows")
        .and_then(|i| args.get(i + 1))
        .map(|s| s.split(',').map(String::from).collect());
    let which: Vec<&str> = {
        let named: Vec<&str> = args
            .iter()
            .enumerate()
            .filter(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--rows"))
            .map(|(_, s)| s.as_str())
            .collect();
        if named.is_empty() || named.contains(&"all") { vec!["uh1h", "fa18", "f14"] } else { named }
    };
    if args.first().is_some_and(|a| a == "ah1t-curve") {
        ah1t::curve(&args[1..]);
        return;
    }
    if args.first().is_some_and(|a| a == "ah1t-dbg") {
        ah1t::debug(&args[1..]);
        return;
    }
    if args.iter().any(|a| a == "--cost") {
        cost();
        return;
    }
    for ac in which {
        let t0 = std::time::Instant::now();
        if ac == "ah1t" {
            let rows = ah1t::rows();
            let secs = t0.elapsed().as_secs_f64();
            report("AH-1T (ngc_air::ah1t, a native unit: one model)", &rows, &rows, md, only.as_deref());
            println!("({} rows flown in {secs:.1} s)\n", rows.len());
            continue;
        }
        let (title, port, native) = match ac {
            "uh1h" => ("UH-1H (ngc_air::huey)", uh1h::rows(Model::Port), uh1h::rows(Model::Native)),
            "fa18" => (
                "F/A-18A (ngc_air::jet on the airframe)",
                jets::rows(Model::Port, jets::Ac::Hornet),
                jets::rows(Model::Native, jets::Ac::Hornet),
            ),
            "f14" => (
                "F-14A (ngc_air::tomcat on the airframe)",
                jets::rows(Model::Port, jets::Ac::Tomcat),
                jets::rows(Model::Native, jets::Ac::Tomcat),
            ),
            other => {
                eprintln!("unknown aircraft {other} (uh1h, fa18, f14, ah1t, all)");
                std::process::exit(2);
            }
        };
        let secs = t0.elapsed().as_secs_f64();
        report(title, &port, &native, md, only.as_deref());
        println!("({} rows flown twice in {secs:.1} s)\n", port.len());
    }
}

fn report(title: &str, port: &[Row], native: &[Row], md: bool, only: Option<&[String]>) {
    let keep = |r: &Row| only.is_none_or(|o| o.iter().any(|x| x == r.id));
    let has_native = port.iter().zip(native).any(|(a, b)| a.model.map(f64::to_bits) != b.model.map(f64::to_bits));
    let np = port.iter().filter(|r| keep(r) && r.pass()).count();
    let nn = native.iter().filter(|r| keep(r) && r.pass()).count();
    let n = port.iter().filter(|r| keep(r)).count();
    if md {
        println!(
            "#### {title}: port {np} / {n} pass{}\n",
            if has_native { format!(", native {nn} / {n}") } else { String::new() }
        );
        print!("| id | condition | published | tol | port | diff | |");
        if has_native {
            print!(" native | diff | |");
        }
        println!(" source |");
        print!("|---|---|---|---|---|---|---|");
        if has_native {
            print!("---|---|---|");
        }
        println!("---|");
    } else {
        println!(
            "== {title}: port {np} / {n} pass{}",
            if has_native { format!(", native {nn} / {n}") } else { String::new() }
        );
    }
    let mut group = "";
    for (r, q) in port.iter().zip(native) {
        if !keep(r) {
            continue;
        }
        if !md && r.group != group {
            group = r.group;
            println!("-- {group}");
        }
        let ok = |p: bool| if p { "pass" } else { "FAIL" };
        if md {
            print!(
                "| {} | {} | {} {} | {} | {} | {} | {} |",
                r.id,
                r.cond,
                fmt_v(Some(r.publ)),
                r.unit,
                r.tol.show(),
                fmt_v(r.model),
                diff(r, r.model),
                ok(r.pass())
            );
            if has_native {
                print!(" {} | {} | {} |", fmt_v(q.model), diff(q, q.model), ok(q.pass()));
            }
            println!(" {} |", r.src);
        } else {
            print!(
                "{:<14} {:<58} {:>8} {:<6} {:>7}  port {:>8} {:>8} {}",
                r.id,
                r.cond,
                fmt_v(Some(r.publ)),
                r.unit,
                r.tol.show(),
                fmt_v(r.model),
                diff(r, r.model),
                ok(r.pass())
            );
            if has_native {
                print!("  native {:>8} {:>8} {}", fmt_v(q.model), diff(q, q.model), ok(q.pass()));
            }
            println!("  [{}]", r.src);
        }
    }
    if md {
        println!();
    }
}

/// `--cost`: the time of one 1/60 s flight-model step (four 1/240 s substeps) in release, port and native.
fn cost() {
    use ngc_air::airframe::{AfTune, Ctl, Env};
    use ngc_air::huey::{Air, HueySim, Tune};
    use ngc_core::three::Vector3;
    let n = 20000;
    for native in [false, true] {
        let mut h = HueySim::new(9.81);
        h.reset(Vector3::new(0.0, 300.0, 0.0), 0.0, false, 1.0);
        if native {
            h.tune = Tune::native(Air::isa(1000.0, 15.0));
        }
        let c = hueypilot::ctl0();
        let env = hueypilot::sea();
        let t0 = std::time::Instant::now();
        for _ in 0..n {
            h.step(1.0 / 60.0, &c, &env);
            h.pos = Vector3::new(0.0, 300.0, 0.0);
        }
        println!(
            "UH-1H {}: {:.2} us / step",
            if native { "native" } else { "port" },
            t0.elapsed().as_secs_f64() * 1e6 / n as f64
        );
    }
    for (name, tom) in [("F/A-18A", false), ("F-14A", true)] {
        for native in [false, true] {
            let mut a = if tom {
                ngc_air::tomcat::create_tomcat_sim(9.0, None, None)
            } else {
                ngc_air::jet::create_jet_sim(9.0)
            };
            if native {
                a.tune = AfTune::native();
            }
            a.reset(0.0, 0.0, 0.0, 0.0, true, true, 150.0, 3000.0);
            let env =
                Env { ground_y: &|_, _| -2000.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods: None };
            let c = Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![0.6, 0.6], brake_l: 0.0, brake_r: 0.0 };
            let (p0, v0) = (a.pos, a.vel);
            let t0 = std::time::Instant::now();
            for _ in 0..n {
                a.step(1.0 / 60.0, &c, &env);
                a.pos = p0;
                a.vel = v0;
            }
            println!(
                "{name} {}: {:.2} us / step",
                if native { "native" } else { "port" },
                t0.elapsed().as_secs_f64() * 1e6 / n as f64
            );
        }
    }
}
