//! game/js/audio.js (class Sfx) against its golden (tools/golden/audio/sfx.mjs): each case's steps run on a fresh
//! `Sfx` (Math.random seeded as the exporter seeds it) and the tapes compared call for call; the cue buffers' samples
//! value by value.

use ngc_audio::AudioCtx;
use ngc_audio::sfx::Sfx;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol};

#[test]
fn scripts() {
    let g = Golden::load("audio/sfx.json");
    let mut acc = Acc::new("audio.js Sfx: tapes", Tol::DEFAULT);
    let mut cases = 0;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        if name.starts_with("cueBuffer") {
            continue;
        }
        let seed = case["input"]["seed"].as_u64().unwrap() as u32;
        let mut sfx = Sfx::new();
        for s in case["input"]["steps"].as_array().unwrap() {
            sfx.script_step(s, &mut || {
                let mut c = AudioCtx::new(48000.0);
                let mut r = Mulberry32::new(seed);
                c.random = Box::new(move || r.next_f64());
                c
            });
        }
        let c = sfx.ctx.as_ref().unwrap();
        acc.json(&c.tape().to_json(), &case["output"]["tape"], name);
        cases += 1;
    }
    assert!(acc.report());
    assert_eq!(cases, 5);
}

#[test]
fn cue_buffers() {
    let g = Golden::load("audio/sfx.json");
    let mut acc = Acc::new("audio.js cueBuffer: samples", Tol::EXACT);
    for kind in ["ui", "refuel", "hit"] {
        let want = &g.case(&format!("cueBuffer#{kind}"))["output"];
        let mut c = AudioCtx::new(48000.0);
        let b = ngc_audio::sfx::cue_buffer(&mut c, kind);
        let got: Vec<f64> = c.channel_data(b, 0).iter().map(|v| *v as f64).collect();
        acc.json(&serde_json::json!(got), want, kind);
    }
    assert!(acc.report());
}
