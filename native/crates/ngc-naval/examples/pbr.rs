//! The PBR Mk II against her figures (`ngc_naval::pbr`, a native unit; findings/native-dyn.md).
//!
//!   cd native && cargo run --release -j 4 -p ngc-naval --example pbr [--md]
//!
//! Sources: NAVSHIPS 0905-074-9010 (1967-68: mass, draft, engines, jets, the gates' working); the top speed and the
//! handling claims are the commonly published figures (no primary document found: marked "secondary").
#[path = "../../ngc-air/examples/validate/table.rs"]
#[allow(dead_code)]
mod table;
use ngc_naval::pbr::{PbrCtl, PbrEnv, PbrSim, fig, hydrostatics};
use table::{Row, Tol};

const DT: f64 = 1.0 / 60.0;
const LENGTH: f64 = 9.728;

pub fn river() -> PbrEnv<'static> {
    PbrEnv { water: &|_, _| 0.0, ground: &|_, _| -5.0, rho: 1000.0 }
}
pub fn run(b: &mut PbrSim, c: &PbrCtl, secs: f64) {
    let env = river();
    let mut t = 0.0;
    while t < secs {
        b.step(DT, c, &env);
        t += DT;
    }
}

pub fn rows() -> Vec<Row> {
    use Tol::*;
    let mut r = Vec::new();
    let man = "NAVSHIPS 0905-074-9010";
    // statics: what her lines displace at the drawing's 2 ft waterline against her published mass
    let (vol, _) = hydrostatics(fig::WATERLINE);
    r.push(Row::new(
        "st.disp",
        "statics",
        "displacement at the drawing's level 2 ft waterline (fresh water) against 16,400 lb + crew",
        fig::MASS,
        "kg",
        Rel(0.10),
        man,
        Some(vol * 1000.0),
    ));
    // full speed
    let mut b = PbrSim::new();
    run(&mut b, &PbrCtl::ahead(1.0), 90.0);
    let vmax = b.knots();
    let trim = b.trim;
    r.push(Row::new(
        "v.max",
        "speed",
        "top speed, both engines full, fresh water (nozzle fitted here)",
        28.5,
        "kn",
        Abs(1.5),
        "secondary (commonly published; the manual's appendix A is not in the scan)",
        Some(vmax),
    ));
    // the crash stop: both gates down at full throttle from full speed: the distance to a stop, in boat lengths
    let stop = {
        let mut b = PbrSim::new();
        run(&mut b, &PbrCtl::ahead(1.0), 90.0);
        let env = river();
        let c = PbrCtl { gate: [1.0; 2], ..PbrCtl::ahead(1.0) };
        let p0 = b.pos;
        let mut t = 0.0;
        while b.u > 0.0 && t < 60.0 {
            b.step(DT, &c, &env);
            t += DT;
        }
        ((b.pos[0] - p0[0]).hypot(b.pos[2] - p0[2])) / LENGTH
    };
    r.push(Row::new(
        "v.stop",
        "speed",
        "from full speed to a stop with both gates down: boat lengths ('a few')",
        3.0,
        "L",
        Abs(2.0),
        "secondary",
        Some(stop),
    ));
    // turning in her own length: full wheel at idle from rest, the circle's diameter
    let turn = {
        let mut b = PbrSim::new();
        let c = PbrCtl { wheel: 1.0, gate: [0.0, 1.0], ..PbrCtl::ahead(0.3) };
        run(&mut b, &c, 40.0);
        let (u, rr) = (b.u.hypot(b.v), b.r.abs());
        2.0 * u / rr.max(1e-6) / LENGTH
    };
    r.push(Row::new(
        "t.own",
        "turning",
        "turns in her own length: full wheel, port gate up, starboard gate down, 30 % throttle: the circle's diameter",
        1.0,
        "L",
        Abs(1.0),
        "secondary",
        Some(turn),
    ));
    r.push(Row::new(
        "v.trim",
        "speed",
        "running trim at top speed (a planing hull's 3-5 deg; not published for her)",
        4.0,
        "deg",
        Abs(2.0),
        "Savitsky's typical range",
        Some(trim),
    ));
    r
}

pub fn info() {
    // the resistance curve and planing onset
    let b = PbrSim::new();
    print!("info: resistance (kN) / trim (deg) by speed:");
    for kn in [5, 10, 12, 15, 20, 25, 28] {
        let (res, tau, _, pl) = b.hull(kn as f64 / 1.94384, 1000.0);
        print!(" {kn} kn {:.1}/{:.1}{}", res / 1000.0, tau, if pl { "" } else { "(disp)" });
    }
    println!();
    // one engine
    let mut b = PbrSim::new();
    let c = PbrCtl { engine: [true, false], wheel: 0.0, ..PbrCtl::ahead(1.0) };
    run(&mut b, &c, 90.0);
    println!(
        "info: one engine full, the other stopped: {:.1} kn (yawing {:.1} deg/s, wheel amidships)",
        b.knots(),
        b.r.to_degrees()
    );
    // full wheel at speed
    let mut b = PbrSim::new();
    run(&mut b, &PbrCtl::ahead(1.0), 60.0);
    let c = PbrCtl { wheel: 1.0, ..PbrCtl::ahead(1.0) };
    run(&mut b, &c, 20.0);
    println!(
        "info: full wheel at full speed: {:.1} deg/s at {:.1} kn, circle {:.0} m ({:.1} L)",
        b.r.to_degrees(),
        b.knots(),
        2.0 * b.u.hypot(b.v) / b.r.abs(),
        2.0 * b.u.hypot(b.v) / b.r.abs() / LENGTH
    );
    // time to plane
    let mut b = PbrSim::new();
    let env = river();
    let mut t = 0.0;
    while !b.planing && t < 60.0 {
        b.step(DT, &PbrCtl::ahead(1.0), &env);
        t += DT;
    }
    println!("info: from rest to planing (Cv 1), full throttle: {t:.1} s; lcg {:.2} m from the transom", b.lcg);
}

fn main() {
    let md = std::env::args().any(|a| a == "--md");
    let rows = rows();
    let n = rows.iter().filter(|r| r.pass()).count();
    if md {
        println!("#### PBR Mk II (ngc_naval::pbr): {n} / {} pass\n", rows.len());
        println!("| id | condition | published | tol | model | | source |\n|---|---|---|---|---|---|---|");
    } else {
        println!("== PBR Mk II (ngc_naval::pbr): {n} / {} pass", rows.len());
    }
    for r in &rows {
        let m = r.model.map(|x| format!("{x:.2}")).unwrap_or("-".into());
        let ok = if r.pass() { "pass" } else { "FAIL" };
        if md {
            println!("| {} | {} | {} {} | {} | {m} | {ok} | {} |", r.id, r.cond, r.publ, r.unit, r.tol.show(), r.src);
        } else {
            println!(
                "{:<9} {:<90} {:>7} {:<4} {:>5} model {:>8} {ok} [{}]",
                r.id,
                r.cond,
                r.publ,
                r.unit,
                r.tol.show(),
                m,
                r.src
            );
        }
    }
    info();
}
