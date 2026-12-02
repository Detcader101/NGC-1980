//! game/js/units/infantry/animation.js. Preserve expression order and the zero-omega NaN defect.
use ngc_core::jsmath as m;
use std::collections::BTreeMap;

pub fn ease_pose(t: f64) -> f64 {
    let t = m::max(0.0, m::min(1.0, t));
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub position: f64,
    pub velocity: f64,
}

pub fn step_spring(state: &mut Spring, target: f64, omega: f64, damping: f64, dt: f64) {
    if dt <= 0.0 || !dt.is_finite() {
        return;
    }
    let y = state.position - target;
    let v = state.velocity;
    let z = m::max(0.0, m::min(1.0, damping));
    let decay = m::exp(-z * omega * dt);
    if z >= 0.9999 {
        let j = v + omega * y;
        state.position = target + (y + j * dt) * decay;
        state.velocity = (v - omega * j * dt) * decay;
    } else {
        let w = omega * (1.0 - z * z).sqrt();
        let c = m::cos(w * dt);
        let s = m::sin(w * dt) / w;
        state.position = target + (y * c + (v + z * omega * y) * s) * decay;
        state.velocity = (v * c - (z * omega * v + omega * omega * y) * s) * decay;
    }
}

pub type Track<T> = Vec<(f64, Vec<(String, T)>)>;
pub type Channels<T> = BTreeMap<String, Vec<(f64, T)>>;

pub fn compile_track<T: Clone>(track: &Track<T>) -> Channels<T> {
    let mut channels = Channels::new();
    for (at, values) in track {
        for (key, value) in values {
            channels.entry(key.clone()).or_default().push((*at, value.clone()));
        }
    }
    channels
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSample<T> {
    pub a: T,
    pub b: T,
    pub t: f64,
}

pub fn sample_channel<T: Clone>(channels: &Channels<T>, key: &str, progress: f64, initial: T) -> ChannelSample<T> {
    let p = m::max(0.0, m::min(1.0, progress));
    let mut a = initial.clone();
    let mut b = initial;
    let mut at = 0.0;
    let mut bt = 0.0;
    if let Some(keys) = channels.get(key) {
        for (t, value) in keys {
            if *t <= p {
                a = value.clone();
                b = value.clone();
                at = *t;
                bt = *t;
            } else {
                b = value.clone();
                bt = *t;
                break;
            }
        }
    }
    ChannelSample { a, b, t: if bt > at { ease_pose((p - at) / (bt - at)) } else { 0.0 } }
}

pub fn active_idle(time: f64) -> f64 {
    let cycle = ((time % 7.3) + 7.3) % 7.3;
    if cycle < 2.1 || cycle > 3.25 {
        return 0.0;
    }
    if cycle < 2.34 {
        return ease_pose((cycle - 2.1) / 0.24);
    }
    if cycle < 2.58 {
        return 1.0 - 0.16 * ease_pose((cycle - 2.34) / 0.24);
    }
    0.84 * (1.0 - ease_pose((cycle - 2.58) / 0.67))
}
