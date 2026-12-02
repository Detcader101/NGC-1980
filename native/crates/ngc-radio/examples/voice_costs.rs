//! Actual engine-free voice rule costs; cargo run --release -j 6 -p ngc-radio --example voice_costs.
use ngc_core::three::Vector3;
use ngc_radio::{
    occlusion::{self, Occluder, Solid, Wall},
    radio::{self, Ducking, SaturationCurves},
    samples::{self, CachePolicy, Samples},
};
use std::{hint::black_box, time::Instant};
fn sample(name: &str, mut f: impl FnMut()) {
    for _ in 0..256 {
        f();
    }
    let mut times = Vec::with_capacity(4096);
    for _ in 0..4096 {
        let at = Instant::now();
        f();
        times.push(at.elapsed().as_secs_f64() * 1e6);
    }
    let min = times.iter().copied().fold(f64::INFINITY, f64::min);
    let worst = times.iter().copied().fold(0.0, f64::max);
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    println!("{name}: samples=4096 min_us={min:.6} mean_us={mean:.6} worst_us={worst:.6}");
}
fn prepared<T>(name: &str, mut setup: impl FnMut() -> T, mut call: impl FnMut(&mut T)) {
    for _ in 0..256 {
        call(&mut setup());
    }
    let mut times = Vec::with_capacity(4096);
    for _ in 0..4096 {
        let mut state = setup();
        let at = Instant::now();
        call(&mut state);
        times.push(at.elapsed().as_secs_f64() * 1e6);
    }
    let min = times.iter().copied().fold(f64::INFINITY, f64::min);
    let worst = times.iter().copied().fold(0.0, f64::max);
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    println!("{name}: samples=4096 min_us={min:.6} mean_us={mean:.6} worst_us={worst:.6}");
}
struct Door(Wall);
impl Solid for Door {
    fn near(&mut self, _: f64, _: f64, _: f64) -> Vec<Occluder> {
        vec![Occluder { bounds: Some(self.0), door: true, ..Default::default() }]
    }
}
fn main() {
    if cfg!(debug_assertions) {
        panic!("measure with --release");
    }
    let wall = Wall { x: 0.0, z: 0.0, half_width: 0.04, half_length: 0.4, y0: 0.0, y1: 2.0, yaw: 0.8 };
    let a = Vector3::new(-1.0, 1.0, 0.0);
    let b = Vector3::new(1.0, 1.0, 0.0);
    sample("voice::crosses_box/oriented-door", || {
        black_box(occlusion::crosses_box(black_box(a), black_box(b), black_box(&wall)));
    });
    let mut world = Door(wall);
    sample("voice::wall_between/live-near/one-door", || {
        black_box(occlusion::wall_between(black_box(a), black_box(b), Some(&mut world), None));
    });
    sample("radio::line_seconds/8-words", || {
        black_box(radio::line_seconds(black_box("Hotel one this is Command radio check Over"), black_box(1.02)));
    });
    let mut curves = SaturationCurves::default();
    curves.curve(2.1);
    sample("radio::saturation/warm-cached-Arc", || {
        black_box(curves.curve(black_box(2.1)));
    });
    sample("radio::saturation/cold-1024-f32-fill", || {
        black_box(SaturationCurves::default().curve(black_box(2.1)));
    });
    let mut duck = Ducking { duck: 0.72, ..Default::default() };
    let mut now = 0.0;
    sample("radio::ducking/warm-on-off-automation-pair", || {
        now += 0.1;
        black_box(duck.on(Some(0.8), now));
        black_box(duck.off(true, now + 0.03, false));
    });
    sample("samples::speech_key/8-words", || {
        black_box(samples::speech_key(black_box("Hotel 1, this is Command: radio check, over.")));
    });
    let mut bank = Samples::default();
    bank.start_load();
    bank.accept_index(
        serde_json::json!({"file":"speech.gz","samples":48000,"rate":16000,"clips":{"male":{"radio check":[0,48000]}}}),
    );
    bank.accept_pcm((0..48000).map(|i| (i % 256) as u8).collect());
    let cold = bank.snapshot();
    prepared(
        "samples::buffer/cold-3s-48kframes-source-FIFO",
        || {
            let mut b = Samples::default();
            b.load_snapshot(cold.clone());
            b
        },
        |b| {
            black_box(b.buffer(black_box("Radio check."), false).unwrap());
        },
    );
    bank.buffer("Radio check.", false).unwrap();
    sample("samples::buffer/warm-source-Arc", || {
        black_box(bank.buffer(black_box("Radio check."), false).unwrap());
    });
    let mut native = Samples::with_cache_policy(CachePolicy::NativeLru { max_decoded_bytes: 16 * 1024 * 1024 });
    let mut native_state = bank.snapshot();
    native_state.policy = CachePolicy::NativeLru { max_decoded_bytes: 16 * 1024 * 1024 };
    native.load_snapshot(native_state);
    sample("samples::buffer/warm-native-LRU-Arc", || {
        black_box(native.buffer(black_box("Radio check."), false).unwrap());
    });
}
