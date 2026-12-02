//! policy1's proofs: the encoding sees only the frame; the weights file reads back to the same numbers and the
//! forward pass computes what it should; the committed weights fly E0.

use ngc_arena::Action;
use ngc_arena::feed::{Feed, snapshot};
use ngc_arena::perception::Perceiver;
use ngc_arena::pilot::Pilot;
use ngc_arena::policy::{Encoder, Mlp, N_ACT, N_OBS, PolicyPilot, fly};
use ngc_arena::session::{Session, SessionConfig};

/// Fly a session with the scripted pilot at 10 frames a second for `secs`, give every frame to an [`Encoder`], and
/// keep (frame text, encoding) for each decision.
fn frames_and_inputs(mut s: Session, secs: f64) -> (Vec<(String, [f32; N_OBS])>, Session) {
    let mut per = Perceiver::new(&mut s);
    let mut feed = Feed::new(3.0);
    let mut pilot = Pilot::new();
    let mut enc = Encoder::new();
    let mut out = Vec::new();
    while !s.done() && s.t() < secs {
        if s.tick.is_multiple_of(36) {
            let snap = snapshot(&mut s, &mut per);
            let (text, _) = feed.compose(&snap);
            assert!(enc.read(&text));
            let (_, x) = enc.encode().unwrap();
            let act = pilot.decide(&text);
            let a = Action::parse(&act).unwrap();
            out.push((text, x));
            feed.acknowledge(a.seq, None);
            s.apply(&a);
        }
        s.step();
    }
    (out, s)
}

/// ARENA.md F2 to F5 for this entrant: two sessions whose hidden state differs (other dice for the damage model, a
/// different fuel load below the gauge's resolution, the airframe 2 mm aside) but whose frames are the same text give
/// the same inputs, number for number. (The encoder's only inputs are `&str`; this shows that nothing else leaks in,
/// e.g. through a shared global.)
#[test]
fn the_encoding_sees_only_the_frame() {
    let a = Session::new(SessionConfig::e0(0));
    // seed 5: the same destination (5 % 5 == 0), other dice
    let mut b = Session::new(SessionConfig::e0(5));
    b.game.g.fuel = 99.7;
    b.game.h.pos.x += 0.002;
    assert_eq!(a.dest.name, b.dest.name);
    let (fa, sa) = frames_and_inputs(a, 20.0);
    let (fb, sb) = frames_and_inputs(b, 20.0);
    assert_ne!(sa.digest(), sb.digest(), "the hidden states differ");
    let same = fa.iter().zip(&fb).take_while(|(x, y)| x.0 == y.0).count();
    assert!(same >= 100, "only {same} frames were the same text");
    for (x, y) in fa.iter().zip(&fb).take(same) {
        assert_eq!(x.1.map(f32::to_bits), y.1.map(f32::to_bits));
    }
    println!("{same} identical frames gave identical inputs; digests {:016x} {:016x}", sa.digest(), sb.digest());
}

/// A two-layer network by hand: the file's format reads back and the forward pass is tanh(W1 x' + b1), W2 h + b2
/// with x' = (x - mean) / std.
#[test]
fn the_weights_file_and_the_forward_pass() {
    let dims = [N_OBS, 3, N_ACT];
    let mut b = format!(
        "NGCPOL 1\nencoding {}\nact tanh\ndims {} {} {}\ndata\n",
        ngc_arena::policy::ENCODING,
        dims[0],
        dims[1],
        dims[2]
    )
    .into_bytes();
    let mut nums: Vec<f32> = Vec::new();
    nums.extend((0..N_OBS).map(|i| i as f32 * 0.01)); // mean
    nums.extend((0..N_OBS).map(|_| 2.0)); // std
    let w1: Vec<f32> = (0..3 * N_OBS).map(|k| ((k % 7) as f32 - 3.0) * 0.01).collect();
    let b1 = [0.1f32, -0.2, 0.3];
    let w2: Vec<f32> = (0..N_ACT * 3).map(|k| (k as f32 - 10.0) * 0.05).collect();
    let b2: Vec<f32> = (0..N_ACT).map(|k| k as f32 * 0.1).collect();
    nums.extend(&w1);
    nums.extend(b1);
    nums.extend(&w2);
    nums.extend(&b2);
    for x in &nums {
        b.extend_from_slice(&x.to_le_bytes());
    }
    let m = Mlp::from_bytes(&b).unwrap();
    assert_eq!(m.weights(), 3 * N_OBS + 3 + 3 * N_ACT + N_ACT);
    let x: Vec<f32> = (0..N_OBS).map(|i| (i as f32 * 0.37).sin()).collect();
    let mut y = [0.0f32; N_ACT];
    m.forward(&x, &mut y);
    let xn: Vec<f64> = (0..N_OBS).map(|i| (x[i] as f64 - i as f64 * 0.01) / 2.0).collect();
    let h: Vec<f64> = (0..3)
        .map(|j| ((0..N_OBS).map(|i| w1[j * N_OBS + i] as f64 * xn[i]).sum::<f64>() + b1[j] as f64).tanh())
        .collect();
    for k in 0..N_ACT {
        let e = (0..3).map(|j| w2[k * 3 + j] as f64 * h[j]).sum::<f64>() + b2[k] as f64;
        assert!((y[k] as f64 - e).abs() < 1e-5, "output {k}: {} against {e}", y[k]);
    }
    // and back out
    let again = Mlp::from_bytes(&m.to_bytes(&[])).unwrap();
    assert_eq!(again.params, m.params);
    assert_eq!(again.mean, m.mean);
}

/// The committed weights land E0's first start at 30 frames a second (they are a file beside the training code).
#[test]
fn the_committed_policy_flies() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/arena-policy/weights/e0-pilot.ngcpol");
    let m = Mlp::load(path).unwrap();
    assert!(m.header.iter().any(|h| h == &format!("encoding {}", ngc_arena::policy::ENCODING)));
    let mut p = PolicyPilot::new(m);
    let f = fly(SessionConfig::e0(0), 30.0, 0.0, &mut |t| p.decide(t), &mut |_| {});
    println!("{} score {:.0} in {:.1} s, {} decisions", f.word(), f.score, f.t, f.decisions);
    assert!(f.delivered(), "{}", f.word());
}
