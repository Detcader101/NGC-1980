//! The game's sound.
//!
//! The JS makes every sound itself with WebAudio (oscillators, filtered noise, gains driven by automation); there are
//! no recordings to port. This crate is the same three things the 2D drawings have (`ngc-canvas`, `ngc-raster`,
//! tools/canvas-ab.mjs), for sound:
//!
//! 1. **A WebAudio-shaped graph that records** ([`AudioCtx`]). A ported sound module makes the JS's calls, with the
//!    JS's arguments, in the JS's order; the list of calls with the context's time at each ([`Tape`]) is what goldens
//!    compare, against tools/golden/audio/_support/ctx.mjs (a recording `AudioContext` for Node).
//! 2. **A renderer** ([`Renderer`]): the same graph rendered to 48 kHz stereo `f32` in render quanta of 128 frames, as
//!    the Web Audio specification describes, on the audio thread, without allocating or locking.
//! 3. **A check against a real browser**: tools/audio-ab.mjs replays a tape in headless Chrome's
//!    `OfflineAudioContext` and compares its samples with the renderer's (`examples/ab.rs` writes both).
//!
//! The ported modules: [`sfx`] (`game/js/audio.js`, the UH-1H's rotor and turbine first), [`rotorsound`]
//! (`units/air/rotary/rotorsound.js`), [`airsound`] (`units/air/airsound.js`), [`tomcatsound`], [`sr71sound`],
//! [`c130audio`] (`units/air/`); [`defencesound`], [`airliftaudio`], [`lcmsound`], [`doorsound`], [`rwaudio`],
//! [`wheeledaudio`], [`armoraudio`] (the ground and naval units, the interiors); [`infantryaudio`] (the man on
//! foot). Status, the A/B numbers and what the program calls: docs/ngc1980/findings/native-audio.md.
//!
//! **The program's audio thread.** Make the pair with [`AudioCtx::with_renderer`] (`realtime = true`), keep the
//! [`AudioCtx`] on the game thread (inside [`sfx::Sfx`]) and move the [`Renderer`] to the audio thread; the device
//! callback calls [`Renderer::render`] with its interleaved stereo buffer. See [`render`] for the hand-over. The
//! context runs at any rate (the device's); [`Volume`] is the program's master volume.

pub mod airliftaudio;
pub mod airsound;
pub mod armoraudio;
pub mod automation;
pub mod biquad;
pub mod board;
pub mod bufsrc;
pub mod c130audio;
pub mod compressor;
pub mod ctx;
pub mod defencesound;
pub mod doorsound;
pub mod field;
pub mod infantryaudio;
pub mod lcmsound;
pub mod mix;
pub mod offline;
pub mod onfoot;
pub mod render;
pub mod reverb;
pub mod ring;
pub mod rotor;
pub mod rotorsound;
pub mod rustfft;
pub mod rwaudio;
pub mod script;
pub mod sfx;
pub mod sr71sound;
pub mod tail;
pub mod tape;
pub mod timeline;
pub mod tomcatsound;
pub mod wave;
pub mod weight;
pub mod wheeledaudio;

pub use ctx::{AudioCtx, Buffer, Limits, Node, Param, Wave};
pub use render::{QUANTUM, Renderer, Volume};
pub use tape::{Attr, Call, Entry, Kind, ParamName, Tape};
