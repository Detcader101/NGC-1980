//! The `AudioParam` automation timeline, as the Web Audio specification defines it (§ 1.6.2 Methods, § 1.6.3
//! Computation of Value; the text was read from the editor's draft, "Web Audio API 1.1", while this was written).
//!
//! - `setValueAtTime(v, T0)`: `v` from `T0` until the next event (a following ramp starts from it).
//! - `linearRampToValueAtTime(V1, T1)`: `V0 + (V1 - V0) (t - T0) / (T1 - T0)` for `T0 <= t < T1`, `(T0, V0)` being the
//!   previous event's time and value; `V1` from `T1` on.
//! - `exponentialRampToValueAtTime(V1, T1)`: `V0 (V1 / V0)^((t - T0) / (T1 - T0))`; when `V0` is zero or `V0` and `V1`
//!   have opposite signs the value stays `V0` until `T1`.
//! - A ramp with no event before it behaves as if `setValueAtTime(current value, currentTime)` had been called first.
//! - A ramp after a `SetTarget`: if the target had not started when the ramp was scheduled, the ramp replaces it
//!   (`T0` = the target's start, `V0` = the value just before it); otherwise `T0` is the time the ramp was scheduled
//!   and `V0` the target's value then. A target once replaced stays replaced: a later ramp scheduled between it and
//!   the ramp that replaced it also starts from (the target's time, the value before it). The specification does not
//!   say what happens then; this is what Chrome does (measured with tools/audio-ab.mjs, tape `gain-automation`).
//! - `setTargetAtTime(V1, T0, tau)`: `V1 + (V0 - V1) e^(-(t - T0) / tau)` from `T0` until the next event, `V0` being
//!   the value at `T0`; `tau = 0` jumps to `V1`.
//! - An event at the same time as others goes after them. Times before currentTime are clamped to it (by the caller,
//!   [`crate::AudioCtx`], which knows the time).
//! - `cancelScheduledValues(T)` removes the events at or after `T`: the value is again what the remaining events give
//!   (a ramp in progress is undone, as the specification says).
//!
//! Values and time constants are `float` in the IDL: the caller rounds them to `f32` ([`ngc_core::jsmath::fround`])
//! as a browser does; the arithmetic here is in doubles. Chrome computes the same curves in floats (and the
//! exponential approach as a per-sample recursion): the difference is in the last bits of a float.
//!
//! A timeline driven every frame (`setTargetAtTime` at 60 Hz) would grow without end: [`Timeline::prune`] drops the
//! events that can no longer change a value at or after a given time, keeping each `SetTarget`'s starting value. The
//! values it gives are the values the whole list would give.

use ngc_core::jsmath as m;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    /// `setValueAtTime`
    Set,
    /// `linearRampToValueAtTime`
    Linear,
    /// `exponentialRampToValueAtTime`
    Exp,
    /// `setTargetAtTime`
    Target,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub kind: EventKind,
    /// the value (the target for `Target`)
    pub v: f64,
    /// the event's time: the start for `Set` / `Target`, the end for a ramp
    pub t: f64,
    /// `Target`: the time constant
    pub tc: f64,
    /// a ramp: the context's time when it was scheduled
    pub at: f64,
    /// `Target`: its starting value, once [`Timeline::prune`] has dropped the events before it
    pub v0: Option<f64>,
    /// `Target`: a ramp scheduled right after it before it started has replaced it (see the module's notes)
    pub replaced: bool,
}

impl Event {
    pub fn set(v: f64, t: f64) -> Event {
        Event { kind: EventKind::Set, v, t, tc: 0.0, at: 0.0, v0: None, replaced: false }
    }
    pub fn ramp(kind: EventKind, v: f64, t: f64, at: f64) -> Event {
        Event { kind, v, t, tc: 0.0, at, v0: None, replaced: false }
    }
    pub fn target(v: f64, t: f64, tc: f64) -> Event {
        Event { kind: EventKind::Target, v, t, tc, at: 0.0, v0: None, replaced: false }
    }
    fn is_ramp(&self) -> bool {
        matches!(self.kind, EventKind::Linear | EventKind::Exp)
    }
}

#[derive(Clone, Copy, Debug)]
enum Seg {
    Const(f64),
    Target { v0: f64, t0: f64, target: f64, tc: f64 },
}

impl Seg {
    #[inline]
    fn at(&self, t: f64) -> f64 {
        match *self {
            Seg::Const(v) => v,
            Seg::Target { v0, t0, target, tc } => {
                if tc == 0.0 {
                    target
                } else {
                    target + (v0 - target) * m::exp(-((t - t0) / tc))
                }
            }
        }
    }
}

/// One `AudioParam`'s automation: its default value and its events, in time order.
#[derive(Clone, Debug)]
pub struct Timeline {
    pub default: f64,
    pub events: Vec<Event>,
}

impl Timeline {
    pub fn new(default: f64) -> Timeline {
        Timeline { default, events: Vec::new() }
    }
    pub fn with_capacity(default: f64, n: usize) -> Timeline {
        Timeline { default, events: Vec::with_capacity(n) }
    }

    /// Insert after the events at the same time, before the later ones.
    pub fn insert(&mut self, e: Event) {
        self.insert_at(e);
    }
    fn insert_at(&mut self, e: Event) -> usize {
        let mut i = self.events.len();
        while i > 0 && self.events[i - 1].t > e.t {
            i -= 1;
        }
        self.events.insert(i, e);
        i
    }

    /// A ramp, as the method schedules it: with no event before it, first `setValueAtTime(value now, now)`.
    pub fn insert_ramp(&mut self, kind: EventKind, v: f64, t: f64, now: f64) {
        if self.events.is_empty() {
            let v_now = self.value_at(now);
            self.insert(Event::set(v_now, now));
        }
        let i = self.insert_at(Event::ramp(kind, v, t, now));
        if i > 0 && self.events[i - 1].kind == EventKind::Target && now <= self.events[i - 1].t {
            self.events[i - 1].replaced = true;
        }
    }

    /// `cancelScheduledValues(t)` (`t` already clamped to currentTime).
    pub fn cancel(&mut self, t: f64) {
        self.events.retain(|e| e.t < t);
    }

    /// The intrinsic value at time `t` (before clamping to the nominal range and before any connected input).
    pub fn value_at(&self, t: f64) -> f64 {
        walk(self.default, &self.events, t)
    }

    /// True when the value cannot change after `t` (no event after `t`, and no target still approaching).
    pub fn settled_after(&self, t: f64) -> bool {
        match self.events.last() {
            None => true,
            Some(e) if e.t > t => false,
            Some(e) => e.kind != EventKind::Target || e.tc == 0.0,
        }
    }

    /// Drop the events that cannot change a value at or after `t`: everything before the last `Set` / `Target` that
    /// has started by `t` (a `Target` keeps its starting value). Values at or after `t` are unchanged.
    pub fn prune(&mut self, t: f64) {
        let mut keep = 0;
        for (i, e) in self.events.iter().enumerate().skip(1) {
            if e.t > t {
                break;
            }
            if !e.is_ramp() {
                keep = i;
            }
        }
        if keep == 0 {
            return;
        }
        if self.events[keep].kind == EventKind::Target && self.events[keep].v0.is_none() {
            let te = self.events[keep].t;
            let v0 = walk(self.default, &self.events[..keep], te);
            self.events[keep].v0 = Some(v0);
        }
        self.events.drain(..keep);
    }
}

/// The value the events `ev` (in time order) give at `t`, starting from `default`.
fn walk(default: f64, ev: &[Event], t: f64) -> f64 {
    let mut seg = Seg::Const(default);
    let mut last_t = 0.0;
    let mut i = 0;
    while i < ev.len() {
        let e = &ev[i];
        if e.is_ramp() {
            let (t0, v0) = match seg {
                Seg::Target { t0: ts, .. } if e.at > ts => (e.at, seg.at(e.at)),
                Seg::Target { t0: ts, v0, .. } => (ts, v0),
                Seg::Const(v) => (last_t, v),
            };
            if t < e.t {
                if t < t0 {
                    return seg.at(t);
                }
                return ramp_value(e.kind, t0, v0, e.t, e.v, t);
            }
            seg = Seg::Const(e.v);
            last_t = e.t;
        } else {
            if t < e.t {
                return seg.at(t);
            }
            let start = e.v0.unwrap_or_else(|| seg.at(e.t));
            seg = if e.kind == EventKind::Set {
                Seg::Const(e.v)
            } else if e.replaced {
                Seg::Const(start)
            } else {
                Seg::Target { v0: start, t0: e.t, target: e.v, tc: e.tc }
            };
            last_t = e.t;
        }
        i += 1;
    }
    seg.at(t)
}

#[inline]
fn ramp_value(kind: EventKind, t0: f64, v0: f64, t1: f64, v1: f64, t: f64) -> f64 {
    if kind == EventKind::Linear {
        v0 + (v1 - v0) * ((t - t0) / (t1 - t0))
    } else if v0 == 0.0 || (v0 > 0.0) != (v1 > 0.0) {
        v0
    } else {
        v0 * m::pow(v1 / v0, (t - t0) / (t1 - t0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_shapes() {
        let mut p = Timeline::new(1.0);
        assert_eq!(p.value_at(0.5), 1.0);
        p.insert(Event::set(0.2, 0.0));
        p.insert(Event::set(0.3, 0.1));
        p.insert_ramp(EventKind::Linear, 1.0, 0.3, 0.0);
        assert!((p.value_at(0.2) - 0.65).abs() < 1e-12);
        p.insert(Event::target(0.5, 0.3, 0.1));
        let v = p.value_at(0.4);
        assert!((v - (0.5 + 0.5 * (-1.0f64).exp())).abs() < 1e-12, "{v}");
        p.insert_ramp(EventKind::Exp, 0.05, 0.7, 0.5);
        // the ramp was scheduled at 0.5, after the target started: it starts from the target's value at 0.5
        let v05 = 0.5 + 0.5 * (-2.0f64).exp();
        assert!((p.value_at(0.5) - v05).abs() < 1e-12);
        assert!((p.value_at(0.6) - v05 * (0.05 / v05).powf(0.5)).abs() < 1e-12);
        assert_eq!(p.value_at(0.9), 0.05);
    }

    #[test]
    fn a_ramp_replaces_a_target_not_yet_started() {
        let mut p = Timeline::new(0.0);
        p.insert(Event::set(1.0, 0.0));
        p.insert(Event::target(0.0, 1.0, 0.1));
        p.insert_ramp(EventKind::Linear, 3.0, 2.0, 0.5);
        assert_eq!(p.value_at(1.0), 1.0);
        assert_eq!(p.value_at(1.5), 2.0);
    }

    #[test]
    fn pruning_keeps_the_values() {
        let mut full = Timeline::new(0.0);
        let mut pruned = Timeline::new(0.0);
        let mut t = 0.0;
        for k in 0..200 {
            let target = (k as f64 * 0.37).sin() * 3.0 + 4.0;
            let e = if k % 17 == 5 { Event::set(target, t) } else { Event::target(target, t, 0.06) };
            full.insert(e);
            pruned.insert(e);
            if k % 23 == 7 {
                full.insert_ramp(EventKind::Exp, target * 0.5, t + 0.05, t);
                pruned.insert_ramp(EventKind::Exp, target * 0.5, t + 0.05, t);
            }
            for s in 0..6 {
                let ts = t + s as f64 * 0.016 / 6.0;
                pruned.prune(ts);
                let (a, b) = (full.value_at(ts), pruned.value_at(ts));
                assert!((a - b).abs() <= 1e-12 * a.abs().max(1.0), "step {k}.{s}: {a} vs {b}");
            }
            t += 0.016;
        }
        assert!(pruned.events.len() <= 3, "{} events left", pruned.events.len());
    }

    #[test]
    fn cancel_undoes_a_ramp_in_progress() {
        let mut p = Timeline::new(0.0);
        p.insert(Event::set(1.0, 0.0));
        p.insert_ramp(EventKind::Linear, 2.0, 1.0, 0.0);
        p.cancel(0.5);
        assert_eq!(p.value_at(0.75), 1.0);
    }
}
