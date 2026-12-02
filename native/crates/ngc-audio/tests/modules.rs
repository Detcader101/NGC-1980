//! The second pass's sound modules against their goldens (tools/golden/audio/<module>.mjs): each script's steps run
//! on a fresh Sfx (Math.random seeded as the exporter seeds it) and the module, and the tapes compared call for call.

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
fn defencesound() {
    let mut m = ngc_audio::defencesound::DefenceSound::new();
    run("audio/defencesound.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn airliftaudio() {
    let mut m = ngc_audio::airliftaudio::AirliftAudio::new();
    run("audio/airliftaudio.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn lcmsound() {
    let mut m = ngc_audio::lcmsound::LcmScript::new();
    run("audio/lcmsound.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn doorsound() {
    run("audio/doorsound.json", &mut ngc_audio::doorsound::script_step);
}

#[test]
fn rwaudio() {
    let mut m = ngc_audio::rwaudio::RwScript::new();
    run("audio/rwaudio.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn wheeledaudio() {
    let mut m = ngc_audio::wheeledaudio::WheeledScript::new();
    run("audio/wheeledaudio.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}

#[test]
fn armoraudio() {
    let mut m = ngc_audio::armoraudio::ArmorScript::new();
    run("audio/armoraudio.json", &mut |sfx, f, a| m.script_step(sfx, f, a));
}
