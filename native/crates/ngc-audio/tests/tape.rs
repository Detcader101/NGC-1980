//! The Rust recorder against the Node recorder (tools/golden/audio/tape.mjs): the same script of calls, every form the
//! game's sound code uses, must leave the same tape (param reads included: each is written back as a value set).

use ngc_audio::{AudioCtx, Param};
use ngc_golden::{Acc, Golden, Tol};

fn script() -> AudioCtx {
    let mut c = AudioCtx::new(48000.0);
    let probe = c.create_gain();
    let read = |c: &mut AudioCtx, p: Param| {
        let v = c.value(p);
        c.set_value(probe.gain(), v);
    };
    let sr = c.sample_rate();
    let b = c.create_buffer(1, 64, sr);
    for (i, v) in c.channel_data_mut(b, 0).iter_mut().enumerate() {
        *v = (ngc_core::jsmath::sin(i as f64 * 0.3) * 0.5) as f32;
    }
    let b2 = c.create_buffer(2, 8, 44100.0);
    c.channel_data_mut(b2, 1).copy_from_slice(&[1.0, -1.0, 0.5, 0.25, 0.0, 3.0, 2.0, 1.0]);
    let w1 = c.create_periodic_wave(&[0.0, 0.5, 0.25], &[0.0, 1.0, 0.0], Some(false));
    let w2 = c.create_periodic_wave(&[0.0, 1.0], &[0.0, 0.3], None);
    let o = c.create_oscillator();
    let g = c.create_gain();
    let f = c.create_biquad_filter();
    let s = c.create_buffer_source();
    let p = c.create_stereo_panner();
    let k = c.create_constant_source();
    let comp = c.create_dynamics_compressor();
    let cv = c.create_convolver();
    let ws = c.create_wave_shaper();
    let an = c.create_analyser();
    c.set_type(o, "sawtooth");
    c.set_periodic_wave(o, w1);
    c.set_type(o, "square");
    c.set_periodic_wave(o, w2);
    c.set_type(f, "bandpass");
    c.set_value(f.frequency(), 260.0);
    c.set_value(f.Q(), 1.1);
    c.set_value(f.gain(), -3.0);
    c.set_value(f.detune(), 12.0);
    c.set_buffer(s, Some(b));
    c.set_loop(s, true);
    c.set_loop_start(s, 0.0001);
    c.set_loop_end(s, 0.0009);
    c.set_value(s.playback_rate(), 0.5);
    c.set_value(s.detune(), -100.0);
    c.set_value(p.pan(), -0.8);
    c.set_value(k.offset(), 0.5);
    c.set_value(comp.threshold(), -14.0);
    c.set_value(comp.knee(), 30.0);
    c.set_value(comp.ratio(), 6.0);
    c.set_value(comp.attack(), 0.002);
    c.set_value(comp.release(), 0.15);
    c.set_normalize(cv, false);
    c.set_buffer(cv, Some(b2));
    c.set_curve(ws, Some(&[-1.0, 0.0, 0.7]));
    c.set_oversample(ws, "2x");
    c.set_fft_size(an, 2048.0);
    let dest = c.destination();
    c.connect(o, f);
    c.connect(f, g);
    c.connect(g, dest);
    c.connect_param(o, g.gain());
    c.connect_param(k, f.frequency());
    c.connect(k, p);
    c.connect(s, p);
    c.connect(p, comp);
    c.connect(comp, cv);
    c.connect(cv, ws);
    c.connect(ws, an);
    c.connect(an, dest);
    c.set_onended(s, true);
    c.set_onended(s, false);
    c.start(o);
    c.start_offset(s, 0.0, 0.25);
    c.start_at(k, 0.01);
    c.stop(k);
    c.stop_at(o, 0.5);
    c.stop_args(s, &[1.0, 2.0]); // the JS passes an argument the API ignores; the tape keeps it
    // automation, with reads in between
    c.set_frame(128);
    let t = c.current_time();
    c.set_value_at_time(g.gain(), 0.25, t);
    read(&mut c, g.gain());
    c.set_target_at_time(g.gain(), 1.0, c.current_time(), 0.05);
    c.set_frame(1280);
    read(&mut c, g.gain());
    c.exponential_ramp_to_value_at_time(o.frequency(), 880.0, c.current_time() + 0.1);
    c.set_frame(2560);
    read(&mut c, o.frequency());
    c.set_value_at_time(f.frequency(), 200.0, c.current_time());
    c.linear_ramp_to_value_at_time(f.frequency(), 800.0, c.current_time() + 0.05);
    read(&mut c, f.frequency());
    c.set_frame(3072);
    read(&mut c, f.frequency());
    c.set_target_at_time(f.Q(), 5.0, c.current_time() + 0.01, 0.0);
    c.set_frame(3840);
    read(&mut c, f.Q());
    c.set_target_at_time(g.gain(), 0.0, c.current_time(), 0.1);
    c.set_target_at_time(g.gain(), 2.0, c.current_time() + 0.4, 0.15);
    c.set_frame(4096);
    read(&mut c, g.gain());
    c.cancel_scheduled_values(g.gain(), c.current_time());
    c.set_target_at_time(g.gain(), 0.7, c.current_time(), 0.06);
    read(&mut c, g.gain());
    c.set_target_at_time(g.gain(), 0.3, c.current_time() + 0.2, 0.05);
    c.exponential_ramp_to_value_at_time(g.gain(), 0.01, c.current_time() + 0.5);
    c.set_frame(4096 + 9600);
    read(&mut c, g.gain());
    c.set_frame(4096 + 24000);
    read(&mut c, g.gain());
    c.linear_ramp_to_value_at_time(p.pan(), 1.0, 0.01);
    c.set_value_at_time(p.pan(), -0.5, 0.0);
    read(&mut c, p.pan());
    // a ramp scheduled between a replaced target and the ramp that replaced it (Chrome's rule: still replaced)
    let g2 = c.create_gain();
    c.set_frame(38400);
    c.set_value(g2.gain(), 0.5);
    c.set_target_at_time(g2.gain(), 0.2, c.current_time() + 0.05, 0.1);
    c.linear_ramp_to_value_at_time(g2.gain(), 0.6, c.current_time() + 0.2);
    c.set_frame(43008);
    read(&mut c, g2.gain());
    c.exponential_ramp_to_value_at_time(g2.gain(), 0.001, c.current_time() + 0.1);
    read(&mut c, g2.gain());
    c.set_frame(45000);
    read(&mut c, g2.gain());
    c.set_frame(47900);
    read(&mut c, g2.gain());
    // the value setter assigns [[current value]]: its event cancelled at once, the param still holds the value
    let g3 = c.create_gain();
    c.set_value(g3.gain(), 0.25);
    c.cancel_scheduled_values(g3.gain(), c.current_time());
    c.set_target_at_time(g3.gain(), 1.0, c.current_time(), 0.1);
    c.set_frame(47900 + 4800);
    read(&mut c, g3.gain());
    c.set_value(g.gain(), f64::NAN);
    c.set_target_at_time(g.gain(), f64::INFINITY, c.current_time(), 0.1);
    c.disconnect_param(o, g.gain());
    c.disconnect_from(o, f);
    c.disconnect(f);
    c
}

#[test]
fn recorder_matches_node() {
    let g = Golden::load("audio/tape.json");
    let c = script();
    let mut acc = Acc::new("audio tape: the script", Tol::EXACT);
    acc.json(&c.tape().to_json(), &g.case("script")["output"], "script");
    assert!(acc.report());
    assert!(acc.n > 400, "the comparison walked the whole tape ({} values)", acc.n);
    let want = &g.case("buffer")["output"];
    let mut acc = Acc::new("audio tape: buffer samples", Tol::EXACT);
    for (name, b, ch) in [("b0", 0u32, 0usize), ("b1", 1, 1)] {
        let got: Vec<f64> = c.channel_data(ngc_audio::Buffer(b), ch).iter().map(|v| *v as f64).collect();
        acc.json(&serde_json::json!(got), &want[name], name);
    }
    assert!(acc.report());
}

/// The comparison itself must notice a difference: a wrong number, a wrong name, a missing call.
#[test]
fn the_comparison_bites() {
    let g = Golden::load("audio/tape.json");
    let want = &g.case("script")["output"];
    for (label, change) in [
        ("a number", (|c: &mut AudioCtx| c.set_value(ngc_audio::Node(1).gain(), 0.5)) as fn(&mut AudioCtx)),
        ("another call", |c: &mut AudioCtx| {
            let n = c.create_gain();
            c.release(n);
        }),
    ] {
        let mut c = script();
        change(&mut c);
        let mut acc = Acc::new(label, Tol::EXACT);
        acc.json(&c.tape().to_json(), want, "script");
        assert!(acc.bad > 0, "{label}: the comparison let it through");
    }
}
