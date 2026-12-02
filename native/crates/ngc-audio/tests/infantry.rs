//! game/js/units/infantry/infantryaudio.js against its golden (tools/golden/audio/infantryaudio.mjs): each case's
//! steps on a fresh Sfx (Math.random seeded as the exporter seeds it) and one InfantryAudio, the tapes compared call
//! for call, one report per case (the values and the bit-identical share of each family).

use ngc_audio::AudioCtx;
use ngc_audio::infantryaudio::{InfantryAudio, InfantryScript, ShotIn};
use ngc_audio::sfx::Sfx;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol};
use serde_json::{Value, json};

fn replay(case: &Value) -> Sfx {
    let seed = case["input"]["seed"].as_u64().unwrap() as u32;
    let mut sfx = Sfx::new();
    let mut m = InfantryScript::new();
    for s in case["input"]["steps"].as_array().unwrap() {
        let f = s["fn"].as_str().unwrap();
        if let Some(name) = f.strip_prefix("sfx.") {
            let mut s2 = s.clone();
            s2["fn"] = json!(name);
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
        m.script_step(&mut sfx, f, &a);
    }
    sfx
}

#[test]
fn infantryaudio() {
    let g = Golden::load("audio/infantryaudio.json");
    let mut ok = true;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let sfx = replay(case);
        let mut acc = Acc::new(&format!("audio/infantryaudio.json#{name}"), Tol::DEFAULT);
        acc.json(&sfx.ctx.as_ref().unwrap().tape().to_json(), &case["output"]["tape"], name);
        ok &= acc.report();
    }
    assert!(ok);
}

/// An unknown weapon: the calls Chrome makes before it throws at `setValueAtTime(NaN)` (not in the golden: the Node
/// recorder does not throw), then nothing.
#[test]
fn unknown_weapon_stops_where_chrome_throws() {
    let mut c = AudioCtx::new(48000.0);
    let mut a = InfantryAudio::new(None);
    a.init(&mut c);
    let before = c.tape().calls.len();
    a.shot(&mut c, &ShotIn { weapon: "M14", dist: 100.0, pan: 0.0, crack: None, echo: true });
    let calls = &c.tape().calls[before..];
    // the distance chain (12 calls), then createBufferSource, buffer, createBiquadFilter, type
    assert_eq!(calls.len(), 16, "{calls:?}");
    let before = c.tape().calls.len();
    a.shot(&mut c, &ShotIn { weapon: "M1", dist: 0.0, pan: 0.0, crack: None, echo: true });
    assert_eq!(c.tape().calls.len() - before, 4);
}
