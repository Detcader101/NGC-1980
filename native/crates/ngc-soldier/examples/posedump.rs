//! The pose as data for a look without the program's window: runs the controller and the pose on a scripted input
//! and writes, at 60 frames a second, every joint's local rotation, the pelvis's translation, the placement and the
//! rifle's frame as JSON, which `native/tools/soldier/dump_preview.py` turns into a GLB with animations for
//! `render_pose.py`.
//!
//! `cargo run --release -p ngc-soldier --example posedump -- OUT.json [script ...]` (scripts: walk tour stand aim
//! crouch crouchaim prone; none = those; soldier4 adds, by name only: gait_walk gait_run gait_back_walk gait_side_walk
//! gait_crouch_walk drill lean slope stair); `posedump -- cost`: one soldier's cost a tick and a crowd's a frame
use ngc_soldier::data::HZ;
use ngc_soldier::input::{Buttons, Input};
use ngc_soldier::pose::Poser;
use ngc_soldier::script;
use ngc_soldier::world::BoxWorld;
use ngc_soldier::{Soldier, Stance};
use serde_json::{Value, json};

fn held(b: Buttons, prone: Option<Stance>) -> impl Fn(f64, f64) -> Input {
    move |t, dt| {
        let mut i = Input { held: b, ..Default::default() };
        if let Some(st) = prone {
            if (0.1..0.1 + dt).contains(&t) {
                i.pressed = if st == Stance::Prone { Buttons::PRONE } else { Buttons::CROUCH };
            }
        }
        i
    }
}

fn run(f: &dyn Fn(f64, f64) -> Input, secs: f64) -> Value {
    run_on(BoxWorld::flat(), f, secs)
}

fn slope_up(_x: f64, z: f64) -> f64 {
    (-z).max(0.0) * 0.363_970_234_266_202_4
}
/// The stair of tests/pose.rs: 0.18 m risers, 0.28 m treads, up along -Z from z = -0.5.
fn stair(_x: f64, z: f64) -> f64 {
    let d = -z - 0.5;
    if d < 0.0 { 0.0 } else { ((d / 0.28).floor() + 1.0).min(12.0) * 0.18 }
}

fn gait(kind: &'static str) -> impl Fn(f64, f64) -> Input {
    move |t: f64, dt: f64| {
        let mut i = Input::default();
        if t > 0.5 {
            match kind {
                "walk" | "run" | "crouch_walk" => i.move_y = 1.0,
                "back_walk" | "back_run" => i.move_y = -1.0,
                _ => i.move_x = 1.0,
            }
        }
        if kind.ends_with("walk") && kind != "crouch_walk" && (0.2..0.2 + dt).contains(&t) {
            i.pressed = Buttons::WALK;
        }
        if kind == "crouch_walk" && (0.1..0.1 + dt).contains(&t) {
            i.pressed = Buttons::CROUCH;
        }
        i
    }
}

fn run_on(mut w: BoxWorld, f: &dyn Fn(f64, f64) -> Input, secs: f64) -> Value {
    let mut s = Soldier::new([0.0, 0.0, 0.0], 0.0, "M16A1", 7);
    let mut p = Poser::new();
    let dt = 1.0 / HZ as f64;
    let mut frames = vec![];
    let n = (secs * HZ as f64) as usize;
    for k in 0..n {
        let t = k as f64 * dt;
        let inp = f(t, dt);
        s.step(&inp, &mut w);
        p.step(&s.view(), &mut w);
        if k % (HZ as usize / 60) == 0 {
            let (lr, pt) = p.local();
            let (at, yaw) = p.placement();
            let (wq, wo) = p.weapon();
            frames.push(json!({
                "r": lr.iter().map(|q| [q.x, q.y, q.z, q.w]).collect::<Vec<_>>(),
                "p": [pt.x, pt.y, pt.z], "at": [at.x, at.y, at.z], "yaw": yaw,
                "wq": [wq.x, wq.y, wq.z, wq.w], "wo": [wo.x, wo.y, wo.z],
            }));
        }
    }
    json!({"fps": 60, "frames": frames})
}

/// The cost of one soldier's pose a tick, over the 30 s tour (release build): the controller's step and the pose's
/// step timed apart.
fn cost() {
    let mut w = BoxWorld::flat();
    let mut s = Soldier::new([0.0, 0.0, 0.0], 0.0, "M16A1", 7);
    let mut p = Poser::new();
    let dt = 1.0 / HZ as f64;
    let (mut tc, mut tp) = (0.0, 0.0);
    let n = 30 * HZ as usize;
    let mut m = vec![];
    for k in 0..n {
        let t0 = std::time::Instant::now();
        s.step(&script::tour(k as f64 * dt, dt), &mut w);
        let v = s.view();
        let t1 = std::time::Instant::now();
        p.step(&v, &mut w);
        let t2 = std::time::Instant::now();
        p.skin_matrices(ngc_soldier::pose::Tier::Near, &mut m);
        tc += (t1 - t0).as_secs_f64();
        tp += (t2 - t1).as_secs_f64();
    }
    println!(
        "cost over {n} ticks: controller {:.2} us a tick, pose {:.2} us a tick ({:.1} us a 60 Hz frame of 6 ticks)",
        tc / n as f64 * 1e6,
        tp / n as f64 * 1e6,
        tp / n as f64 * 6e6
    );
    // soldier4: a crowd. 24 soldiers posed on every tick (the near tier at 360 Hz), and 200 posed by step_dt at 30 Hz
    // (each on its own phase, as SOLDIER.md plans the middle tier) and at 15 Hz (the far): measured, not multiplied
    let views: Vec<_> = {
        let mut w = BoxWorld::flat();
        let mut s = Soldier::new([0.0, 0.0, 0.0], 0.0, "M16A1", 7);
        (0..n)
            .map(|k| {
                s.step(&script::tour(k as f64 * dt, dt), &mut w);
                s.view()
            })
            .collect()
    };
    for (count, every, label) in
        [(24usize, 1usize, "24 near at 360 Hz"), (200, 12, "200 at 30 Hz"), (200, 24, "200 at 15 Hz")]
    {
        let mut posers: Vec<Poser> = (0..count).map(|_| Poser::new()).collect();
        let frames = 600usize; // 10 s at 60 frames a second
        let t0 = std::time::Instant::now();
        for f in 0..frames {
            for tk in 0..6 {
                let k = f * 6 + tk;
                for (i, p) in posers.iter_mut().enumerate() {
                    // each soldier its own moment of the tour and its own phase of the decimation
                    if (k + i) % every == 0 {
                        p.step_dt(&views[(k + i * 97) % n], &mut w, every as f64 * dt);
                    }
                }
            }
        }
        let per = t0.elapsed().as_secs_f64() / frames as f64;
        println!("crowd: {label}: {:.3} ms a 60 Hz frame (one thread)", per * 1e3);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "cost") {
        return cost();
    }
    let out = a.first().cloned().unwrap_or_else(|| "posedump.json".into());
    let want = |n: &str| a.len() < 2 || a[1..].iter().any(|x| x == n);
    let mut all = serde_json::Map::new();
    if want("walk") {
        all.insert("walk".into(), run(&script::walk_line, 11.6));
    }
    if want("tour") {
        all.insert("tour".into(), run(&script::tour, 30.0));
    }
    if want("stand") {
        all.insert("stand".into(), run(&held(Buttons::NONE, None), 2.0));
    }
    if want("aim") {
        all.insert("aim".into(), run(&held(Buttons::AIM, None), 2.0));
    }
    if want("crouch") {
        all.insert("crouch".into(), run(&held(Buttons::NONE, Some(Stance::Crouch)), 2.0));
    }
    if want("crouchaim") {
        all.insert("crouchaim".into(), run(&held(Buttons::AIM, Some(Stance::Crouch)), 2.0));
    }
    if want("prone") {
        all.insert("prone".into(), run(&held(Buttons::AIM, Some(Stance::Prone)), 3.0));
    }
    for g in ["gait_walk", "gait_run", "gait_back_walk", "gait_side_walk", "gait_crouch_walk"] {
        if a.len() >= 2 && want(g) {
            all.insert(g.into(), run(&gait(g.strip_prefix("gait_").unwrap_or(g)), 5.0));
        }
    }
    if a.len() >= 2 && want("drill") {
        all.insert("drill".into(), run(&script::drill, 16.0));
    }
    if a.len() >= 2 && want("lean") {
        all.insert("lean".into(), run(&script::lean, 4.5));
    }
    if a.len() >= 2 && want("slope") {
        all.insert("slope".into(), run_on(BoxWorld { ground: slope_up, ..BoxWorld::flat() }, &gait("walk"), 5.0));
    }
    if a.len() >= 2 && want("stair") {
        all.insert("stair".into(), run_on(BoxWorld { ground: stair, ..BoxWorld::flat() }, &gait("walk"), 5.0));
    }
    std::fs::write(&out, serde_json::to_string(&Value::Object(all)).expect("json")).expect("write");
    eprintln!("wrote {out}");
}
