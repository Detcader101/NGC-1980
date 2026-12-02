//! Engine-free actual preparation/cancellation/cache costs; host network and audio decode are excluded.
use ngc_radio::localvoices::{Decoded, LocalVoices, Probe};
use serde_json::json;
use std::{hint::black_box, sync::Arc, time::Instant};
fn ready() -> LocalVoices<Arc<Vec<f32>>> {
    let mut local = LocalVoices::new(5000.0);
    let mut p = Probe::new(true);
    p.version(true, Some("windows"));
    p.capabilities(true, &json!({"available":true,"voices":["Local David"]}));
    local.set_probe(&p);
    local
}
fn measure<T>(name: &str, mut setup: impl FnMut() -> T, mut call: impl FnMut(&mut T)) {
    let mut times = Vec::new();
    for i in 0..4352 {
        let mut state = setup();
        let at = Instant::now();
        call(&mut state);
        let us = at.elapsed().as_secs_f64() * 1e6;
        if i >= 256 {
            times.push(us);
        }
    }
    println!(
        "local::{name}: samples=4096 min_us={:.6} mean_us={:.6} worst_us={:.6}",
        times.iter().copied().fold(f64::INFINITY, f64::min),
        times.iter().sum::<f64>() / times.len() as f64,
        times.iter().copied().fold(0.0, f64::max)
    );
}
fn main() {
    if cfg!(debug_assertions) {
        panic!("measure with --release");
    }
    let req = json!({"text":"Hotel one, this is Command. Radio check. Over.","who":"marine:123","role":"marine"});
    measure("prepare/cold-idle-request-and-fetch-effect", ready, |local| {
        black_box(local.prepare(black_box(Some((1, true))), black_box(&req)));
    });
    measure(
        "prepare/two-active-new-priority-queue-entry",
        || {
            let mut local = ready();
            local.prepare(Some((1, true)), &req);
            local.prepare(Some((1, true)), &req);
            local.effects.clear();
            local
        },
        |local| {
            black_box(local.prepare(Some((1, true)), black_box(&req)));
        },
    );
    measure(
        "cancel/actual-active-ticket-and-abort-effect",
        || {
            let mut l = ready();
            let t = l.prepare(Some((1, true)), &req).unwrap();
            l.effects.clear();
            (l, t)
        },
        |(l, t)| l.cancel(black_box(t)),
    );
    let pcm = Arc::new(vec![0.0f32; 16000]);
    measure(
        "decoded/ready-PCM-Arc-cache-and-ticket",
        || {
            let mut l = ready();
            let t = l.prepare(Some((1, true)), &req).unwrap();
            l.headers(&t, true, 32000.0, Some("Actual host voice".into()));
            l.body(&t, 32000);
            l.effects.clear();
            (l, t)
        },
        |(l, t)| l.decoded(black_box(t), Decoded { data: Arc::clone(&pcm), length: 16000, channels: 1, duration: 1.0 }),
    );
    measure(
        "prepare/cached-ready-PCM-Arc-ticket",
        || {
            let mut l = ready();
            let t = l.prepare(Some((1, true)), &req).unwrap();
            l.headers(&t, true, 32000.0, None);
            l.body(&t, 32000);
            l.decoded(&t, Decoded { data: Arc::clone(&pcm), length: 16000, channels: 1, duration: 1.0 });
            l.effects.clear();
            l
        },
        |l| {
            black_box(l.prepare(Some((1, true)), black_box(&req)));
        },
    );
}
