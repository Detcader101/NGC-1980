//! The house pilot as a small trained network (policy1): data for imitation, flights, the grid, the trial in the
//! simulator, the decision time. Findings: `docs/ngc1980/findings/native-arena-policy.md`; training code:
//! `native/tools/arena-policy/`.
//!
//! ```text
//! W=tools/arena-policy/weights/e0-pilot.ngcpol
//! cargo run --release -j 4 -p ngc-arena --example policy -- fly $W 0 30 0          # one flight (seed rate delay)
//! cargo run --release -j 4 -p ngc-arena --example policy -- grid $W                # the responsiveness grid
//! cargo run --release -j 4 -p ngc-arena --example policy -- grid teacher           # the scripted pilot's grid
//! cargo run --release -j 4 -p ngc-arena --example policy -- held $W                # starts never trained on
//! cargo run --release -j 4 -p ngc-arena --example policy -- time $W                # decision time and size
//! cargo run --release -j 4 -p ngc-arena --example policy -- routes                 # the starts, flown by the teacher
//! cargo run --release -j 4 -p ngc-arena --example policy -- gen OUT.bin --flights N [--learner W --beta B] [--noise S]
//! cargo run --release -j 4 -p ngc-arena --example policy -- es $W OUT --gens G [--pop P --eps E --sigma S --lr A]
//! ```
//! Every command takes `--threads N` (default 12).

use ngc_arena::action::{Action, Press};
use ngc_arena::pilot::Pilot;
use ngc_arena::policy::{Encoder, Flight, Mlp, N_ACT, N_OBS, PolicyPilot, action_text, clamp_out, fly};
use ngc_arena::session::{EventDef, SessionConfig};
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The starts: (start island, destination choice). The grid's five are island 0 with seeds 0..4.
/// Routes: (start island, the number of destinations E0's rule gives it, the destinations (`seed % count`) the scripted
/// pilot delivers at 30 a second: `routes`). The others fly through high ground at its height law and are left out.
/// Trained on: the islands not held out, seeds >= 100 (half the flights from island 0). Held out: islands 4, 7, 10,
/// 13 and 16 (never flown in training), and the dice of seeds 0..99 (the grid's seeds 0..4).
const ROUTES: &[(usize, u32, &[u32])] = &[
    (0, 5, &[0, 1, 2, 3, 4]),
    (1, 5, &[2]),
    (2, 4, &[1, 2, 3]),
    (3, 7, &[0, 1, 2, 3, 4, 5]),
    (4, 8, &[0, 1, 2, 4, 6, 7]),
    (5, 5, &[0, 1, 2, 3, 4]),
    (6, 5, &[1, 2, 4]),
    (7, 6, &[0, 1, 2, 3, 4, 5]),
    (8, 6, &[0, 1, 2, 3, 4, 5]),
    (9, 8, &[0, 1, 2, 3, 4, 5, 6, 7]),
    (10, 8, &[0, 1, 2, 3, 4, 5, 6, 7]),
    (11, 8, &[0, 1, 2, 3, 4, 5, 7]),
    (12, 8, &[0, 1, 2, 3, 4, 7]),
    (13, 5, &[0, 1, 4]),
    (14, 5, &[0, 1, 3, 4]),
    (15, 7, &[0, 2, 5]),
    (16, 5, &[0, 1, 2, 3, 4]),
];
const HELD_ISLANDS: &[usize] = &[4, 7, 10, 13, 16];

/// A training start: (island, seed >= 100) on a route the teacher flies.
fn train_start(rng: &mut Rng) -> (usize, u32) {
    let r = if rng.uni() < 0.5 {
        ROUTES[0]
    } else {
        loop {
            let r = rng.pick(ROUTES);
            if r.0 != 0 && !HELD_ISLANDS.contains(&r.0) {
                break r;
            }
        }
    };
    let k = 100 + (rng.next() % 10_000) as u32 * r.1;
    (r.0, k - k % r.1 + r.1 + rng.pick(r.2))
}
const RATES: &[f64] = &[360.0, 120.0, 60.0, 30.0, 10.0, 5.0, 4.0, 3.0, 2.0, 1.0];
const DELAYS: &[f64] = &[0.0, 100.0, 200.0, 400.0, 800.0, 1500.0];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn uni(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn gauss(&mut self) -> f64 {
        let u = self.uni().max(1e-12);
        let v = self.uni();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
    fn pick<T: Copy>(&mut self, l: &[T]) -> T {
        l[(self.next() % l.len() as u64) as usize]
    }
}

fn cfg(island: usize, seed: u32) -> SessionConfig {
    let mut c = SessionConfig::e0(seed);
    c.event = EventDef { start_island: island, ..EventDef::e0() };
    c
}

/// Does this island have destinations under E0's rule (1.0..2.2 km)?
fn has_route(island: usize) -> bool {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let ok = std::panic::catch_unwind(|| ngc_arena::session::Session::new(cfg(island, 0))).is_ok();
    std::panic::set_hook(prev);
    ok
}

fn par<T: Send>(n: usize, threads: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<T>>> = Mutex::new((0..n).map(|_| None).collect());
    std::thread::scope(|sc| {
        for _ in 0..threads.min(n).max(1) {
            sc.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= n {
                        break;
                    }
                    let r = job(i);
                    out.lock().unwrap()[i] = Some(r);
                }
            });
        }
    });
    out.into_inner().unwrap().into_iter().map(Option::unwrap).collect()
}

/// A pilot by name: `teacher` is the scripted pilot, anything else a weights file.
#[derive(Clone)]
enum Who {
    Teacher,
    Net(Mlp),
}

fn who(a: &str) -> Who {
    if a == "teacher" { Who::Teacher } else { Who::Net(Mlp::load(a).unwrap_or_else(|e| panic!("{e}"))) }
}

fn fly_who(w: &Who, c: SessionConfig, rate: f64, delay: f64) -> Flight {
    fly_traced(w, c, rate, delay, false)
}

/// `trace`: a line a second to stderr from the session (where she really is: for the reader of the trace only).
fn fly_traced(w: &Who, c: SessionConfig, rate: f64, delay: f64, trace: bool) -> Flight {
    let mut tick = |s: &mut ngc_arena::session::Session| {
        if trace && s.tick.is_multiple_of(360) {
            let h = &s.game.h;
            let d = (h.pos.x - s.dest.x).hypot(h.pos.z - s.dest.z);
            eprintln!(
                "t {:5.1} agl {:5.1} gs {:4.1} vy {:5.2} dest {:6.1} ctl {:?}",
                s.t(),
                h.agl,
                h.vel.x.hypot(h.vel.z),
                h.vel.y,
                d,
                s.ctl,
            );
        }
    };
    match w {
        Who::Teacher => {
            let mut p = Pilot::new();
            fly(c, rate, delay, &mut |t| p.decide(t), &mut tick)
        }
        Who::Net(m) => {
            let mut p = PolicyPilot::new(m.clone());
            fly(c, rate, delay, &mut |t| p.decide(t), &mut tick)
        }
    }
}

/// The scripted pilot's action as the network's numbers (its labels).
fn teacher_numbers(text: &str, prev: &[f32; N_ACT]) -> [f32; N_ACT] {
    let mut y = *prev;
    y[6] = 0.0;
    if let Ok(a) = Action::parse(text) {
        if let Some(c) = a.cyclic {
            y[0] = c[0] as f32;
            y[1] = c[1] as f32;
        }
        if let Some(c) = a.collective {
            y[2] = c as f32;
        }
        if let Some(p) = a.pedal {
            y[3] = p as f32;
        }
        if let Some(h) = a.head_yaw {
            y[4] = (h / 150.0) as f32;
        }
        if let Some(h) = a.head_pitch {
            y[5] = (h / 90.0) as f32;
        }
        if a.press.contains(&Press::SasOn) {
            y[6] = 1.0;
        }
    }
    y
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let num = |f: &str, d: f64| val(f).and_then(|v| v.parse().ok()).unwrap_or(d);
    let threads = num("--threads", 12.0) as usize;
    let cmd = a.first().map(String::as_str).unwrap_or("");
    match cmd {
        "routes" => {
            for isl in 0..ngc_world::sites::ISLANDS.len() {
                if !has_route(isl) {
                    println!("island {isl:2} {}: no destination 1.0..2.2 km", ngc_world::sites::ISLANDS[isl].name);
                    continue;
                }
                let mut dests: Vec<(u32, String)> = Vec::new();
                for seed in 0..8u32 {
                    let s = ngc_arena::session::Session::new(cfg(isl, seed));
                    if dests.iter().any(|d| d.1 == s.dest.name) {
                        break;
                    }
                    dests.push((seed, s.dest.name.to_string()));
                }
                let r = par(dests.len(), threads, |i| fly_who(&Who::Teacher, cfg(isl, dests[i].0), 30.0, 0.0));
                let w: Vec<String> =
                    dests.iter().zip(&r).map(|(d, f)| format!("{} {} {:.0}", d.1, f.word(), f.score)).collect();
                println!("island {isl:2} {}: {}", ngc_world::sites::ISLANDS[isl].name, w.join("; "));
            }
        }
        "fly" => {
            let w = who(&a[1]);
            let seed: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
            let rate = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(30.0);
            let delay = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let isl = num("--start", 0.0) as usize;
            let f = fly_traced(&w, cfg(isl, seed), rate, delay, a.iter().any(|x| x == "--trace"));
            println!(
                "start {isl} seed {seed} rate {rate} delay {delay}: {} score {:.0} t {:.1} breaks {} decisions {} decide {:.1} us digest {:016x}",
                f.word(),
                f.score,
                f.t,
                f.limit_breaks,
                f.decisions,
                f.decide_s / f.decisions as f64 * 1e6,
                f.digest
            );
        }
        "grid" | "held" => {
            let w = who(&a[1]);
            let starts = num("--starts", 5.0) as u32;
            let rates: Vec<f64> =
                val("--rates").map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or(RATES.to_vec());
            let delays: Vec<f64> = val("--delays")
                .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
                .unwrap_or(DELAYS.to_vec());
            // grid: island 0, seeds 0..starts; held: each held-out island's first destination, seed 0..starts
            let runs: Vec<(usize, u32)> = if cmd == "grid" {
                (0..starts).map(|s| (0, s)).collect()
            } else {
                // each held-out island's delivered routes, the dice of seeds 0..99
                ROUTES
                    .iter()
                    .filter(|r| HELD_ISLANDS.contains(&r.0))
                    .flat_map(|r| r.2.iter().map(move |&d| (r.0, d)))
                    .collect()
            };
            let cells: Vec<(f64, f64, usize)> =
                rates.iter().flat_map(|&r| delays.iter().flat_map(move |&d| (0..1).map(move |_| (r, d, 0)))).collect();
            let n = cells.len() * runs.len();
            let t0 = Instant::now();
            let res = par(n, threads, |k| {
                let (r, d, _) = cells[k / runs.len()];
                let (isl, s) = runs[k % runs.len()];
                fly_who(&w, cfg(isl, s), r, d)
            });
            println!(
                "| rate /s | delay ms | delivered | score (mean) | time s (mean of delivered) | limit breaks (sum) | outcomes |"
            );
            println!("|---|---|---|---|---|---|---|");
            let mut dec = (0.0, 0u64, 0.0);
            for (ci, &(r, d, _)) in cells.iter().enumerate() {
                let fs = &res[ci * runs.len()..(ci + 1) * runs.len()];
                let ok = fs.iter().filter(|f| f.delivered()).count();
                let score = fs.iter().map(|f| f.score).sum::<f64>() / fs.len() as f64;
                let tdel: Vec<f64> = fs.iter().filter(|f| f.delivered()).map(|f| f.t).collect();
                let br: u32 = fs.iter().map(|f| f.limit_breaks).sum();
                for f in fs {
                    dec.0 += f.decide_s;
                    dec.1 += f.decisions;
                    dec.2 += f.t;
                }
                println!(
                    "| {r} | {d} | {ok}/{} | {score:.0} | {} | {br} | {} |",
                    fs.len(),
                    if tdel.is_empty() {
                        "-".into()
                    } else {
                        format!("{:.0}", tdel.iter().sum::<f64>() / tdel.len() as f64)
                    },
                    fs.iter().map(|f| f.word()).collect::<Vec<_>>().join(", ")
                );
            }
            if cmd == "held" {
                println!("\nheld-out starts (island, seed): {runs:?}");
            }
            println!(
                "\n{n} flights, {:.0} simulated s in {:.0} s of wall time ({threads} threads); decisions {}, {:.1} us each (parse, fold, encode, decide, write)",
                dec.2,
                t0.elapsed().as_secs_f64(),
                dec.1,
                dec.0 / dec.1 as f64 * 1e6
            );
        }
        "time" => {
            let m = Mlp::load(&a[1]).unwrap();
            let bytes = std::fs::metadata(&a[1]).map(|x| x.len()).unwrap_or(0);
            println!(
                "weights {} ({} with the normalisation), dims {:?}, file {} bytes",
                m.weights(),
                m.weights() + 2 * N_OBS,
                m.dims,
                bytes
            );
            for h in &m.header {
                println!("  {h}");
            }
            // the forward pass alone
            let x = [0.1f32; N_OBS];
            let mut y = [0.0f32; N_ACT];
            let n = 200_000;
            let t0 = Instant::now();
            for i in 0..n {
                let mut xx = x;
                xx[i % N_OBS] = i as f32 * 1e-6;
                m.forward(std::hint::black_box(&xx), &mut y);
                std::hint::black_box(&y);
            }
            println!("forward pass: {:.2} us", t0.elapsed().as_secs_f64() / n as f64 * 1e6);
            // the whole decision at 360 a second, every frame (seed 0, no delay), timed per decision
            let mut p = PolicyPilot::new(m.clone());
            let mut ts: Vec<f64> = Vec::new();
            let f = fly(
                cfg(0, 0),
                360.0,
                0.0,
                &mut |t| {
                    let t0 = Instant::now();
                    let r = p.decide(t);
                    ts.push(t0.elapsed().as_secs_f64() * 1e6);
                    r
                },
                &mut |_| {},
            );
            ts.sort_by(f64::total_cmp);
            let q = |p: f64| ts[((ts.len() - 1) as f64 * p) as usize];
            println!(
                "a whole decision at 360 a second (seed 0: {}; {} decisions): median {:.1} us, p99 {:.1} us, max {:.1} us; budget a frame 2778 us",
                f.word(),
                ts.len(),
                q(0.5),
                q(0.99),
                q(1.0)
            );
            let mut tp = Pilot::new();
            let mut tt: Vec<f64> = Vec::new();
            fly(
                cfg(0, 0),
                360.0,
                0.0,
                &mut |t| {
                    let t0 = Instant::now();
                    let r = tp.decide(t);
                    tt.push(t0.elapsed().as_secs_f64() * 1e6);
                    r
                },
                &mut |_| {},
            );
            tt.sort_by(f64::total_cmp);
            println!(
                "the scripted pilot, the same: median {:.1} us, p99 {:.1} us",
                tt[tt.len() / 2],
                tt[(tt.len() - 1) * 99 / 100]
            );
        }
        "client" => client(&a),
        "results" => results(&a),
        "gen" => gen_data(&a, threads),
        "es" => es(&a, threads),
        _ => eprintln!("commands: routes, fly, grid, held, time, gen, es (see the file's head)"),
    }
}

/// Data for imitation: the scripted pilot flies (or, with `--learner W --beta B`, the learner flies a share `B` of
/// the time and the teacher only says what it would do), the sent action is disturbed (`--noise S`: a slow random
/// walk on every axis, its size drawn per flight from 0 to S), and gusts push the airframe (training only). Each
/// decision is one row: the learner's input (an [`Encoder`] reading the same text), the teacher's answer, and the
/// flight's number and rate. Rows at high rates are thinned (each kept with probability min(1, 10 / rate)).
fn gen_data(a: &[String], threads: usize) {
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let num = |f: &str, d: f64| val(f).and_then(|v| v.parse().ok()).unwrap_or(d);
    let out = a[1].clone();
    let flights = num("--flights", 100.0) as usize;
    let noise = num("--noise", 0.15);
    let beta = num("--beta", 0.0);
    let base = num("--seed0", 1.0) as u64;
    let learner = val("--learner").map(|p| Mlp::load(&p).unwrap());
    // the rates drawn from (`--rates a,b,c`; the default weights 30 and 10 twice)
    let rates: Vec<f64> = val("--rates")
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or(vec![360.0, 120.0, 60.0, 30.0, 30.0, 10.0, 10.0, 5.0, 4.0, 3.0, 2.0]);
    let w = Mutex::new(std::io::BufWriter::new(std::fs::File::create(&out).unwrap()));
    let rows = AtomicUsize::new(0);
    let t0 = Instant::now();
    let res = par(flights, threads, |k| {
        let mut rng = Rng(base * 1_000_003 + k as u64);
        let (isl, seed) = train_start(&mut rng);
        let rate: f64 = rng.pick(&rates);
        let delay = rng.pick(&[0.0, 0.0, 100.0, 200.0, 300.0, 400.0]);
        let sig = if rng.uni() < 0.2 { 0.0 } else { noise * rng.uni() };
        let gusts = rng.uni() < 0.5;
        let learner_flies = learner.is_some() && rng.uni() < beta;
        let mut teacher = Pilot::new();
        let mut enc = Encoder::new();
        let mut net = learner.clone().map(PolicyPilot::new);
        let mut buf: Vec<f32> = Vec::new();
        let mut ou = [0.0f64; 6];
        let mut last = [0.0f32; N_ACT];
        let keep = (10.0 / rate).min(1.0);
        let mut rng2 = Rng(rng.next());
        let mut rng3 = Rng(rng.next());
        let dt = 1.0 / rate;
        let f = fly(
            cfg(isl, seed),
            rate,
            delay,
            &mut |text| {
                let tt = teacher.decide(text);
                let y = teacher_numbers(&tt, &last);
                last = y;
                // the learner's input from the same text
                if !enc.read(text) {
                    return tt;
                }
                let Some((seq, x)) = enc.encode() else { return tt };
                let mut sent = if learner_flies {
                    let n = net.as_mut().unwrap();
                    let _ = n.decide(text);
                    n.last_out
                } else {
                    y
                };
                for i in 0..6 {
                    ou[i] += -ou[i] * dt + sig * (2.0 * dt).sqrt() * rng2.gauss();
                    sent[i] += ou[i] as f32 * if i == 2 { 0.3 } else { 1.0 };
                }
                let sent = clamp_out(&sent);
                if rng2.uni() < keep {
                    buf.extend_from_slice(&x);
                    buf.extend_from_slice(&y);
                    buf.push(k as f32);
                    buf.push(rate as f32);
                }
                action_text(seq, &sent)
            },
            &mut |s| {
                // a gust now and then once she is flying (about one every 8 s)
                if gusts && s.game.h.agl > 8.0 && rng3.uni() < 1.0 / (8.0 * 360.0) {
                    s.game.h.vel.x += 2.0 * rng3.gauss();
                    s.game.h.vel.z += 2.0 * rng3.gauss();
                    s.game.h.vel.y += 0.7 * rng3.gauss();
                }
            },
        );
        let n = buf.len() / (N_OBS + N_ACT + 2);
        rows.fetch_add(n, Ordering::SeqCst);
        let bytes: Vec<u8> = buf.iter().flat_map(|v| v.to_le_bytes()).collect();
        w.lock().unwrap().write_all(&bytes).unwrap();
        (isl, rate, delay, sig, learner_flies, f.word(), f.score)
    });
    w.lock().unwrap().flush().unwrap();
    let ok = res.iter().filter(|r| r.5 == "delivered").count();
    let lf: Vec<_> = res.iter().filter(|r| r.4).collect();
    println!(
        "{flights} flights ({} flown by the learner, {} of those delivered), {ok} delivered; {} rows of {} numbers to {out} in {:.0} s",
        lf.len(),
        lf.iter().filter(|r| r.5 == "delivered").count(),
        rows.load(Ordering::SeqCst),
        N_OBS + N_ACT + 2,
        t0.elapsed().as_secs_f64()
    );
}

/// The trial in the simulator: evolution strategies (antithetic pairs, ranks) on every weight, the fitness the
/// event's own score over a batch of training starts at random rates and delays (the same batch for a generation's
/// whole population).
fn es(a: &[String], threads: usize) {
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let num = |f: &str, d: f64| val(f).and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut m = Mlp::load(&a[1]).unwrap();
    let out = a[2].clone();
    let gens = num("--gens", 20.0) as usize;
    let pairs = (num("--pop", 24.0) as usize / 2).max(1);
    let eps = num("--eps", 6.0) as usize;
    let sigma = num("--sigma", 0.01) as f32;
    let lr = num("--lr", 0.005) as f32;
    let base = num("--seed0", 7.0) as u64;
    let limit = num("--limit", 300.0);
    let np = m.params.len();
    let log = val("--log").unwrap_or(format!("{out}.log"));
    let mut lf = std::fs::File::create(&log).unwrap();
    let mut best = f64::NEG_INFINITY;
    for g in 0..gens {
        let t0 = Instant::now();
        let mut rng = Rng(base * 7919 + g as u64);
        let batch: Vec<(usize, u32, f64, f64)> = (0..eps)
            .map(|_| {
                let (isl, seed) = train_start(&mut rng);
                (isl, seed, rng.pick(&[60.0, 30.0, 10.0, 5.0, 4.0, 3.0, 2.0]), rng.pick(&[0.0, 100.0, 200.0, 400.0]))
            })
            .collect();
        let noises: Vec<Vec<f32>> = (0..pairs)
            .map(|_| {
                let mut r = Rng(rng.next());
                (0..np).map(|_| r.gauss() as f32).collect()
            })
            .collect();
        // member 0: the current weights; then +e, -e for each pair
        let members = 1 + 2 * pairs;
        let fit = par(members * eps, threads, |k| {
            let (mi, ei) = (k / eps, k % eps);
            let mut mm = m.clone();
            if mi > 0 {
                let (pi, sgn) = ((mi - 1) / 2, if (mi - 1) % 2 == 0 { 1.0 } else { -1.0 });
                for (p, e) in mm.params.iter_mut().zip(&noises[pi]) {
                    *p += sgn * sigma * e;
                }
            }
            let (isl, s, r, d) = batch[ei];
            let mut c = cfg(isl, s);
            // a shorter time limit in the trial (the teacher lands in 130 to 250 s): a hovering member costs less
            c.event.limit_s = limit;
            let f = fly_who(&Who::Net(mm), c, r, d);
            (f.score, f.delivered())
        });
        let score = |mi: usize| fit[mi * eps..(mi + 1) * eps].iter().map(|x| x.0).sum::<f64>() / eps as f64;
        let del = |mi: usize| fit[mi * eps..(mi + 1) * eps].iter().filter(|x| x.1).count();
        let cur = score(0);
        // ranks of the 2 x pairs members, centred
        let mut idx: Vec<usize> = (1..members).collect();
        idx.sort_by(|&x, &y| score(x).total_cmp(&score(y)));
        let mut rank = vec![0.0f32; members];
        for (r, &i) in idx.iter().enumerate() {
            rank[i] = r as f32 / (members - 2).max(1) as f32 - 0.5;
        }
        let mut grad = vec![0.0f32; np];
        for pi in 0..pairs {
            let w = rank[1 + 2 * pi] - rank[2 + 2 * pi];
            for (gv, e) in grad.iter_mut().zip(&noises[pi]) {
                *gv += w * e;
            }
        }
        for (p, gv) in m.params.iter_mut().zip(&grad) {
            *p += lr / (pairs as f32 * sigma) * gv;
        }
        let mean_pop = (1..members).map(score).sum::<f64>() / (members - 1) as f64;
        let line = format!(
            "gen {g} current {cur:.0} ({}/{eps} delivered) population mean {mean_pop:.0} best member {:.0} ({:.0} s)",
            del(0),
            score(*idx.last().unwrap()),
            t0.elapsed().as_secs_f64()
        );
        println!("{line}");
        writeln!(lf, "{line}").unwrap();
        if cur > best {
            best = cur;
        }
        std::fs::write(&out, m.to_bytes(&[format!("es generations {}", g + 1)])).unwrap();
    }
}

/// The trained pilot through the socket (`serve`'s protocol; the scripted pilot's `client` example, the same loop):
/// `client W --port P [--rate R]`. It folds every frame already waiting and answers the newest.
fn client(a: &[String]) {
    use ngc_arena::wire::{doc_buffered, med_p99, read_doc, stamp_of, wall_us, write_doc};
    use ngc_arena::yaml::{Node, parse};
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let port: u16 = val("--port").and_then(|v| v.parse().ok()).expect("--port");
    let rate: f64 = val("--rate").and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let mut pilot = PolicyPilot::new(Mlp::load(&a[1]).unwrap());
    let stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.set_nodelay(true).ok();
    let mut w = stream.try_clone().unwrap();
    let mut r = std::io::BufReader::new(stream);
    let brief = read_doc(&mut r).unwrap().expect("brief");
    let b = parse(&brief).expect("brief yaml");
    println!("brief: {}", b.get("goal").and_then(Node::as_str).unwrap_or("?"));
    write_doc(&mut w, &format!("rate_hz: {rate}\n"), None).unwrap();
    let (mut read_ms, mut dec_us) = (Vec::new(), Vec::new());
    let (mut frames, mut end) = (0u64, String::new());
    let t0 = wall_us();
    'run: loop {
        let mut ok;
        loop {
            let Ok(Some(doc)) = read_doc(&mut r) else { break 'run };
            if let Some(st) = stamp_of(&doc) {
                read_ms.push(wall_us().saturating_sub(st) as f64 / 1000.0);
            }
            frames += 1;
            ok = pilot.read(&doc);
            if let Some(st) = pilot.enc.state.as_ref().and_then(|s| s.path("task.state")).and_then(Node::as_str) {
                if st != "running" {
                    end = st.to_string();
                    break 'run;
                }
            }
            if !doc_buffered(&r) {
                break;
            }
        }
        let t1 = Instant::now();
        let act = if ok { pilot.act() } else { "resync: true\n".to_string() };
        dec_us.push(t1.elapsed().as_secs_f64() * 1e6);
        if write_doc(&mut w, &act, None).is_err() {
            break;
        }
    }
    let secs = (wall_us() - t0) as f64 / 1e6;
    let (m, p) = med_p99(&mut read_ms);
    let (dm, dp) = med_p99(&mut dec_us);
    println!(
        "policy client at {rate} a second: {end}; {frames} frames in {secs:.1} s; tick -> read median {m:.2} ms, p99 {p:.2} ms; a decision (encode, forward, write) median {dm:.1} us, p99 {dp:.1} us; resyncs {}",
        pilot.enc.resyncs
    );
}

/// The ladder's records for the trained pilot: `results W DIR [--rate R --delay D --starts N]` flies E0's starts and
/// writes, for each, the session's record (`.rec`) and the ladder's result record (`.result.json`), and once the
/// entrant record (`entrant.json`: kind `anchor`, a scripted player of fixed strength through the public interface,
/// with what it is declared).
fn results(a: &[String]) {
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let num = |f: &str, d: f64| val(f).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (wpath, dir) = (&a[1], std::path::PathBuf::from(&a[2]));
    std::fs::create_dir_all(&dir).unwrap();
    let bytes = std::fs::read(wpath).unwrap();
    let m = Mlp::from_bytes(&bytes).unwrap();
    // FNV-1a 64 of the weights file: which weights flew
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let entrant = format!("policy-e0-{:08x}", h >> 32);
    let (rate, delay) = (num("--rate", 30.0), num("--delay", 0.0));
    let decl = serde_json::json!({
        "record": "entrant", "format": 1, "id": entrant, "kind": "anchor",
        "name": "The house pilot as a trained network (policy1)",
        "declares": {
            "kind": "trained-policy",
            "network": format!("multi-layer perceptron {:?}, tanh, {} weights", m.dims, m.weights()),
            "encoding": ngc_arena::policy::ENCODING,
            "weights_fnv1a64": format!("{h:016x}"),
            "trained_on": m.header.iter().filter(|l| l.starts_with("data") || l.starts_with("kind") || l.starts_with("es") || l.starts_with("note")).cloned().collect::<Vec<_>>(),
            "held_out": "islands 4, 7, 10, 13, 16 (never flown in training); seeds 0..99 (the grid's dice)",
            "harness": "ngc-arena policy.rs PolicyPilot (frame text in, action text out; nothing else)",
            "decisions_per_s": rate, "added_delay_ms": delay
        }
    });
    std::fs::write(dir.join("entrant.json"), serde_json::to_string_pretty(&decl).unwrap()).unwrap();
    for seed in 0..num("--starts", 5.0) as u32 {
        let mut p = PolicyPilot::new(m.clone());
        let (f, s) = ngc_arena::policy::fly_session(cfg(0, seed), rate, delay, &mut |t| p.decide(t), &mut |_| {});
        let apm = s.applied.len() as f64 / (s.t() / 60.0);
        let info = ngc_arena::session::ResultInfo {
            entrant: entrant.clone(),
            attempt: 1,
            delay: Some((delay, delay, apm)),
            replay: Some(format!("e0-s{seed}.rec")),
            ..Default::default()
        };
        let rec = s.record();
        assert_eq!(rec.replay().unwrap().digest(), rec.digest, "the record replays");
        std::fs::write(dir.join(format!("e0-s{seed}.rec")), rec.to_text()).unwrap();
        std::fs::write(
            dir.join(format!("e0-s{seed}.result.json")),
            serde_json::to_string_pretty(&s.result_json(&info)).unwrap(),
        )
        .unwrap();
        println!("seed {seed}: {} score {:.0} (record replays to {:016x})", f.word(), f.score, rec.digest);
    }
    println!("wrote {} (entrant {entrant})", dir.display());
}
