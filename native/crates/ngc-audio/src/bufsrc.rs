//! `AudioBufferSourceNode`, as Chrome plays it: a transcription of Chromium's `AudioBufferSourceHandler`
//! (`StartSource`, `ClampGrainParameters`, `SetBuffer`, `SetLoop` / `SetLoopStart` / `SetLoopEnd`,
//! `UpdateEffectiveLoopPoints` with `TimeToFloatingSampleFrame`, `ComputePlaybackRate`, `Process`,
//! `RenderFromBuffer`, `ProcessFastPath`, `ProcessInterpolatedPath`, `RenderSilenceAndFinish`) and of
//! `AudioScheduledSourceHandler::UpdateSchedulingInfo`, modules/webaudio/audio_buffer_source_handler.cc and
//! audio_scheduled_source_handler.cc at tag 156.0.8078.47 (1d17a2e2ee147bb7d6ae2ab6abdb3a2510c17775, the A/B's Chrome;
//! main 0bb8befa differs only in initialisers), read from chromium.googlesource.com, 2026-11-13.
//!
//! What it changes from the specification's playback algorithm the first pass followed: a start at a time between two
//! frames begins on the next frame **with the read position advanced by the fraction skipped** (`start_time_offset`):
//! the buffer is then read between its samples, linearly interpolated (in double) for the whole sound; on white noise
//! this changes every sample (the airlift's chutes, heard late by `d / 340` s, were -4.9 dB from Chrome); a start offset
//! is rounded to a frame only at playback rate 1 and detune 0 (`TimeToSampleFrame`), else kept fractional; the loop
//! points are floating frames; the last sample extrapolates from the two before it; a given duration counts buffer
//! frames played.
//!
//! ----
//! Transcribed from Chromium. Copyright 2012 The Chromium Authors (and Google Inc.). Use of this source code is
//! governed by a BSD-style license: the BSD-3-Clause text is in [`crate::automation`].

use crate::render::{AudioBufferData, ParamState, QUANTUM, Sched};
use ngc_core::jsmath as m;
use std::sync::Arc;

/// `kMaxRate`
const MAX_RATE: f64 = 1024.0;
/// `kDefaultGrainDuration` (s)
const DEFAULT_GRAIN_DURATION: f64 = 0.020;

/// `TimeToFloatingSampleFrame`: the frame, snapped to the nearest whole frame within 10 ulps.
fn time_to_floating_sample_frame(time: f64, sample_rate: f64) -> f64 {
    let frame = time * sample_rate;
    let round_frame = frame.round();
    let tolerance = m::max(round_frame, 1.0) * (10.0 * f64::EPSILON);
    if (frame - round_frame).abs() <= tolerance { round_frame } else { frame }
}

/// `audio_utilities::TimeToSampleFrame(t, rate, kRoundToNearest)`
fn time_to_sample_frame_nearest(t: f64, sr: f64) -> f64 {
    ((t * sr * 1024.0).round() / 1024.0).round()
}

/// `ClampTo<float>(double)`
fn clamp_to_float(v: f64) -> f32 {
    if v >= f32::MAX as f64 {
        f32::MAX
    } else if v <= -(f32::MAX as f64) {
        -f32::MAX
    } else {
        v as f32
    }
}

/// `AudioBufferSourceNode`'s state.
pub struct BufSrc {
    pub sched: Sched,
    /// `start_time_` (s), clamped to the context's time when `start` was called
    pub start_time: f64,
    pub buffer: Option<Arc<AudioBufferData>>,
    pub looping: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    virtual_loop_start_frame: f64,
    virtual_loop_end_frame: f64,
    virtual_read_index: f64,
    buffer_played_frames: f64,
    is_grain: bool,
    grain_offset: f64,
    grain_duration: f64,
    is_duration_given: bool,
    /// the source has played its first quantum (`SCHEDULED_STATE` -> `PLAYING_STATE`)
    playing: bool,
}

impl Default for BufSrc {
    fn default() -> BufSrc {
        BufSrc {
            sched: Sched::default(),
            start_time: 0.0,
            buffer: None,
            looping: false,
            loop_start: 0.0,
            loop_end: 0.0,
            virtual_loop_start_frame: 0.0,
            virtual_loop_end_frame: 0.0,
            virtual_read_index: 0.0,
            buffer_played_frames: 0.0,
            is_grain: false,
            grain_offset: 0.0,
            grain_duration: DEFAULT_GRAIN_DURATION,
            is_duration_given: false,
            playing: false,
        }
    }
}

impl BufSrc {
    /// `SetBuffer`. `rate_one`: `playbackRate.value == 1 && detune.value == 0` now.
    pub fn set_buffer(&mut self, buffer: Option<Arc<AudioBufferData>>, rate_one: bool) {
        self.buffer = buffer;
        if self.buffer.is_some() && self.is_grain {
            self.clamp_grain_parameters(rate_one);
        }
        self.update_effective_loop_points();
        self.virtual_read_index = 0.0;
        self.buffer_played_frames = 0.0;
    }
    pub fn set_loop(&mut self, on: bool) {
        self.looping = on;
        self.update_effective_loop_points();
    }
    pub fn set_loop_start(&mut self, t: f64) {
        self.loop_start = t;
        self.update_effective_loop_points();
    }
    pub fn set_loop_end(&mut self, t: f64) {
        self.loop_end = t;
        self.update_effective_loop_points();
    }

    /// `start(when)` (no offset: not a grain) or `StartSource(when, offset, duration)`; `start_time` is `when`
    /// clamped to the context's time, already in [`BufSrc::sched`].
    pub fn start(&mut self, start_time: f64, offset: Option<f64>, duration: Option<f64>, rate_one: bool) {
        self.start_time = start_time;
        let Some(offset) = offset else { return };
        let buffer_duration = self.buffer.as_ref().map_or(0.0, |b| b.length as f64 / b.sample_rate);
        self.is_duration_given = duration.is_some();
        self.is_grain = true;
        self.grain_offset = offset;
        self.grain_duration = duration.unwrap_or(buffer_duration);
        if self.buffer.is_some() {
            self.clamp_grain_parameters(rate_one);
        }
    }

    /// `ClampGrainParameters`
    fn clamp_grain_parameters(&mut self, rate_one: bool) {
        let b = self.buffer.as_ref().unwrap();
        let buffer_duration = b.length as f64 / b.sample_rate;
        self.grain_offset = self.grain_offset.clamp(0.0, buffer_duration);
        self.grain_duration = if !self.is_duration_given { f64::INFINITY } else { m::max(self.grain_duration, 0.0) };
        self.virtual_read_index = if rate_one {
            time_to_sample_frame_nearest(self.grain_offset, b.sample_rate)
        } else {
            self.grain_offset * b.sample_rate
        };
    }

    /// `UpdateEffectiveLoopPoints`
    fn update_effective_loop_points(&mut self) {
        let Some(b) = self.buffer.as_ref() else {
            self.virtual_loop_start_frame = 0.0;
            self.virtual_loop_end_frame = 0.0;
            return;
        };
        let buffer_duration = b.length as f64 / b.sample_rate;
        let buffer_length = b.length as f64;
        self.virtual_loop_start_frame = 0.0;
        self.virtual_loop_end_frame = buffer_length;
        if !self.looping {
            return;
        }
        let start = self.loop_start.clamp(0.0, buffer_duration);
        let end = if self.loop_end == 0.0 { buffer_duration } else { self.loop_end.clamp(0.0, buffer_duration) };
        if start < end {
            if start > 0.0 {
                self.virtual_loop_start_frame = time_to_floating_sample_frame(start, b.sample_rate);
            }
            if end < buffer_duration {
                self.virtual_loop_end_frame = time_to_floating_sample_frame(end, b.sample_rate);
            }
        }
        if self.virtual_loop_start_frame >= self.virtual_loop_end_frame {
            self.virtual_loop_start_frame = 0.0;
            self.virtual_loop_end_frame = buffer_length;
        }
    }

    /// `Finish()`
    fn finish(&mut self) {
        self.sched.ended = true;
    }

    /// `UpdateSchedulingInfo` then `Process`: one quantum starting at frame `q`. `params`: playbackRate, detune (already
    /// computed for the quantum, k-rate). Returns the output's channel count.
    pub fn process(&mut self, params: &[ParamState], q: f64, sr: f64, out: &mut [[f32; QUANTUM]; 2]) -> usize {
        let Some(buf) = self.buffer.clone() else {
            out[0] = [0.0; QUANTUM];
            if self.sched.started {
                self.finish();
            }
            return 1;
        };
        let ch = buf.channels.len().clamp(1, 2);
        for o in out.iter_mut().take(ch) {
            o.fill(0.0);
        }
        // UpdateSchedulingInfo
        let qn = QUANTUM as f64;
        let start_frame = self.sched.start;
        let end_known = self.sched.stop.is_finite();
        let end_frame = self.sched.stop;
        if end_known && end_frame <= q {
            self.finish();
        }
        if !self.sched.started || self.sched.ended || start_frame >= q + qn {
            return ch;
        }
        let start_frame_offset = if !self.playing {
            self.playing = true;
            self.start_time * sr - start_frame
        } else {
            0.0
        };
        let qfo = if start_frame > q { (start_frame - q) as usize } else { 0 }.min(QUANTUM);
        let mut nsf = QUANTUM - qfo;
        if nsf == 0 {
            return ch;
        }
        let mut finish_after = false;
        if end_known && end_frame >= q && end_frame <= q + qn {
            if end_frame < q + qn {
                let zero_start = (end_frame - q) as usize;
                let frames_to_zero = QUANTUM - zero_start;
                nsf = nsf.saturating_sub(frames_to_zero);
            }
            finish_after = true;
        }
        if !self.render_from_buffer(&buf, params, sr, out, ch, qfo, nsf, start_frame_offset) {
            for o in out.iter_mut().take(ch) {
                o.fill(0.0);
            }
        }
        if finish_after {
            self.finish();
        }
        ch
    }

    /// `ComputePlaybackRate`
    fn compute_playback_rate(&self, buf: &AudioBufferData, params: &[ParamState], sr: f64) -> f64 {
        let sample_rate_factor = buf.sample_rate / sr;
        let base_playback_rate = params[0].vals[0] as f64;
        let mut final_playback_rate = sample_rate_factor * base_playback_rate;
        final_playback_rate *= m::pow(2.0, (params[1].vals[0] / 1200.0) as f64);
        final_playback_rate.clamp(-MAX_RATE, MAX_RATE)
    }

    /// `RenderSilenceAndFinish`
    fn render_silence_and_finish(&mut self, out: &mut [[f32; QUANTUM]; 2], ch: usize, index: usize, frames: usize) {
        for o in out.iter_mut().take(ch) {
            o[index..index + frames].fill(0.0);
        }
        self.finish();
    }

    /// `RenderFromBuffer`
    #[allow(clippy::too_many_arguments)]
    fn render_from_buffer(
        &mut self,
        buf: &AudioBufferData,
        params: &[ParamState],
        sr: f64,
        out: &mut [[f32; QUANTUM]; 2],
        ch: usize,
        destination_frame_offset: usize,
        number_of_frames: usize,
        start_time_offset: f64,
    ) -> bool {
        let mut write_index = destination_frame_offset;
        let buffer_length = buf.length as u32;
        let virtual_start_frame = self.virtual_loop_start_frame;
        let virtual_end_frame = self.virtual_loop_end_frame;
        let virtual_delta_frames = virtual_end_frame - virtual_start_frame;
        let computed_playback_rate = self.compute_playback_rate(buf, params, sr);
        if computed_playback_rate.abs() > virtual_delta_frames {
            return false;
        }
        let mut virtual_read_index = self.virtual_read_index;
        let mut frames_to_process = number_of_frames as i64;
        if computed_playback_rate >= 0.0 {
            if self.looping && virtual_read_index >= virtual_end_frame {
                virtual_read_index = virtual_start_frame;
                virtual_read_index = m::min(virtual_read_index, (buffer_length - 1) as f64);
                self.virtual_read_index = virtual_read_index;
            }
            if start_time_offset < 0.0 && computed_playback_rate != 0.0 {
                let skipped_frames = (start_time_offset * computed_playback_rate).abs();
                virtual_read_index += skipped_frames;
                self.buffer_played_frames += skipped_frames;
            }
        } else {
            if self.looping && virtual_read_index < virtual_start_frame {
                virtual_read_index = virtual_start_frame;
                self.virtual_read_index = virtual_read_index;
            }
            if start_time_offset < 0.0 {
                let skipped_frames = (start_time_offset * computed_playback_rate).abs();
                virtual_read_index -= skipped_frames;
                self.buffer_played_frames += skipped_frames;
            }
            while frames_to_process > 0 && virtual_read_index >= buffer_length as f64 {
                for o in out.iter_mut().take(ch) {
                    o[write_index] = 0.0;
                }
                write_index += 1;
                virtual_read_index += computed_playback_rate;
                frames_to_process -= 1;
            }
        }
        let mut is_stopping_this_quantum = false;
        if self.is_duration_given {
            let max_source_frames = self.grain_duration * buf.sample_rate;
            let source_frames_left = max_source_frames - self.buffer_played_frames;
            if source_frames_left <= 0.0 {
                frames_to_process = 0;
                is_stopping_this_quantum = true;
            } else if computed_playback_rate != 0.0 {
                let frames_until_limit = (source_frames_left / computed_playback_rate.abs()).ceil();
                if frames_until_limit < frames_to_process as f64 {
                    frames_to_process = frames_until_limit as i64;
                    is_stopping_this_quantum = true;
                }
            }
        }
        if !self.looping
            && ((computed_playback_rate >= 0.0 && virtual_read_index >= buffer_length as f64)
                || (computed_playback_rate < 0.0 && virtual_read_index < 0.0))
        {
            virtual_read_index = virtual_read_index.clamp(0.0, buffer_length as f64);
            frames_to_process = 0;
            is_stopping_this_quantum = true;
        }
        if computed_playback_rate == 1.0
            && virtual_read_index == virtual_read_index.floor()
            && virtual_delta_frames == virtual_delta_frames.floor()
            && virtual_end_frame == virtual_end_frame.floor()
        {
            (write_index, virtual_read_index) = self.process_fast_path(
                buf,
                out,
                ch,
                virtual_delta_frames,
                virtual_end_frame,
                frames_to_process,
                write_index,
                virtual_read_index,
            );
        } else {
            (write_index, virtual_read_index) = self.process_interpolated_path(
                buf,
                out,
                ch,
                virtual_start_frame,
                virtual_delta_frames,
                virtual_end_frame,
                computed_playback_rate,
                frames_to_process,
                write_index,
                virtual_read_index,
            );
        }
        if computed_playback_rate != 0.0 {
            let frames_processed = (write_index - destination_frame_offset) as u32;
            self.buffer_played_frames += frames_processed as f64 * computed_playback_rate.abs();
        }
        if is_stopping_this_quantum {
            for o in out.iter_mut().take(ch) {
                o[write_index..destination_frame_offset + number_of_frames].fill(0.0);
            }
            self.finish();
        }
        self.virtual_read_index = virtual_read_index;
        true
    }

    /// `ProcessFastPath`: rate 1 on whole frames: copies.
    #[allow(clippy::too_many_arguments)]
    fn process_fast_path(
        &mut self,
        buf: &AudioBufferData,
        out: &mut [[f32; QUANTUM]; 2],
        ch: usize,
        virtual_delta_frames: f64,
        virtual_end_frame: f64,
        mut frames_to_process: i64,
        mut write_index: usize,
        virtual_read_index: f64,
    ) -> (usize, f64) {
        let buffer_length = buf.length as u32;
        let mut read_index = virtual_read_index as u32;
        let delta_frames = virtual_delta_frames as u32;
        let end_frame = virtual_end_frame as u32;
        while frames_to_process > 0 {
            let frames_to_end = end_frame.wrapping_sub(read_index) as i32 as i64;
            let frames_this_time = frames_to_end.clamp(0, frames_to_process) as usize;
            for (c, o) in out.iter_mut().enumerate().take(ch) {
                let src = &buf.channels[c.min(buf.channels.len() - 1)];
                o[write_index..write_index + frames_this_time]
                    .copy_from_slice(&src[read_index as usize..read_index as usize + frames_this_time]);
            }
            write_index += frames_this_time;
            read_index += frames_this_time as u32;
            frames_to_process -= frames_this_time as i64;
            let mut temp_read_index = read_index as f64;
            if delta_frames == 0 {
                self.finish();
                break;
            }
            if temp_read_index >= end_frame as f64 {
                if !self.looping {
                    self.render_silence_and_finish(out, ch, write_index, frames_to_process as usize);
                    read_index = read_index.min(buffer_length);
                    break;
                }
                let overflow = temp_read_index - end_frame as f64;
                temp_read_index = (end_frame - delta_frames) as f64 + overflow % delta_frames as f64;
            }
            read_index = temp_read_index as u32;
        }
        (write_index, read_index as f64)
    }

    /// `ProcessInterpolatedPath`: linear interpolation in double, the loop's end interpolating towards its start.
    #[allow(clippy::too_many_arguments)]
    fn process_interpolated_path(
        &mut self,
        buf: &AudioBufferData,
        out: &mut [[f32; QUANTUM]; 2],
        ch: usize,
        virtual_start_frame: f64,
        virtual_delta_frames: f64,
        virtual_end_frame: f64,
        computed_playback_rate: f64,
        frames_to_process: i64,
        mut write_index: usize,
        mut virtual_read_index: f64,
    ) -> (usize, f64) {
        let buffer_length = buf.length as u32;
        let max_index = buffer_length - 1;
        let mut i = 0i64;
        while i < frames_to_process {
            let frames_remaining = (frames_to_process - i - 1) as usize;
            let mut read_index = virtual_read_index as u32;
            let interpolation_factor = virtual_read_index - read_index as f64;
            let mut read_index2 = read_index + 1;
            if self.looping && (read_index as f64) < virtual_end_frame && read_index2 as f64 >= virtual_end_frame {
                let wrapped_index = if virtual_delta_frames >= 1.0 {
                    virtual_read_index + 1.0 - virtual_delta_frames
                } else if virtual_delta_frames > 0.0 {
                    virtual_start_frame + (virtual_read_index + 1.0 - virtual_start_frame) % virtual_delta_frames
                } else {
                    virtual_start_frame
                };
                read_index2 = if wrapped_index >= 0.0 { wrapped_index as u32 } else { 0 };
            } else if read_index2 >= buffer_length {
                read_index2 = read_index;
            }
            read_index = read_index.min(max_index);
            read_index2 = read_index2.min(max_index);
            for (c, o) in out.iter_mut().enumerate().take(ch) {
                let source = &buf.channels[c.min(buf.channels.len() - 1)];
                let sample = if read_index == read_index2 && read_index >= 1 {
                    let sample1 = source[read_index as usize - 1] as f64;
                    let sample2 = source[read_index as usize] as f64;
                    sample2 + (sample2 - sample1) * interpolation_factor
                } else {
                    let sample1 = source[read_index as usize] as f64;
                    let sample2 = source[read_index2 as usize] as f64;
                    (1.0 - interpolation_factor) * sample1 + interpolation_factor * sample2
                };
                o[write_index] = clamp_to_float(sample);
            }
            write_index += 1;
            virtual_read_index += computed_playback_rate;
            if virtual_delta_frames <= 0.0 {
                self.finish();
                break;
            }
            if computed_playback_rate >= 0.0 && virtual_read_index >= virtual_end_frame {
                if !self.looping {
                    self.render_silence_and_finish(out, ch, write_index, frames_remaining);
                    virtual_read_index = m::min(virtual_read_index, buffer_length as f64);
                    break;
                }
                let overflow = virtual_read_index - virtual_end_frame;
                virtual_read_index = virtual_end_frame - virtual_delta_frames + overflow % virtual_delta_frames;
            } else if computed_playback_rate < 0.0 && virtual_read_index < virtual_start_frame {
                if !self.looping {
                    self.render_silence_and_finish(out, ch, write_index, frames_remaining);
                    virtual_read_index = m::max(0.0, virtual_read_index);
                    break;
                }
                let overflow = virtual_start_frame - virtual_read_index;
                virtual_read_index = virtual_start_frame + virtual_delta_frames - overflow % virtual_delta_frames;
            }
            i += 1;
        }
        (write_index, virtual_read_index)
    }
}
