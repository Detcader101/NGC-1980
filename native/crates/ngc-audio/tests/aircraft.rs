//! The aircraft sound modules against their goldens (tools/golden/audio/<module>.mjs): each script's steps run on a
//! fresh Sfx (Math.random seeded as the exporter seeds it) and the module, and the tapes compared call for call.

use ngc_audio::AudioCtx;
use ngc_audio::sfx::Sfx;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol};
use serde_json::{Value, json};

fn run(golden: &str, step: &mut dyn FnMut(&mut Sfx, &str, &[Value])) {
    let g = Golden::load(golden);
    let mut acc = Acc::new(golden, Tol::DEFAULT);
    for case in g.cases() {
        let seed = case["input"]["seed"].as_u64().unwrap() as u32;
        let mut sfx = Sfx::new();
        for s in case["input"]["steps"].as_array().unwrap() {
            let f = s["fn"].as_str().unwrap();
            if let Some(m) = f.strip_prefix("sfx.") {
                let mut s2 = s.clone();
                s2["fn"] = json!(m);
                sfx.script_step(&s2, &mut || {
                    let mut c = AudioCtx::new(48000.0);
                    let mut r = Mulberry32::new(seed);
                    c.random = Box::new(move || r.next_f64());
                    c
                });
                continue;
            }
            if let Some(c) = sfx.ctx.as_mut() {
                c.set_frame(s["frame"].as_u64().unwrap());
            }
            sfx.run_timers();
            let a = s.get("args").and_then(Value::as_array).cloned().unwrap_or_default();
            step(&mut sfx, f, &a);
        }
        acc.json(&sfx.ctx.as_ref().unwrap().tape().to_json(), &case["output"]["tape"], case["name"].as_str().unwrap());
    }
    assert!(acc.report());
}

#[test]
fn rotorsound() {
    let mut m = ngc_audio::rotorsound::RotorSound::new();
    run("audio/rotorsound.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn airsound() {
    let mut m = ngc_audio::airsound::AirSound::new();
    run("audio/airsound.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn tomcatsound() {
    let mut m = ngc_audio::tomcatsound::TomcatSound::new();
    run("audio/tomcatsound.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn sr71sound() {
    let mut m = ngc_audio::sr71sound::Sr71Sound::new();
    run("audio/sr71sound.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn c130audio() {
    let mut m = ngc_audio::c130audio::C130Audio::new();
    run("audio/c130audio.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}
