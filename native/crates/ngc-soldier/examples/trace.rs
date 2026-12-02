//! Proof without a window (brief goal 4): the acceptance measurements of the new controller beside the old one
//! (`ngc-infantry`'s MarineSim), at simulated frame rates of 60, 144 and 360, printed as Markdown tables.
//!
//! `cargo run --release -p ngc-soldier --example trace [-- section ...]` (sections: move stance lean aim recoil a3
//! sway cost; none = all).
use ngc_soldier::data::{HZ, MOA};
use ngc_soldier::input::Buttons;
use ngc_soldier::measure::{self, NewRig, OldRig, Rig};
use ngc_soldier::world::BoxWorld;
use ngc_soldier::{FrameInput, Soldier, Stance, Stepper};
use std::time::Instant;

const RATES: [f64; 3] = [60.0, 144.0, 360.0];

fn new_rig() -> NewRig {
    NewRig::new("M16A1", BoxWorld::flat())
}
fn f(x: f64) -> String {
    if x.is_nan() { "-".into() } else { format!("{x:.3}") }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let on = |s: &str| args.is_empty() || args.iter().any(|a| a == s);
    if on("move") {
        println!("## A2: start and stop (s, m; t90 from the press, t10 / still / distance from the release)\n");
        println!("| gait | ctl | fps | top m/s | t90 | t10 | still (<0.05) | stop dist |");
        println!("|---|---|---:|---:|---:|---:|---:|---:|");
        for (name, b) in
            [("walk", Buttons::WALK), ("run", Buttons::NONE), ("sprint", Buttons::SPRINT), ("ADS walk", Buttons::AIM)]
        {
            for fps in RATES {
                for (ctl, rig) in [("new", &mut new_rig() as &mut dyn Rig), ("old", &mut OldRig::new() as &mut dyn Rig)]
                {
                    let r = measure::start_stop(rig, fps, b, 3.0);
                    println!(
                        "| {name} | {ctl} | {fps} | {} | {} | {} | {} | {} |",
                        f(r.top),
                        f(r.t90),
                        f(r.t10),
                        f(r.t_still),
                        f(r.dist)
                    );
                }
            }
        }
        println!();
    }
    if on("stance") {
        println!("## Stance times (s, until the change is done; default load 20 kg)\n");
        println!("| change | ctl | 60 | 144 | 360 |");
        println!("|---|---|---:|---:|---:|");
        let cases: [(&str, &[Buttons], Buttons); 6] = [
            ("stand>crouch", &[], Buttons::CROUCH),
            ("crouch>stand", &[Buttons::CROUCH], Buttons::CROUCH),
            ("stand>prone", &[], Buttons::PRONE),
            ("prone>stand", &[Buttons::PRONE], Buttons::PRONE),
            ("crouch>prone", &[Buttons::CROUCH], Buttons::PRONE),
            ("prone>crouch", &[Buttons::PRONE], Buttons::CROUCH),
        ];
        for (name, setup, press) in cases {
            for ctl in ["new", "old"] {
                let t: Vec<String> = RATES
                    .iter()
                    .map(|&fps| {
                        let r = if ctl == "new" {
                            measure::stance_time(&mut new_rig(), fps, setup, press)
                        } else {
                            measure::stance_time(&mut OldRig::new(), fps, setup, press)
                        };
                        f(r)
                    })
                    .collect();
                println!("| {name} | {ctl} | {} |", t.join(" | "));
            }
        }
        println!();
    }
    if on("lean") {
        println!("## Lean right from still: time to 95 % / 99 % of full (s)\n");
        println!("| ctl | 60 | 144 | 360 |");
        println!("|---|---:|---:|---:|");
        for ctl in ["new", "old"] {
            let t: Vec<String> = RATES
                .iter()
                .map(|&fps| {
                    let (a, b) = if ctl == "new" {
                        measure::lean_time(&mut new_rig(), fps)
                    } else {
                        measure::lean_time(&mut OldRig::new(), fps)
                    };
                    format!("{} / {}", f(a), f(b))
                })
                .collect();
            println!("| {ctl} | {} |", t.join(" | "));
        }
        println!();
    }
    if on("aim") {
        println!("## Sights and sprint-out (s)\n");
        println!("| what | ctl | 60 | 144 | 360 |");
        println!("|---|---|---:|---:|---:|");
        let rows: [(&str, u8); 3] =
            [("to the sights from still", 0), ("sprint > first shot (hip)", 1), ("sprint > sights", 2)];
        for (name, k) in rows {
            for ctl in ["new", "old"] {
                let t: Vec<String> = RATES
                    .iter()
                    .map(|&fps| {
                        let mut rig: Box<dyn Rig> =
                            if ctl == "new" { Box::new(new_rig()) } else { Box::new(OldRig::new()) };
                        match k {
                            0 => f(measure::ads_time(&mut *rig, fps)),
                            1 => {
                                let (sp, t) = measure::from_sprint(&mut *rig, fps, Buttons::FIRE);
                                format!("{}{}", f(t), if sp { "" } else { " (no sprint)" })
                            }
                            _ => {
                                let (sp, t) = measure::from_sprint(&mut *rig, fps, Buttons::AIM);
                                format!("{}{}", f(t), if sp { "" } else { " (no sprint)" })
                            }
                        }
                    })
                    .collect();
                println!("| {name} | {ctl} | {} |", t.join(" | "));
            }
        }
        for key in ["M60", "M1911A1"] {
            let t: Vec<String> =
                RATES.iter().map(|&fps| f(measure::ads_time(&mut NewRig::new(key, BoxWorld::flat()), fps))).collect();
            println!("| to the sights, {key} | new | {} |", t.join(" | "));
        }
        println!();
    }
    if on("recoil") {
        println!("## Recoil traces (aimed, standing, fire held; climb = aim pitch above the start in MOA)\n");
        println!(
            "| weapon | ctl | fps | shots | climb at release | after 1 s | recovery to 10 % (s) | state equal to 360 fps |"
        );
        println!("|---|---|---:|---:|---:|---:|---:|---|");
        for (key, secs, presses) in [("M16A1", 0.75, 1), ("M60", 1.0, 0)] {
            let mut ends = Vec::new();
            for fps in RATES {
                let mut rig = NewRig::new(key, BoxWorld::flat());
                let tr = measure::recoil(&mut rig, fps, secs, presses);
                let at = |t: f64| tr.iter().rev().find(|x| x.0 <= t + 1e-9).map_or(0.0, |x| x.1 / MOA);
                ends.push(measure::state_text(&rig.s));
                let same = ends.first() == ends.last();
                println!(
                    "| {key} | new | {fps} | {} | {:.1} | {:.1} | {} | {} |",
                    tr.last().unwrap().3,
                    at(secs),
                    at(secs + 1.0),
                    f(measure::recovery(&tr)),
                    if fps == 60.0 { "-".to_string() } else { same.to_string() }
                );
            }
            if key == "M16A1" {
                for fps in RATES {
                    let mut rig = OldRig::new();
                    let tr = measure::recoil(&mut rig, fps, secs, presses);
                    let at = |t: f64| tr.iter().rev().find(|x| x.0 <= t + 1e-9).map_or(0.0, |x| x.1 / MOA);
                    println!(
                        "| {key} | old | {fps} | {} | {:.1} | {:.1} | {} | - |",
                        tr.last().unwrap().3,
                        at(secs),
                        at(secs + 1.0),
                        f(measure::recovery(&tr))
                    );
                }
            }
        }
        println!();
        // the first 12 shots' climb, new M16A1 at 360 fps
        let mut rig = NewRig::new("M16A1", BoxWorld::flat());
        let tr = measure::recoil(&mut rig, 360.0, 0.75, 1);
        let mut line = Vec::new();
        let mut last = 0;
        for x in &tr {
            if x.3 != last {
                last = x.3;
                line.push(format!("{:.1}", x.1 / MOA));
            }
        }
        println!("M16A1 aim pitch at each shot (MOA above the start): {}\n", line.join(", "));
    }
    if on("a3") {
        println!("## A3: the 10 s script at 60 / 144 / 360 fps (state compared bit for bit every 1/12 s)\n");
        let r: Vec<Vec<String>> = RATES.iter().map(|&fps| measure::a3_run(fps)).collect();
        for (i, fps) in RATES.iter().enumerate().skip(1) {
            let diff = r[0].iter().zip(&r[i]).position(|(a, b)| a != b);
            println!(
                "- 60 vs {fps}: {} of {} checkpoints equal{}",
                r[0].iter().zip(&r[i]).filter(|(a, b)| a == b).count(),
                r[0].len(),
                diff.map_or(String::new(), |d| format!(" (first difference at {:.3} s)", (d + 1) as f64 / 12.0))
            );
        }
        // the old controller on the same script: where it ends
        for fps in RATES {
            let mut o = OldRig::new();
            let s = measure::run(&mut o, fps, 10.0, &measure::a3_script);
            let p = s.last().unwrap().pos;
            println!(
                "- old at {fps}: ends at ({:.4}, {:.4}, {:.4}), stance {:?}",
                p[0],
                p[1],
                p[2],
                s.last().unwrap().stance
            );
        }
        for fps in RATES {
            let mut n = new_rig();
            let s = measure::run(&mut n, fps, 10.0, &measure::a3_script);
            let p = s.last().unwrap().pos;
            println!(
                "- new at {fps}: ends at ({:.4}, {:.4}, {:.4}), stance {:?}",
                p[0],
                p[1],
                p[2],
                s.last().unwrap().stance
            );
        }
        println!();
    }
    if on("sway") {
        println!("## Sway: peak half-amplitude of the aim ray over 20 s aimed and still (MOA)\n");
        println!("| stance | free | breath held (first 6 s) |");
        println!("|---|---:|---:|");
        for st in [Stance::Stand, Stance::Crouch, Stance::Prone] {
            println!(
                "| {} | {:.2} | {:.2} |",
                st.name(),
                measure::sway_peak(st, 20.0, false),
                measure::sway_peak(st, 6.0, true)
            );
        }
        println!();
    }
    if on("cost") {
        println!("## The step's cost\n");
        let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
        let mut w = BoxWorld::flat().with([3.0, 0.0, -50.0], [4.0, 2.0, 50.0]);
        let mut st = Stepper::new(&s);
        let fi = FrameInput {
            move_y: 1.0,
            move_x: 0.3,
            look_yaw: 0.001,
            held: Buttons::AIM | Buttons::LEAN_LEFT,
            ..FrameInput::default()
        };
        let n = HZ as usize * 60;
        let t0 = Instant::now();
        for _ in 0..n {
            st.run(1, &fi, &mut s, &mut w);
        }
        let us = t0.elapsed().as_secs_f64() * 1e6 / n as f64;
        println!(
            "- new: {us:.3} µs a tick (walking, turning, aimed, leaning, beside a wall; {n} ticks); {:.1} µs a second of play",
            us * HZ as f64
        );
        let mut o = OldRig::new();
        let fi2 = measure::Cue { held: Buttons::AIM, move_y: 1.0, move_x: 0.3, look_rate: [0.36, 0.0] };
        let frames = 60 * 60;
        let t0 = Instant::now();
        for _ in 0..frames {
            o.frame(1.0 / 60.0, &fi2);
        }
        let us_o = t0.elapsed().as_secs_f64() * 1e6 / frames as f64;
        println!(
            "- old: {us_o:.1} µs a 60 fps frame (MarineSim::step, 2 sub-steps); {:.1} µs a second of play",
            us_o * 60.0
        );
    }
}
