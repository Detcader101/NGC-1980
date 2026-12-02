//! An `AudioParam`'s automation on the audio thread, computed as Chrome computes it: a transcription of Chromium's
//! `AudioParamHandler` timeline (third_party/blink/renderer/modules/webaudio/audio_param_handler.cc, read from
//! chromium.googlesource.com at revision 0bb8befa5fc4e66a0f4831dd7820f98fd068e9d7, 2026-11-13), function for
//! function: `InsertEvent`, `CancelScheduledValues`, `HasSampleAccurateValues`, `ValueForContextTime`,
//! `ValuesForFrameRange(Impl)`, `HandleFirstEvent`, `IsEventCurrent`, `ClampNewEventsToCurrentTime`,
//! `HandleAllEventsInThePast`, `ProcessSetTargetFollowedByRamp`, `ProcessLinearRamp`, `ProcessExponentialRamp`,
//! `ProcessSetTarget`, `RemoveOldEvents`, `RemoveCancelledEvents`, `HasSetTargetConverged`, and
//! `audio_utilities::DiscreteTimeConstantForSampleRate`. The x86 (SSE) paths are the ones followed, lane for lane
//! in `f32`: headless Chrome on this PC is x86-64, and the A/B compares against it.
//!
//! Why not the specification's formulas ([`crate::timeline`], which the recorder keeps): Chrome's ramps are a
//! float lane sum (linear) and a double accumulator times a per-frame multiplier (exponential), its targets a float
//! recursion; they differ from `v(t)` in the last bits of a float, and an oscillator integrates its frequency's
//! difference into a phase that drifts (the first pass's swept oscillators were -77 to -84 dB from Chrome that way).
//!
//! Left out (the game never calls them; the recorder throws on them): `setValueCurveAtTime` (`kSetValueCurve`,
//! `kSetValueCurveEnd`, `ProcessSetValueCurve`) and `cancelAndHoldAtTime` (`kCancelValues`, `HandleCancelValues`,
//! `ProcessCancelValues`). Without those event types `HandleCancelValues` returns its inputs unchanged, and is
//! inlined as that.
//!
//! The event list never allocates on the audio thread: it is reserved on the game thread ([`MAX_EVENTS`]); Chrome's
//! own pruning (on every insertion and every quantum) keeps it short for a timeline driven every frame; if it were
//! ever full the oldest event is dropped and counted ([`Automation::dropped`]).
//!
//! ----
//! Transcribed from Chromium. Copyright 2022 The Chromium Authors. Use of this source code is governed by a
//! BSD-style license:
//!
//! Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
//! following conditions are met:
//!    * Redistributions of source code must retain the above copyright notice, this list of conditions and the
//!      following disclaimer.
//!    * Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the
//!      following disclaimer in the documentation and/or other materials provided with the distribution.
//!    * Neither the name of Google LLC nor the names of its contributors may be used to endorse or promote products
//!      derived from this software without specific prior written permission.
//!
//! THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED
//! WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR
//! PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
//! INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE
//! GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
//! LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
//! OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

use ngc_core::jsmath as m;

/// Events a param keeps (reserved on the game thread).
pub const MAX_EVENTS: usize = 64;
/// Chrome's render quantum.
const RQ: u64 = 128;

/// `kTimeConstantsToConverge`
const TIME_CONSTANTS_TO_CONVERGE: f32 = 10.0;
/// `kSetTargetThreshold`: `exp(-kTimeConstantsToConverge)`
const SET_TARGET_THRESHOLD: f32 = 4.539992976248485e-05;

/// `ParamEvent::Type` (the four the game uses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    SetValue,
    LinearRampToValue,
    ExponentialRampToValue,
    SetTarget,
}

/// A `ParamEvent`.
#[derive(Clone, Copy, Debug)]
pub struct Ev {
    pub ty: Ty,
    pub value: f32,
    pub time: f64,
    /// a ramp: the param's intrinsic value when it was scheduled (the implicit starting event takes it)
    pub initial_value: f32,
    /// a ramp: the context's time when it was scheduled
    pub call_time: f64,
    pub time_constant: f64,
    /// in Chrome's `new_events_` (not yet clamped to the current time)
    new: bool,
}

impl Ev {
    pub fn set_value(value: f32, time: f64) -> Ev {
        Ev { ty: Ty::SetValue, value, time, initial_value: 0.0, call_time: 0.0, time_constant: 0.0, new: false }
    }
    pub fn ramp(ty: Ty, value: f32, time: f64, initial_value: f32, call_time: f64) -> Ev {
        Ev { ty, value, time, initial_value, call_time, time_constant: 0.0, new: false }
    }
    pub fn set_target(value: f32, time: f64, time_constant: f64) -> Ev {
        Ev { ty: Ty::SetTarget, value, time, initial_value: 0.0, call_time: 0.0, time_constant, new: false }
    }
}

/// `HasSetTargetConverged`
fn has_set_target_converged(value: f32, target: f32, current_time: f64, start_time: f64, time_constant: f64) -> bool {
    if current_time > start_time + TIME_CONSTANTS_TO_CONVERGE as f64 * time_constant {
        return true;
    }
    if target == 0.0 && value.abs() < SET_TARGET_THRESHOLD {
        return true;
    }
    if target != 0.0 && (target - value).abs() < SET_TARGET_THRESHOLD * value.abs() {
        return true;
    }
    false
}

/// `audio_utilities::DiscreteTimeConstantForSampleRate`
fn discrete_time_constant_for_sample_rate(time_constant: f64, sample_rate: f64) -> f64 {
    1.0 - m::exp(-1.0 / (sample_rate * time_constant))
}

/// `IsEventCurrent`
fn is_event_current(event: &Ev, next_event: Option<&Ev>, current_frame: u64, sample_rate: f64) -> bool {
    let Some(next) = next_event else { return true };
    if next.time * sample_rate >= current_frame as f64 {
        return true;
    }
    let event_frame = event.time * sample_rate;
    event.ty == Ty::SetValue && event_frame <= current_frame as f64 && (current_frame as f64) < event_frame + 1.0
}

/// One param's events (Chrome's `events_`, with `new_events_` as a flag on each).
#[derive(Debug, Clone)]
pub struct Automation {
    pub events: Vec<Ev>,
    /// events dropped because the list was full (never, in the game)
    pub dropped: u64,
}

impl Automation {
    /// Built on the game thread.
    pub fn new() -> Automation {
        Automation { events: Vec::with_capacity(MAX_EVENTS), dropped: 0 }
    }

    fn make_room(&mut self, n: usize) {
        while !self.events.is_empty() && self.events.len() + n > self.events.capacity() {
            self.events.remove(0);
            self.dropped += 1;
        }
    }

    /// `InsertEvent` (the caller has clamped the time to the current time, as Chrome's methods do; a `SetTarget` with
    /// a time constant of 0 is a `SetValue`, as `SetTargetAtTime` makes it). `current_frame` is the context's frame.
    pub fn insert(&mut self, mut event: Ev, current_frame: u64, sample_rate: f64) {
        event.new = true;
        let insert_time = event.time;
        // prune old events
        let number_of_events = self.events.len();
        if number_of_events > 0 {
            let mut skipped = 0;
            for i in 0..number_of_events {
                let next = self.events.get(i + 1);
                if is_event_current(&self.events[i], next, current_frame, sample_rate) {
                    break;
                }
                skipped += 1;
            }
            if skipped > 0 {
                self.remove_old_events(skipped);
            }
        }
        self.make_room(2);
        if self.events.is_empty() && matches!(event.ty, Ty::LinearRampToValue | Ty::ExponentialRampToValue) {
            let mut e = Ev::set_value(event.initial_value, current_frame as f64 / sample_rate);
            e.new = true;
            self.events.insert(0, e);
        }
        if self.events.is_empty() {
            self.events.push(event);
            return;
        }
        let mut insertion_idx = self.events.len();
        if self.events[insertion_idx - 1].time > insert_time {
            // std::upper_bound: the first event whose time is greater
            insertion_idx = self.events.partition_point(|e| e.time <= insert_time);
        }
        self.events.insert(insertion_idx, event);
    }

    /// `CancelScheduledValues` (time already clamped to the current time).
    pub fn cancel_scheduled_values(&mut self, cancel_time: f64) {
        if let Some(i) = self.events.iter().position(|e| e.time >= cancel_time) {
            self.events.truncate(i);
        }
    }

    /// `RemoveOldEvents`: always leaves at least one event.
    fn remove_old_events(&mut self, event_count: usize) {
        let n = self.events.len();
        if n > 1 {
            let to_remove = event_count.min(n - 1);
            self.events.drain(..to_remove);
        }
    }

    /// `HasSampleAccurateValues`, without the connections (the caller adds them).
    pub fn has_sample_accurate_values(&self, current_frame: u64, sample_rate: f64) -> bool {
        let n_events = self.events.len();
        if n_events == 0 {
            return false;
        }
        let e0 = &self.events[0];
        let quantum_end = (current_frame + RQ) as f64 / sample_rate;
        if e0.time > quantum_end && matches!(e0.ty, Ty::SetTarget | Ty::SetValue) {
            return false;
        }
        if n_events >= 2 {
            return true;
        }
        match e0.ty {
            Ty::SetTarget => e0.time <= quantum_end,
            // `!(time < current)`: NaN-free times, so `>=`
            _ => e0.time >= current_frame as f64 / sample_rate,
        }
    }

    /// `ValueForContextTime`: the k-rate value (one frame, control rate = sample rate / 128); `None` when the timeline
    /// has nothing to say (no events, or the first is still to come).
    pub fn value_for_context_time(
        &mut self,
        current_frame: u64,
        sample_rate: f64,
        default_value: f32,
        min_value: f32,
        max_value: f32,
    ) -> Option<f32> {
        if self.events.is_empty() || (current_frame as f64 / sample_rate) < self.events[0].time {
            return None;
        }
        let mut value = [0.0f32];
        let control_rate = sample_rate / RQ as f64;
        Some(self.values_for_frame_range(
            current_frame,
            current_frame + 1,
            default_value,
            &mut value,
            sample_rate,
            control_rate,
            min_value,
            max_value,
        ))
    }

    /// `ValuesForFrameRange`: the values for `[start_frame, end_frame)`, clamped to the nominal range; returns the
    /// last.
    #[allow(clippy::too_many_arguments)]
    pub fn values_for_frame_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
        default_value: f32,
        values: &mut [f32],
        sample_rate: f64,
        control_rate: f64,
        min_value: f32,
        max_value: f32,
    ) -> f32 {
        self.values_for_frame_range_impl(start_frame, end_frame, default_value, values, sample_rate, control_rate);
        for v in values.iter_mut() {
            *v = vclip(*v, min_value, max_value);
        }
        *values.last().unwrap()
    }

    /// `ClampNewEventsToCurrentTime` (a stable insertion sort: no allocation)
    fn clamp_new_events_to_current_time(&mut self, current_time: f64) {
        let mut clamped = false;
        for e in self.events.iter_mut() {
            if e.new && e.time < current_time {
                e.time = current_time;
                clamped = true;
            }
            e.new = false;
        }
        if clamped {
            for i in 1..self.events.len() {
                let mut j = i;
                while j > 0 && self.events[j].time < self.events[j - 1].time {
                    self.events.swap(j, j - 1);
                    j -= 1;
                }
            }
        }
    }

    /// `HandleAllEventsInThePast`
    fn handle_all_events_in_the_past(
        &mut self,
        current_time: f64,
        sample_rate: f64,
        default_value: &mut f32,
        values: &mut [f32],
    ) -> bool {
        let last = *self.events.last().unwrap();
        if last.time + 1.5 * RQ as f64 / sample_rate < current_time {
            if last.ty == Ty::SetTarget {
                if has_set_target_converged(*default_value, last.value, current_time, last.time, last.time_constant) {
                    *default_value = last.value;
                } else {
                    return false;
                }
            }
            values.fill(*default_value);
            let n = self.events.len();
            self.remove_old_events(n);
            return true;
        }
        false
    }

    /// `HandleFirstEvent`: returns (current frame, write index).
    fn handle_first_event(
        &self,
        values: &mut [f32],
        default_value: f32,
        start_frame: u64,
        end_frame: u64,
        sample_rate: f64,
        mut current_frame: u64,
        mut write_index: usize,
    ) -> (u64, usize) {
        let first_event_time = self.events[0].time;
        if first_event_time > start_frame as f64 / sample_rate {
            let mut fill_to_end_frame = end_frame;
            let first_event_frame = (first_event_time * sample_rate).ceil();
            if end_frame as f64 > first_event_frame {
                fill_to_end_frame = first_event_frame as u64;
            }
            let fill_to_frame = ((fill_to_end_frame - start_frame) as usize).min(values.len());
            values[write_index..fill_to_frame].fill(default_value);
            write_index = fill_to_frame;
            current_frame += fill_to_frame as u64;
        }
        (current_frame, write_index)
    }

    /// `ProcessSetTargetFollowedByRamp`
    fn process_set_target_followed_by_ramp(
        &mut self,
        event_index: usize,
        next_event_type: Option<Ty>,
        current_frame: u64,
        sample_rate: f64,
        control_rate: f64,
        value: &mut f32,
    ) {
        let event = self.events[event_index];
        if event.ty == Ty::SetTarget
            && matches!(next_event_type, Some(Ty::LinearRampToValue | Ty::ExponentialRampToValue))
        {
            if (2.0 * sample_rate * event.time - 2.0 * current_frame as f64 + 1.0).abs() <= 1.0 {
                *value = (event.value as f64
                    + (*value - event.value) as f64
                        * m::exp(-(current_frame as f64 / sample_rate - event.time) / event.time_constant))
                    as f32;
            } else {
                let dtc = discrete_time_constant_for_sample_rate(event.time_constant, control_rate) as f32;
                *value += (event.value - *value) * dtc;
            }
            self.events[event_index] = Ev::set_value(*value, current_frame as f64 / sample_rate);
        }
    }

    /// `ValuesForFrameRangeImpl`
    fn values_for_frame_range_impl(
        &mut self,
        start_frame: u64,
        end_frame: u64,
        mut default_value: f32,
        values: &mut [f32],
        sample_rate: f64,
        control_rate: f64,
    ) {
        if self.events.is_empty() || (end_frame as f64 / sample_rate <= self.events[0].time) {
            values.fill(default_value);
            return;
        }
        let number_of_events = self.events.len();
        if self.events.iter().any(|e| e.new) {
            self.clamp_new_events_to_current_time(start_frame as f64 / sample_rate);
        }
        let current_time = start_frame as f64 / sample_rate;
        if self.handle_all_events_in_the_past(current_time, sample_rate, &mut default_value, values) {
            return;
        }
        let (mut current_frame, mut write_index) =
            self.handle_first_event(values, default_value, start_frame, end_frame, sample_rate, start_frame, 0);
        let mut value = default_value;
        let mut skipped_event_count = 0;
        let mut i = 0;
        while i < number_of_events && write_index < values.len() {
            let next_event = if i < number_of_events - 1 { Some(self.events[i + 1]) } else { None };
            if !is_event_current(&self.events[i], next_event.as_ref(), current_frame, sample_rate) {
                skipped_event_count += 1;
                i += 1;
                continue;
            }
            let next_event_type = next_event.map(|e| e.ty);
            self.process_set_target_followed_by_ramp(
                i,
                next_event_type,
                current_frame,
                sample_rate,
                control_rate,
                &mut value,
            );
            let event = self.events[i];
            let value1 = event.value;
            let time1 = event.time;
            // HandleCancelValues (no kCancelValues events here): unchanged
            let (value2, time2) = match next_event {
                Some(n) => (n.value, n.time),
                None => (value1, end_frame as f64 / sample_rate + 1.0),
            };
            let fill_to_end_frame =
                if end_frame as f64 > time2 * sample_rate { (time2 * sample_rate).ceil() as u64 } else { end_frame };
            let fill_to_frame = ((fill_to_end_frame - start_frame) as usize).min(values.len());
            match next_event_type {
                Some(Ty::LinearRampToValue) => {
                    (current_frame, value, write_index) = process_linear_ramp(
                        fill_to_frame,
                        time1,
                        time2,
                        value1,
                        value2,
                        sample_rate,
                        values,
                        current_frame,
                        value,
                        write_index,
                    );
                }
                Some(Ty::ExponentialRampToValue) => {
                    (current_frame, value, write_index) = process_exponential_ramp(
                        fill_to_frame,
                        time1,
                        time2,
                        value1,
                        value2,
                        sample_rate,
                        values,
                        current_frame,
                        value,
                        write_index,
                    );
                }
                _ => match event.ty {
                    Ty::SetValue | Ty::LinearRampToValue | Ty::ExponentialRampToValue => {
                        current_frame = fill_to_end_frame;
                        value = event.value;
                        values[write_index..fill_to_frame].fill(value);
                        write_index = fill_to_frame;
                    }
                    Ty::SetTarget => {
                        (current_frame, value, write_index) = process_set_target(
                            fill_to_frame,
                            time1,
                            value1,
                            sample_rate,
                            control_rate,
                            fill_to_end_frame,
                            &event,
                            values,
                            current_frame,
                            value,
                            write_index,
                        );
                    }
                },
            }
            i += 1;
        }
        if skipped_event_count > 0 {
            self.remove_old_events(skipped_event_count);
        }
        values[write_index..].fill(value);
    }
}

impl Default for Automation {
    fn default() -> Automation {
        Automation::new()
    }
}

/// `vector_math::Vclip` (SSE `max(min(x, hi), lo)`)
#[inline]
fn vclip(x: f32, lo: f32, hi: f32) -> f32 {
    let a = if x < hi { x } else { hi };
    if a > lo { a } else { lo }
}

/// `ProcessLinearRamp` (x86): four frames at a time in float lanes, the rest serially.
#[allow(clippy::too_many_arguments)]
fn process_linear_ramp(
    fill_to_frame: usize,
    time1: f64,
    time2: f64,
    value1: f32,
    value2: f32,
    sample_rate: f64,
    values: &mut [f32],
    mut current_frame: u64,
    mut value: f32,
    mut write_index: usize,
) -> (u64, f32, usize) {
    let delta_time = time2 - time1;
    let k: f32 = if delta_time <= f32::MIN_POSITIVE as f64 { 0.0 } else { (1.0 / delta_time) as f32 };
    let value_delta = value2 - value1;
    if fill_to_frame > write_index {
        let inv = (1.0 / sample_rate) as f32;
        let base = (current_frame as f64 / sample_rate - time1) as f32;
        let kd = k * value_delta;
        let mut v_value = [0.0f32; 4];
        for (lane, v) in v_value.iter_mut().enumerate() {
            *v = (inv * lane as f32 + base) * kd + value1;
        }
        let v_inc = (4.0 / sample_rate * k as f64 * value_delta as f64) as f32;
        let fill_to_frame_trunc = write_index + ((fill_to_frame - write_index) / 4) * 4;
        current_frame += (fill_to_frame_trunc - write_index) as u64;
        while write_index < fill_to_frame_trunc {
            values[write_index..write_index + 4].copy_from_slice(&v_value);
            for v in v_value.iter_mut() {
                *v += v_inc;
            }
            write_index += 4;
        }
    }
    if write_index >= 1 {
        value = values[write_index - 1];
    }
    for v in values[write_index..fill_to_frame].iter_mut() {
        let x = ((current_frame as f64 / sample_rate - time1) * k as f64) as f32;
        value = value1 + x * value_delta;
        current_frame += 1;
        *v = value;
    }
    (current_frame, value, fill_to_frame)
}

/// `ProcessExponentialRamp`: a double accumulator times the per-frame multiplier.
#[allow(clippy::too_many_arguments)]
fn process_exponential_ramp(
    fill_to_frame: usize,
    time1: f64,
    time2: f64,
    value1: f32,
    value2: f32,
    sample_rate: f64,
    values: &mut [f32],
    mut current_frame: u64,
    _value: f32,
    mut write_index: usize,
) -> (u64, f32, usize) {
    let mut value: f32;
    if value1 * value2 <= 0.0 || time1 >= time2 {
        value = value1;
        values[write_index..fill_to_frame].fill(value);
        write_index = fill_to_frame;
    } else {
        let delta_time = time2 - time1;
        let num_sample_frames = delta_time * sample_rate;
        let multiplier = m::pow((value2 / value1) as f64, 1.0 / num_sample_frames);
        value = (value1 as f64
            * m::pow(value2 as f64 / value1 as f64, (current_frame as f64 / sample_rate - time1) / delta_time))
            as f32;
        let mut accumulator = value as f64;
        for v in values[write_index..fill_to_frame].iter_mut() {
            value = accumulator as f32;
            accumulator *= multiplier;
            current_frame += 1;
            *v = value;
        }
        write_index = fill_to_frame;
        if current_frame as f64 > time2 * sample_rate - 0.5 {
            value = value2;
        }
    }
    (current_frame, value, write_index)
}

/// `ProcessSetTarget` (x86): the value carried from the last frame, four frames at a time.
#[allow(clippy::too_many_arguments)]
fn process_set_target(
    fill_to_frame: usize,
    time1: f64,
    value1: f32,
    sample_rate: f64,
    control_rate: f64,
    fill_to_end_frame: u64,
    event: &Ev,
    values: &mut [f32],
    mut current_frame: u64,
    mut value: f32,
    mut write_index: usize,
) -> (u64, f32, usize) {
    let target = value1;
    let time_constant = event.time_constant as f32;
    let discrete_time_constant = discrete_time_constant_for_sample_rate(time_constant as f64, control_rate) as f32;
    let ramp_start_frame = time1 * sample_rate;
    let cf = current_frame as f64;
    if ramp_start_frame <= cf && cf < ramp_start_frame + 1.0 {
        value = (target as f64 + (value - target) as f64 * m::exp(-(cf / sample_rate - time1) / time_constant as f64))
            as f32;
    } else {
        value += (target - value) * discrete_time_constant;
    }
    if has_set_target_converged(value, target, cf / sample_rate, time1, time_constant as f64) {
        current_frame += (fill_to_frame - write_index) as u64;
        values[write_index..fill_to_frame].fill(target);
        write_index = fill_to_frame;
    } else {
        if fill_to_frame > write_index {
            let c0 = discrete_time_constant;
            let c1 = c0 * (2.0 - c0);
            let c2 = c0 * ((c0 - 3.0) * c0 + 3.0);
            let c3 = c0 * (c0 * ((4.0 - c0) * c0 - 6.0) + 4.0);
            let v_c = [0.0, c0, c1, c2];
            let fill_to_frame_trunc = write_index + ((fill_to_frame - write_index) / 4) * 4;
            while write_index < fill_to_frame_trunc {
                let delta = target - value;
                for k in 0..4 {
                    values[write_index + k] = value + delta * v_c[k];
                }
                value += delta * c3;
                write_index += 4;
            }
        }
        for v in values[write_index..fill_to_frame].iter_mut() {
            *v = value;
            value += (target - value) * discrete_time_constant;
        }
        write_index = fill_to_frame;
        if write_index >= 1 {
            value = values[write_index - 1];
        }
        current_frame = fill_to_end_frame;
    }
    (current_frame, value, write_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(a: &mut Automation, frame: u64, cur: &mut f32, sr: f64) -> [f32; 128] {
        let mut v = [0.0f32; 128];
        *cur = a.values_for_frame_range(frame, frame + 128, *cur, &mut v, sr, sr, -1e9, 1e9);
        v
    }

    #[test]
    fn set_target_follows_the_formula() {
        let sr = 48000.0;
        let mut a = Automation::new();
        a.insert(Ev::set_value(0.0, 0.0), 0, sr);
        a.insert(Ev::set_target(1.0, 0.0, 0.05), 0, sr);
        let mut cur = 0.0;
        let mut worst = 0.0f64;
        for q in 0..40u64 {
            let v = run(&mut a, q * 128, &mut cur, sr);
            for (i, x) in v.iter().enumerate() {
                let t = (q * 128 + i as u64) as f64 / sr;
                worst = worst.max((*x as f64 - (1.0 - (-t / 0.05).exp())).abs());
            }
        }
        assert!(worst < 1e-5, "worst {worst}");
    }

    #[test]
    fn ramps_reach_their_ends() {
        let sr = 48000.0;
        let mut a = Automation::new();
        a.insert(Ev::set_value(1.0, 0.0), 0, sr);
        a.insert(Ev::ramp(Ty::LinearRampToValue, 3.0, 0.01, 1.0, 0.0), 0, sr);
        a.insert(Ev::ramp(Ty::ExponentialRampToValue, 0.5, 0.02, 1.0, 0.0), 0, sr);
        let mut cur = 1.0;
        let mut all = Vec::new();
        for q in 0..10u64 {
            all.extend_from_slice(&run(&mut a, q * 128, &mut cur, sr));
        }
        assert!((all[240] - 2.0).abs() < 1e-4, "{}", all[240]);
        assert!((all[480] - 3.0).abs() < 1e-4, "{}", all[480]);
        let mid = 3.0f64 * (0.5f64 / 3.0).powf(0.5);
        assert!((all[720] as f64 - mid).abs() < 1e-4, "{}", all[720]);
        assert_eq!(all[1200], 0.5);
    }

    #[test]
    fn a_ramp_with_nothing_before_starts_from_the_intrinsic_value() {
        let sr = 48000.0;
        let mut a = Automation::new();
        a.insert(Ev::ramp(Ty::LinearRampToValue, 2.0, 256.0 / sr, 1.0, 0.0), 0, sr);
        assert_eq!(a.events.len(), 2);
        assert_eq!(a.events[0].ty, Ty::SetValue);
        let mut cur = 1.0;
        let v = run(&mut a, 0, &mut cur, sr);
        assert_eq!(v[0], 1.0);
        assert!((v[64] - 1.25).abs() < 1e-6);
    }
}
