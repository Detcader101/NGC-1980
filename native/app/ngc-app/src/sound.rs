//! Sound: the game's own sound engine (ngc-audio) played through the machine's default output device (cpal).
//!
//! ngc-audio is the JS's WebAudio graph in Rust. `Sfx` (audio.js) makes the JS's calls on an `AudioCtx` on the game
//! thread; a `Renderer` turns them into samples on the audio thread. This module opens the device, gives its
//! callback the renderer, and each frame feeds `Sfx` what main.js feeds it (`hueySound`).
//!
//! **The native sound** (the default; `NGC_SOUND=js` gives the JS's sound back for comparison): on top of the ported
//! modules, the program installs `ngc_audio::mix::Master` (a limiter and a space after `Sfx`'s master bus) and the
//! weight layers (`ngc_audio::weight`), and plays the helicopters on `ngc_audio::rotor`'s native voice instead of
//! `Sfx::huey`. Each departure is listed in docs/ngc1980/findings/native-app-sound.md.
//!
//! The device is opened on a thread of its own, which then keeps the stream for as long as the program runs (a
//! stream may not move between threads on Windows, and the window's thread has its own COM mode). The context runs
//! at the device's own rate, as a browser's does. No device, or a sample format this does not know: the game runs
//! silent and says so in the log.

use crate::huey::Flight;
use bevy::prelude::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ngc_air::hueygame::Sfx as HSfx;
use ngc_audio::airsound::{AirSound, AirUnit, Eng, V3 as AV3};
use ngc_audio::armoraudio::{ArmorAudio, ArmorIn};
use ngc_audio::board::Board;
use ngc_audio::field::{Field, FieldEvent};
use ngc_audio::mix::Master;
use ngc_audio::onfoot::OnFoot;
use ngc_audio::rotor::{self, HeliIn, RotorVoice};
use ngc_audio::rotorsound::{Ear, RotorSound, Rotorcraft};
use ngc_audio::sfx::{HueyIn, Sfx, huey_on};
use ngc_audio::weight::{self, Engine, Jet, Weight};
use ngc_audio::wheeledaudio::{WheelEv, WheelIn, WheeledAudio, WheeledIn};
use ngc_audio::{AudioCtx, Limits, Node, Renderer};
use ngc_core::jsmath as m;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// The game's sound: audio.js's `Sfx` on a context whose renderer the device's thread owns.
#[derive(Resource)]
pub struct Sound {
    sfx: Mutex<Sfx>,
    /// the device thread's answer, until it comes ([`tick`] takes it)
    pending: Mutex<Option<mpsc::Receiver<Result<Opened, String>>>>,
    volume: f32,
    stats: Arc<Stats>,
    /// the output device's name, its rate (Hz) and channels: for the log and the report
    pub device: String,
    pub rate: u32,
    pub channels: u16,
    /// the loudest the master bus has been (audio.js `peak()`: 0 = silence, 1 = full scale), and at which frame
    /// of the device's clock it was last read: proof that samples are being made
    pub peak_max: f64,
    pub frames: u64,
    /// the native sound's parts (`None` with `NGC_SOUND=js`)
    pub native: Option<Native>,
    /// the war's sound (made when the war is first heard)
    war: Option<WarSound>,
    /// the man on foot's infantry module (marine.js `A()`: made at his first sound, kept for ever)
    foot: Option<OnFoot>,
    /// his calls with the context's time, for the lab (a `--shot` run on foot): JSON lines
    foot_rec: Option<Vec<String>>,
    /// his calls that came before the device had opened (not played)
    foot_early: u64,
}

/// `NGC_SOUND=js`: the JS's sound as the ported modules make it, without the native departures.
pub fn js_sound() -> bool {
    std::env::var("NGC_SOUND").is_ok_and(|v| v.eq_ignore_ascii_case("js"))
}

/// The native sound's parts: the master's limiter and space, the weight layers, the Huey's rotor voice and its low
/// rotor rpm horn, and where the listener was (for his speed: Doppler).
pub struct Native {
    pub master: Master,
    pub weight: Weight,
    huey: Option<RotorVoice>,
    horn: Option<(Node, Node)>,
    ear: Option<(Vec3, f64)>,
    ear_vel: Vec3,
    /// the diesels' and tracks' layers: one per tank (tanks.rs's order), the driven truck's
    tanks: Vec<Option<Engine>>,
    truck: Option<Engine>,
    /// the jets' layers: the Hornet's, the Tomcat's
    hornet: Option<Jet>,
    tomcat: Option<Jet>,
}

impl Native {
    fn install(sfx: &mut Sfx) -> Native {
        let master = Master::install(sfx);
        let weight = Weight::new(sfx, master.space_in());
        Native {
            master,
            weight,
            huey: None,
            horn: None,
            ear: None,
            ear_vel: Vec3::ZERO,
            tanks: Vec::new(),
            truck: None,
            hornet: None,
            tomcat: None,
        }
    }

    /// Which native layers are alive (for the report).
    fn voices(&self) -> String {
        format!(
            "sound: native layers alive: UH-1H rotor {}, tank engines {}, truck engine {}, Hornet {}, Tomcat {}\n",
            self.huey.is_some(),
            self.tanks.iter().flatten().count(),
            self.truck.is_some(),
            self.hornet.is_some(),
            self.tomcat.is_some()
        )
    }

    /// The listener's velocity (m/s), from where the camera was at the last call (`now`: the context's time).
    fn ear(&mut self, cam: Vec3, now: f64) -> Vec3 {
        if let Some((p, t)) = self.ear {
            let dt = now - t;
            if dt > 1e-3 {
                let v = (cam - p) / dt as f32;
                // a jump (a seat change, a camera cut) is not a speed
                self.ear_vel = if v.length() < 400.0 { self.ear_vel.lerp(v, 0.3) } else { Vec3::ZERO };
                self.ear = Some((cam, now));
            }
        } else {
            self.ear = Some((cam, now));
        }
        self.ear_vel
    }
}

/// What the UH-1H's voice needs this frame, the JS's way (`HueyIn`) and the flight model's own state.
fn huey_in(h: &ngc_air::huey::HueySim, inside: bool, on: f64) -> HueyIn {
    let nr = h.rpm() * 324.0;
    HueyIn {
        nr: h.rpm(),
        n1: h.n1,
        load: h.thrust / (h.mass() * 9.81),
        torque: h.torque,
        vib: h.vib,
        horn: nr < 300.0 && nr > 30.0 && !(h.landed && h.c.coll < 0.05),
        inside,
        spd: m::hypot2(h.vel.x, h.vel.z),
        on,
    }
}

/// The UH-1H heard from the camera: `Sfx::huey` (the JS's voice) with `NGC_SOUND=js`, else the native rotor voice
/// fed from the flight model (rotor and gas producer speeds, torque, thrust over weight, airspeed, vertical speed,
/// load factor, the model's vibration) and from where the camera is against the aircraft (its frame: three.js's
/// x right, y up, -z forward), its speed (Doppler) and which way the camera looks (pan).
fn huey_voice(sfx: &mut Sfx, native: Option<&mut Native>, h: &ngc_air::huey::HueySim, o: &HueyIn, cam: &Transform) {
    let Some(nat) = native else {
        sfx.huey(o);
        return;
    };
    let (Some(noise), Some(dest)) = (sfx.noise, sfx.master) else { return };
    let Some(c) = sfx.ctx.as_mut() else { return };
    let now = c.current_time();
    let ear_v = nat.ear(cam.translation, now);
    let voice = nat.huey.get_or_insert_with(|| {
        let w = RotorVoice::waves(c, &rotor::UH1H);
        RotorVoice::new(c, rotor::UH1H, noise, dest, &w)
    });
    let q = h.q.conjugate();
    let ct = cam.translation;
    let d = ngc_core::three::Vector3::new(ct.x as f64 - h.pos.x, ct.y as f64 - h.pos.y, ct.z as f64 - h.pos.z)
        .apply_quaternion(q);
    let v = ngc_core::three::Vector3::new(h.vel.x - ear_v.x as f64, h.vel.y - ear_v.y as f64, h.vel.z - ear_v.z as f64)
        .apply_quaternion(q);
    // the source's direction against the camera's right
    let to = Vec3::new((h.pos.x - ct.x as f64) as f32, (h.pos.y - ct.y as f64) as f32, (h.pos.z - ct.z as f64) as f32);
    let pan = if to.length() > 0.5 { to.normalize().dot(*cam.right()) as f64 } else { 0.0 };
    let tas = m::hypot2(h.vel.x, h.vel.z);
    voice.update(
        c,
        &HeliIn {
            nr: o.nr,
            n1: o.n1,
            // the UH-1H's torque gauge reads psi; 50 psi is the take-off limit
            torque: o.torque / 50.0,
            load: o.load,
            tas,
            vs: h.vel.y,
            nz: if h.nz.is_finite() && h.nz > 0.0 { h.nz } else { 1.0 },
            vib: o.vib,
            inside: o.inside,
            rel: [d.x, d.y, -d.z],
            vrel: [v.x, v.y, -v.z],
            pan,
            on: o.on,
        },
    );
    // the low rotor rpm horn (the JS's, in the headset: pulsing, 640 / 560 Hz)
    let (horn, horn_g) = *nat.horn.get_or_insert_with(|| {
        let o = c.create_oscillator();
        c.set_type(o, "square");
        let g = c.create_gain();
        c.set_value(g.gain(), 0.0);
        c.connect(o, g);
        c.connect(g, dest);
        c.start(o);
        (o, g)
    });
    let on = o.horn && o.on > 0.5 && (now % 0.5) < 0.32;
    c.set_target_at_time(horn_g.gain(), if on { 0.05 } else { 0.0 }, now, 0.01);
    c.set_target_at_time(horn.frequency(), if (now % 1.0) < 0.5 { 640.0 } else { 560.0 }, now, 0.01);
}

impl Sound {
    // ---- (approunds: the player's real rounds, shotsdraw.rs; the one method of that job here)
    /// A blast of `size` (the war's explosion sizes: a rocket 1.1, a bomb 2.8, a 20 mm HEI 0.3) at `p`, heard from
    /// the camera late by its distance and dulled by the air between (ngc-audio `weight.blast`, as the war's own
    /// blasts in [`war`]). Native sound only (false with `NGC_SOUND=js`, before the device opens, past 3 km).
    pub fn blast_at(&mut self, cam: &Transform, p: [f64; 3], size: f64) -> bool {
        let Ok(sfx) = self.sfx.get_mut() else { return false };
        let (Some(n), Some(c)) = (self.native.as_mut(), sfx.ctx.as_mut()) else { return false };
        let ct = cam.translation;
        let to = Vec3::new((p[0] - ct.x as f64) as f32, (p[1] - ct.y as f64) as f32, (p[2] - ct.z as f64) as f32);
        let d = to.length() as f64;
        if d >= 3000.0 {
            return false;
        }
        let pan = if d > 1.0 { to.normalize().dot(*cam.right()) as f64 } else { 0.0 };
        n.weight.blast(c, d, size.clamp(0.3, 4.0), pan);
        true
    }
    // ---- (end approunds)

    /// For the report of a `--shot` run.
    pub fn summary(&self) -> String {
        let st = &self.stats;
        let ld = |a: &AtomicU64| a.load(Ordering::Relaxed);
        let mut s = format!(
            "sound: {}, {} Hz, {} channels; {:.2} s played, loudest master peak {:.3} (0 = silence)\n\
             sound: device callbacks {}, worst render {:.2} ms, late (render longer than the block) {}, device errors {}, reopened {}\n",
            self.device,
            self.rate,
            self.channels,
            self.frames as f64 / self.rate.max(1) as f64,
            self.peak_max,
            ld(&st.callbacks),
            ld(&st.worst_ns) as f64 / 1e6,
            ld(&st.late),
            ld(&st.errors),
            ld(&st.reopened),
        );
        match (&self.native, self.sfx.lock().ok()) {
            (Some(n), Some(sfx)) => {
                let red = sfx.ctx.as_ref().map_or(0.0, |c| n.master.reduction(c));
                s.push_str(&format!("sound: native (NGC_SOUND=js for the JS's); limiter {red:.1} dB now"));
                if let Some(v) = &n.huey {
                    let o = v.last;
                    s.push_str(&format!(
                        "; UH-1H rotor voice: {:.0} m, slap {:.2} (BVI {:.2}, tip Mach {:.2}), Doppler {:.3}",
                        o.dist, o.slap, o.bvi, o.tip_mach, o.doppler
                    ));
                }
                s.push('\n');
                s.push_str(&n.voices());
            }
            _ => s.push_str("sound: the JS's (NGC_SOUND=js)\n"),
        }
        if let Some(f) = &self.foot {
            s.push_str(&f.summary());
        }
        if self.foot_early > 0 {
            s.push_str(&format!(
                "sound: on foot, calls before the device had opened (not played): {}\n",
                self.foot_early
            ));
        }
        if let Some(w) = &self.war {
            let h = w.field.heard;
            s.push_str(&format!(
                "sound: the war: ground events played by RwAudio {}, weight layers {}, M203s {}; the war's blasts {}; rotor voices {} (assigned {})\n",
                h[0],
                h[1],
                h[2],
                w.blasts,
                w.rotors.len(),
                w.rotors.iter().filter(|r| r.0.is_some()).count()
            ));
        }
        s
    }
}

/// What the device's callbacks cost and what went wrong (S6 / S5 of the sweep): written on the audio thread
/// (atomics only), read for the report.
#[derive(Default)]
pub struct Stats {
    callbacks: AtomicU64,
    worst_ns: AtomicU64,
    late: AtomicU64,
    errors: AtomicU64,
    reopened: AtomicU64,
    lost: AtomicBool,
}

/// One device block: the renderer's stereo frames into the device's channels (the first two; a mono device gets
/// their mean), limited to full scale as a browser's output is, in the device's sample type. `scratch` was sized
/// once: nothing is allocated on this thread. The renderer is shared with the device thread (which rebuilds the
/// stream when the device is lost): never contended while a stream exists, and silence if it ever were.
fn fill<T: cpal::SizedSample + cpal::FromSample<f32>>(
    r: &Mutex<Renderer>,
    scratch: &mut [f32],
    out: &mut [T],
    ch: usize,
    rate: f64,
    st: &Stats,
) {
    let t0 = std::time::Instant::now();
    let frames = out.len() / ch;
    let Ok(mut r) = r.try_lock() else {
        for x in out.iter_mut() {
            *x = T::EQUILIBRIUM;
        }
        return;
    };
    let mut done = 0;
    while done < frames {
        let n = (frames - done).min(scratch.len() / 2);
        let block = &mut scratch[..n * 2];
        r.render(block);
        for (f, lr) in block.as_chunks::<2>().0.iter().enumerate() {
            let (l, r) = (lr[0].clamp(-1.0, 1.0), lr[1].clamp(-1.0, 1.0));
            let o = &mut out[(done + f) * ch..(done + f + 1) * ch];
            if ch == 1 {
                o[0] = T::from_sample((l + r) * 0.5);
            } else {
                o[0] = T::from_sample(l);
                o[1] = T::from_sample(r);
                for x in &mut o[2..] {
                    *x = T::EQUILIBRIUM;
                }
            }
        }
        done += n;
    }
    let ns = t0.elapsed().as_nanos() as u64;
    st.callbacks.fetch_add(1, Ordering::Relaxed);
    st.worst_ns.fetch_max(ns, Ordering::Relaxed);
    if ns as f64 > frames as f64 / rate * 1e9 {
        st.late.fetch_add(1, Ordering::Relaxed);
    }
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    renderer: Arc<Mutex<Renderer>>,
    st: Arc<Stats>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let ch = config.channels as usize;
    let rate = config.sample_rate as f64;
    let mut scratch = vec![0.0f32; 2 * 4096];
    let st2 = st.clone();
    device.build_output_stream(
        config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| fill(&renderer, &mut scratch, out, ch, rate, &st),
        move |e| {
            error!("sound: the output device reported: {e} (it will be reopened)");
            st2.errors.fetch_add(1, Ordering::Relaxed);
            st2.lost.store(true, Ordering::Relaxed);
        },
        None,
    )
}

/// What the device thread hands back: the context for the game thread, and what it opened.
type Opened = (AudioCtx, String, u32, u16);

/// Opens the default output device and starts a stream on the renderer, at `rate` if one is asked (a reopened device
/// must run at the context's rate). Returns the stream, the device's name, its rate and channels.
fn open_stream(
    renderer: Option<Arc<Mutex<Renderer>>>,
    rate: Option<u32>,
    st: &Arc<Stats>,
) -> Result<(cpal::Stream, Option<AudioCtx>, Arc<Mutex<Renderer>>, String, u32, u16), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("there is no output device")?;
    let name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "(unnamed)".into());
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let (channels, format) = (supported.channels(), supported.sample_format());
    let mut config: cpal::StreamConfig = supported.into();
    if let Some(r) = rate {
        config.sample_rate = r;
    }
    let (ctx, renderer) = match renderer {
        Some(r) => (None, r),
        None => {
            let (ctx, r) = AudioCtx::with_renderer(config.sample_rate as f64, Limits::default(), true);
            (Some(ctx), Arc::new(Mutex::new(r)))
        }
    };
    let rr = renderer.clone();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, rr, st.clone()),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, rr, st.clone()),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, rr, st.clone()),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, rr, st.clone()),
        other => return Err(format!("{name}: sample format {other} is not handled")),
    }
    .map_err(|e| format!("{name}: {e}"))?;
    stream.play().map_err(|e| format!("{name}: {e}"))?;
    Ok((stream, ctx, renderer, name, config.sample_rate, channels))
}

/// Starts the sound at a master volume (`--volume`: 1 = as the game mixes it). The device opens on its own thread;
/// the game starts silent and [`tick`] takes the context when it is there (the sweep's item 28: no wait on the
/// calling thread). If the device is lost later (a headset unplugged), the thread reopens the default device at the
/// context's rate, trying every 2 s (item 27). `None`: no thread could be made.
pub fn start(volume: f32) -> Option<Sound> {
    let (tx, rx) = mpsc::channel::<Result<Opened, String>>();
    let stats = Arc::new(Stats::default());
    let st = stats.clone();
    let thread = std::thread::Builder::new().name("ngc-sound-device".into()).spawn(move || {
        let (mut stream, renderer, rate) = match open_stream(None, None, &st) {
            Ok((s, ctx, r, name, rate, ch)) => {
                let _ = tx.send(Ok((ctx.expect("a first open makes the context"), name, rate, ch)));
                (Some(s), r, rate)
            }
            Err(e) => {
                let _ = tx.send(Err(e));
                return;
            }
        };
        // the stream plays for as long as it exists: this thread keeps it, and remakes it when the device is lost
        loop {
            std::thread::park_timeout(Duration::from_millis(250));
            if !st.lost.load(Ordering::Relaxed) {
                continue;
            }
            drop(stream.take());
            match open_stream(Some(renderer.clone()), Some(rate), &st) {
                Ok((s, _, _, name, _, _)) => {
                    info!("sound: reopened on {name} at {rate} Hz");
                    stream = Some(s);
                    st.lost.store(false, Ordering::Relaxed);
                    st.reopened.fetch_add(1, Ordering::Relaxed);
                }
                Err(e) => {
                    warn!("sound: cannot reopen the output device yet ({e}); trying again in 2 s");
                    std::thread::sleep(Duration::from_secs(2));
                }
            }
        }
    });
    if let Err(e) = thread {
        warn!("sound: no thread for the output device ({e}): the game is silent");
        return None;
    }
    Some(Sound {
        sfx: Mutex::new(Sfx::new()),
        pending: Mutex::new(Some(rx)),
        volume,
        stats,
        device: "(opening)".into(),
        rate: 0,
        channels: 0,
        peak_max: 0.0,
        frames: 0,
        native: None,
        war: None,
        foot: None,
        foot_rec: None,
        foot_early: 0,
    })
}

/// Takes the opened device's context (once), then each frame, before every other sound system: `Sfx`'s timers, the
/// context's poll (the finished nodes given back), the clock and the master's peak for the report, the war's held
/// events. One system keeps the clock for all (the sweep's item 29).
pub fn tick(mut sound: ResMut<Sound>) {
    let sound = &mut *sound;
    let opened = sound.pending.get_mut().ok().and_then(|p| match p.as_ref().map(|rx| rx.try_recv()) {
        Some(Ok(r)) => {
            *p = None;
            Some(r)
        }
        Some(Err(mpsc::TryRecvError::Disconnected)) => {
            *p = None;
            Some(Err("the device thread ended".into()))
        }
        _ => None,
    });
    match opened {
        Some(Ok((mut ctx, device, rate, channels))) => {
            // the program keeps no tape of the calls (it would grow for ever)
            ctx.record = false;
            if let Some(v) = ctx.volume() {
                v.set(sound.volume);
            }
            // audio.js's Math.random (the shared noise buffer is made from it): a small generator of our own
            let mut s: u32 = 0x1980_0411;
            ctx.random = Box::new(move || {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                s as f64 / 4_294_967_296.0
            });
            let mut ctx = Some(ctx);
            let Ok(sfx) = sound.sfx.get_mut() else { return };
            sfx.init(|| ctx.take().expect("init makes one context"));
            info!("sound: {device}, {rate} Hz, {channels} channels, volume {}", sound.volume);
            sound.native = if js_sound() { None } else { Some(Native::install(sfx)) };
            info!(
                "sound: {}",
                if sound.native.is_some() { "native (NGC_SOUND=js for the JS's)" } else { "the JS's (NGC_SOUND=js)" }
            );
            (sound.device, sound.rate, sound.channels) = (device, rate, channels);
        }
        Some(Err(e)) => warn!("sound: {e}: the game is silent"),
        None => {}
    }
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    sfx.run_timers();
    if let Some(c) = sfx.ctx.as_mut() {
        c.poll();
        sound.frames = (c.current_time() * sound.rate as f64) as u64;
        if let Some(w) = sound.war.as_mut() {
            w.field.tick(c);
        }
    }
    sound.peak_max = sound.peak_max.max(sfx.peak());
}

/// main.js `hueySound(piloted = false)`: the parked Huey heard from the camera (the JS's `huey_on`: louder the nearer,
/// within 220 m; the native voice: on within 1.2 km, its own distance law), through [`huey_voice`].
fn parked_huey(sfx: &mut Sfx, native: Option<&mut Native>, h: &ngc_air::huey::HueySim, cam: &Transform) {
    let c = cam.translation;
    let cp = [c.x as f64, c.y as f64, c.z as f64];
    // the native voice does its own distance (inverse distance, the air): it is on within 1.2 km
    let on = if native.is_some() {
        let d = m::hypot3(cp[0] - h.pos.x, cp[1] - h.pos.y, cp[2] - h.pos.z);
        if d < 1200.0 { 1.0 } else { 0.0 }
    } else {
        huey_on(false, false, cp, [h.pos.x, h.pos.y, h.pos.z], false, true, true, false)
    };
    huey_voice(sfx, native, h, &huey_in(h, false, on), cam);
}

/// What the helicopter's game layer asked of audio.js this frame (huey.rs `fly` collects it): the cues (the switches'
/// click, the refuel, hits and booms, the door gun, blips), then `sfx.huey(..)` with main.js `hueySound(true)`'s inputs
/// (the rotor, turbine, gearbox, wind; the low-rpm horn from heli.js's systems: power, the LOW RPM AUDIO switch, the
/// rotor between 30 and 300 rpm, not on the ground with the collective down). A frame in which the game did not feed
/// the voice (the Huey lost) leaves it as it was, as in the JS.
pub fn huey(flight: Res<Flight>, cam: Single<&Transform, crate::MainCam>, mut sound: ResMut<Sound>) {
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    for s in &flight.sounds {
        match *s {
            HSfx::Ui => {
                sfx.ui();
            }
            HSfx::Refuel => {
                sfx.refuel();
            }
            HSfx::Hit => {
                sfx.hit();
            }
            HSfx::Boom(b) => {
                sfx.boom(b);
                // native: the rocket's hit with weight (where it hit is not handed over: ~180 m, the rockets' usual
                // range in the JS's missions)
                if let (Some(n), Some(c)) = (sound.native.as_mut(), sfx.ctx.as_mut()) {
                    n.weight.blast(c, 180.0, b.clamp(0.3, 2.0), 0.0);
                }
            }
            HSfx::Shot => {
                sfx.shot();
                // native: the door gun's report beside you (the M60 on its mount, ~1.5 m away)
                if let (Some(n), Some(c)) = (sound.native.as_mut(), sfx.ctx.as_mut()) {
                    n.weight.report(c, "M60", 1.5, 0.6, ngc_audio::weight::Place::Open);
                }
            }
            HSfx::Dock => sfx.dock(),
            HSfx::Engine(l) => sfx.engine(l),
            HSfx::Blip(f0, f1, dur, ty, vol) => sfx.blip(f0, f1, dur, ty, vol),
            HSfx::Huey(_) => {}
        }
    }
    if let Some(h) = flight.huey_sound {
        let o = HueyIn {
            nr: h.nr,
            n1: h.n1,
            load: h.load,
            torque: h.torque,
            vib: h.vib,
            horn: h.horn,
            inside: h.inside,
            spd: h.spd,
            on: h.on,
        };
        huey_voice(sfx, sound.native.as_mut(), &flight.sim, &o, &cam);
    }
}

/// While the player drives the M151 (drive.rs): motorpool.js `updateAudio`'s `own` voice (wheeledaudio.rs: distance
/// 0, inside in the first-person view; the `near` voice, the nearest other running vehicle, is not made: no other
/// vehicle runs in the program), and main.js `hueySound(piloted = false)`: the parked Huey heard from the camera.
/// While the helicopter is flown, [`huey`] keeps the clock and this only fades the jeep out.
pub fn wheeled(
    flight: Option<Res<Flight>>,
    drive: Option<NonSend<crate::drive::Drive>>,
    active: Option<Res<crate::drive::Active>>,
    cam: Single<&Transform, crate::MainCam>,
    mut sound: ResMut<Sound>,
    mut own: Local<Option<WheeledAudio>>,
) {
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    let master = sfx.master;
    let driving = active.is_some_and(|a| a.car().is_some());
    let (Some(drive), Some(flight), true) = (drive, flight, driving) else {
        // setEnabled(false) when no vehicle is taken
        if let (Some(w), Some(c)) = (own.as_mut(), sfx.ctx.as_mut())
            && w.enabled
        {
            w.set_enabled(c, false);
        }
        if let (Some(n), Some(c)) = (sound.native.as_mut(), sfx.ctx.as_mut())
            && let Some(e) = n.truck.take()
        {
            e.release(c);
        }
        return;
    };
    // the parked Huey, as heard where the camera is (its simulation is not stepped while the jeep is driven)
    parked_huey(sfx, sound.native.as_mut(), &flight.sim, &cam);
    // the jeep (wheeledaudio.rs's notes say where each field comes from)
    let Some(ctx) = sfx.ctx.as_mut() else { return };
    let w = own.get_or_insert_with(|| WheeledAudio::new(ctx, master));
    if !w.enabled {
        w.set_enabled(ctx, true);
    }
    let (s, inside) = crate::drive::sim_for_sound(&drive);
    let spec = &s.spec;
    let wheels: Vec<WheelIn> = s
        .wheels
        .iter()
        .map(|w| WheelIn {
            contact: w.contact,
            slide: w.ts.slide,
            slip_v: w.ts.slip_v,
            surf: w.surf as f64,
            depth_w: w.depth_w,
            r: w.r,
        })
        .collect();
    let events: Vec<WheelEv> =
        s.events.iter().map(|e| WheelEv { e: e.e, speed: e.num("speed").unwrap_or(f64::NAN) }).collect();
    // native: a diesel's firing pulses and exhaust under the ported voice (the M35A2's LDT-465; the M151 is petrol)
    if let Some(n) = sound.native.as_mut() {
        if spec.engine.diesel && spec.id == "m35" {
            let e =
                n.truck.get_or_insert_with(|| Engine::new(ctx, sfx.noise.unwrap(), master.unwrap(), weight::DIESEL_I6));
            e.update(
                ctx,
                if s.eng.running { s.eng.rpm } else { 0.0 },
                s.eng.thr,
                s.kmh / 3.6,
                if inside { 1.0 } else { 4.0 },
                inside,
            );
        } else if let Some(e) = n.truck.take() {
            e.release(ctx);
        }
    }
    w.update(
        ctx,
        Some(&WheeledIn {
            rpm: s.eng.rpm,
            running: s.eng.running,
            kmh: s.kmh,
            horn: s.horn,
            id: spec.id,
            diesel: spec.engine.diesel,
            aircooled: spec.engine.aircooled,
            ratios: &spec.gearbox.ratios,
            reverse: spec.gearbox.reverse,
            spec_wheels: !spec.wheels.is_empty(),
            thr: s.eng.thr,
            boost: s.eng.boost,
            starter: s.eng.starter,
            w1: s.solver.w[1],
            gear: s.gear,
            range_l: s.range == ngc_ground::wheeled::vehiclefm::Range::L,
            wheels: &wheels,
            battery: s.battery,
            events: &events,
        }),
        inside,
        0.0,
    );
}

/// While the player is in a tank (tanks.rs): armorcraft.js `D.render`'s sound for each tank (armoraudio.rs, one voice
/// per tank built on first need: the one driven, or a running or cranking one within 350 m of the camera; past that
/// faded out), its one-shots (`snd()?.mainGun()` ...: tanks.rs hands them over each frame), and main.js
/// `hueySound(piloted = false)`: the parked Huey heard from the camera. In the helicopter or a wheeled vehicle the
/// other systems keep the clock and the tanks are only heard if they run near the camera.
pub fn armor(
    flight: Option<Res<Flight>>,
    drive: Option<NonSend<crate::drive::Drive>>,
    active: Option<Res<crate::drive::Active>>,
    cam: Single<&Transform, crate::MainCam>,
    mut sound: ResMut<Sound>,
    mut voices: Local<Vec<ArmorAudio>>,
) {
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    let Some(drive) = drive else { return };
    let c = cam.translation;
    let cp = [c.x as f64, c.y as f64, c.z as f64];
    if active.as_ref().is_some_and(|a| a.tank()) {
        if let Some(flight) = &flight {
            parked_huey(sfx, sound.native.as_mut(), &flight.sim, &cam);
        }
    }
    let master = sfx.master;
    let noise = sfx.noise;
    let Some(ctx) = sfx.ctx.as_mut() else { return };
    use ngc_ground::play::armorplay::ArmSound as S;
    for (k, u) in drive.tanks.units.iter().enumerate() {
        if voices.len() <= k {
            voices.push(ArmorAudio::new(master));
        }
        let a = &mut voices[k];
        let mine = active.as_ref().is_some_and(|x| **x == u.kind);
        let fm = u.play.v.fm();
        let o = fm.origin();
        let dist = m::hypot2(cp[0] - o[0], cp[2] - o[2]);
        let shots: Vec<_> = drive.tanks.sounds.iter().filter(|(i, _)| *i == k).map(|(_, s)| s).collect();
        // `snd()`: built when it is heard or has something to say
        if (mine || (fm.eng.running && dist < 350.0) || u.play.crank > 0.0 || !shots.is_empty()) && !a.built() {
            a.init(ctx);
        }
        if !a.built() {
            continue;
        }
        let d3 = m::hypot3(cp[0] - o[0], cp[1] - o[1], cp[2] - o[2]);
        let inside = u.inside && mine;
        if let Some(n) = sound.native.as_mut() {
            if n.tanks.len() <= k {
                n.tanks.resize_with(k + 1, || None);
            }
            let spec = match &u.play.v {
                ngc_ground::play::armorplay::Veh::M60(_) => weight::DIESEL_V12,
                ngc_ground::play::armorplay::Veh::M113(_) => weight::DIESEL_V6_2S,
            };
            if mine || dist < 350.0 {
                let e = n.tanks[k].get_or_insert_with(|| Engine::new(ctx, noise.unwrap(), master.unwrap(), spec));
                let rpm = if fm.eng.running { fm.eng.w * 60.0 / std::f64::consts::TAU } else { 0.0 };
                e.update(ctx, rpm, fm.eng.load, fm.out.speed, d3.max(2.0), inside);
            } else if let Some(e) = n.tanks[k].as_mut() {
                e.silence(ctx);
            }
            for s in &shots {
                match s {
                    S::MainGun => n.weight.report(
                        ctx,
                        if inside { "M68-inside" } else { "M68" },
                        if inside { 0.0 } else { d3 },
                        0.0,
                        weight::Place::Open,
                    ),
                    S::Mg(w) => {
                        let gun = if w.contains("85") || w.contains("50") || w.contains("m2") { "M2" } else { "M60" };
                        n.weight.report(ctx, gun, if inside { 1.0 } else { d3 }, 0.0, weight::Place::Open);
                    }
                    _ => {}
                }
            }
        }
        if mine || dist < 350.0 {
            let (hyd_p, az_rate, el_rate, gyro) = match &u.play.v {
                ngc_ground::play::armorplay::Veh::M60(v) => (Some(v.hyd_p), v.az_rate, v.el_rate, Some(v.gyro)),
                ngc_ground::play::armorplay::Veh::M113(_) => (None, f64::NAN, f64::NAN, None),
            };
            let tr = &fm.p.track;
            a.update(
                ctx,
                &ArmorIn {
                    w: fm.eng.w,
                    running: fm.eng.running,
                    load: fm.eng.load,
                    starter: fm.ctl.starter,
                    brake: fm.ctl.brake,
                    range: fm.range,
                    spr: fm.spr,
                    sprocket_r: tr.sprocket_r,
                    pitch: tr.pitch,
                    load_t: fm.load,
                    mass: fm.mass,
                    yaw_rate: fm.out.yaw_rate,
                    fwd: fm.out.fwd,
                    speed: fm.out.speed,
                    depth: fm.water.depth,
                    pos: fm.pos,
                    hyd_p,
                    az_rate,
                    el_rate,
                    gyro,
                },
                u.play.ty,
                u.inside,
                Some(cp),
            );
        } else if let Some(out) = a.out() {
            let now = ctx.current_time();
            ctx.set_target_at_time(out.gain(), 0.0, now, 0.2);
        }
        for s in shots {
            match s {
                S::MainGun => a.main_gun(ctx),
                S::Mg(w) => a.mg(ctx, w),
                S::Loaded => a.loaded(ctx),
                S::Impact { big, dist } => a.impact(ctx, *big, *dist),
                S::Click(heavy) => a.click(ctx, *heavy),
                S::Hatch { shut, mine } => a.hatch(ctx, *shut, *mine),
            }
        }
    }
}

/// While a Hornet is out (jet.rs): jetplay.js `render`'s `sfx.jet(avgN, ab, tas, inCockpit, !ejected)`, `update`'s
/// `sfx.seeker(...)` and the gun's `sfx.jetGun(firing)`, its one-shots (`catShot`, `thump`, `boom`); a jet not flown
/// heard as craftjet.js `render` makes it (`sfx.jet(n, 0, 0, false, fade within 150 m)`); while she is flown, main.js
/// `hueySound(piloted = false)`: the parked Huey heard from the camera.
pub fn jet(
    flight: Option<Res<Flight>>,
    game: Option<NonSend<crate::jet::JetGame>>,
    active: Option<Res<crate::drive::Active>>,
    cam: Single<&Transform, crate::MainCam>,
    mut sound: ResMut<Sound>,
    mut playing: Local<bool>,
) {
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    let Some(game) = game else { return };
    let in_jet = active.is_some_and(|a| *a == crate::drive::Active::Jet);
    if in_jet {
        if let Some(flight) = &flight {
            parked_huey(sfx, sound.native.as_mut(), &flight.sim, &cam);
        }
    }
    let v = game.voice;
    // native: the turbofans' roar, crackle and whine, and the cat's stroke (the camera's distance is not handed over:
    // the chase camera's ~15 m when flown, the JS's own 150 m fade when parked)
    let (dist, fw) =
        if in_jet { (if v.inside { 0.0 } else { 15.0 }, -0.8) } else { ((150.0 * (1.0 - v.on)).max(8.0), 0.0) };
    if let (Some(n), Some(c), Some(noise), Some(master)) =
        (sound.native.as_mut(), sfx.ctx.as_mut(), sfx.noise, sfx.master)
    {
        if v.present || in_jet {
            let j = n.hornet.get_or_insert_with(|| Jet::new(c, noise, master, 2));
            j.update(c, &[v.n, v.n], &[v.ab, v.ab], dist, fw, 0.0, v.inside, if v.on > 0.0 { 1.0 } else { 0.0 });
            for s in &game.sounds {
                if let crate::jet::JetSfx::CatShot = s {
                    j.cat(c, if v.inside { 3.0 } else { 20.0 });
                }
            }
        } else if let Some(j) = n.hornet.as_mut() {
            j.silence(c);
        }
    }
    if v.present || in_jet {
        sfx.jet(v.n, v.ab, v.tas, v.inside, v.on);
        sfx.seeker(v.seeker);
        sfx.jet_gun(v.gun);
        *playing = true;
    } else if *playing {
        // `JP.stow()` / `D.silence()`
        sfx.jet(0.0, 0.0, 0.0, false, 0.0);
        sfx.seeker(0);
        sfx.jet_gun(false);
        *playing = false;
    }
    use crate::jet::JetSfx;
    for s in &game.sounds {
        match *s {
            JetSfx::CatShot => sfx.cat_shot(),
            JetSfx::Thump(v) => sfx.thump(v),
            JetSfx::Boom(b) => sfx.boom(b),
        }
    }
}

/// While a Tomcat is out (tomcat.rs): tomcatplay.js `render`'s `snd.update({...})` (tomcatsound.js: the TF30s, the
/// burners, the start, the stalls' chug, the warning tones), `sfx.seeker(...)` and the gun's `sfx.jetGun(...)` while
/// she is flown, her one-shots (`catShot`, `thump`, `boom`, the stall's `bang`, the light-off, the master caution's
/// chime); a Tomcat not flown heard as `renderParked` makes it (by distance within 160 m); while she is flown, the
/// parked Huey heard from the camera as `sound::jet` does it. After `sound::jet`: the seeker tone and the gun are
/// hers while she is flown.
pub fn tomcat(
    flight: Option<Res<Flight>>,
    game: Option<NonSend<crate::tomcat::TomcatGame>>,
    active: Option<Res<crate::drive::Active>>,
    cam: Single<&Transform, crate::MainCam>,
    mut sound: ResMut<Sound>,
    mut voice: Local<ngc_audio::tomcatsound::TomcatSound>,
    mut playing: Local<bool>,
) {
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    let Some(game) = game else { return };
    let in_her = active.is_some_and(|a| *a == crate::drive::Active::Tomcat);
    if in_her {
        if let Some(flight) = &flight {
            parked_huey(sfx, sound.native.as_mut(), &flight.sim, &cam);
        }
    }
    let v = game.voice;
    if let (Some(n), Some(c), Some(noise), Some(master)) =
        (sound.native.as_mut(), sfx.ctx.as_mut(), sfx.noise, sfx.master)
    {
        if v.present || in_her {
            let (dist, fw) = if in_her {
                (if v.o.inside { 0.0 } else { 15.0 }, -0.8)
            } else {
                ((160.0 * (1.0 - v.o.on)).max(8.0), 0.0)
            };
            let j = n.tomcat.get_or_insert_with(|| Jet::new(c, noise, master, 2));
            // the TF30s: louder and rougher than the Hornet's F404s
            j.update(c, &v.o.n, &v.o.ab, dist, fw, 0.0, v.o.inside, if v.o.on > 0.0 { 1.2 } else { 0.0 });
            for s in &game.sounds {
                if let crate::tomcat::TomcatSfx::CatShot = s {
                    j.cat(c, if v.o.inside { 3.0 } else { 20.0 });
                }
            }
        } else if let Some(j) = n.tomcat.as_mut() {
            j.silence(c);
        }
    }
    if v.present || in_her {
        voice.update(sfx, &v.o);
        if in_her {
            sfx.seeker(v.seeker);
            sfx.jet_gun(v.gun);
        }
        *playing = true;
    } else if *playing {
        // `TP.stow()` / `D.silence()`: `snd.silence()` (the seeker and the gun are the HORNET's while she is out)
        voice.silence(sfx);
        *playing = false;
    }
    use crate::tomcat::TomcatSfx;
    for s in &game.sounds {
        match *s {
            TomcatSfx::CatShot => sfx.cat_shot(),
            TomcatSfx::Thump(v) => sfx.thump(v),
            TomcatSfx::Boom(b) => sfx.boom(b),
            TomcatSfx::Bang(b) => voice.bang(sfx, b),
            TomcatSfx::Lightoff => voice.lightoff(sfx),
            TomcatSfx::Chime => voice.chime(sfx),
        }
    }
}

/// The war's sound: the ground fight (`Field` over the JS's RwAudio, with the native departures), the air war's jets
/// (`AirSound`, the JS's) and the rotorcraft (the JS's `RotorSound`, or with the native sound the rotor voice for the
/// nearest three within 2 km).
struct WarSound {
    field: Field,
    air: AirSound,
    rotor_js: RotorSound,
    rotors: Vec<(Option<u64>, &'static str, RotorVoice)>,
    waves: Vec<(&'static str, Vec<rotor::DiscWaves>)>,
    blasts: u64,
}

fn spec_of(airframe: &str) -> (rotor::Spec, f64) {
    // the spec and its rotor speed at 100 % (rad/s; the WASP's `rotor` is its thrust share)
    match airframe {
        "mv22" => (rotor::MV22, 412.0 / 60.0 * std::f64::consts::TAU),
        "wasp" => (rotor::WASP, 1.0),
        _ => (rotor::CH46E, 264.0 / 60.0 * std::f64::consts::TAU),
    }
}

/// With `--war`: the war's events and units heard from the camera (CDX-20261114-034's binding: after the step, the
/// listener at the camera, every ground event with a place in order). See [`WarSound`] and `ngc_audio::field`.
pub fn war(
    war: Option<NonSend<crate::war::WarHost>>,
    cam: Single<&Transform, crate::MainCam>,
    time: Res<Time>,
    mut sound: ResMut<Sound>,
) {
    use ngc_sim::view::{GroundEvent, UnitState};
    let Some(w) = war else { return };
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    let Some(master) = sfx.master else { return };
    let native = sound.native.is_some();
    let ct = cam.translation;
    let ear = [ct.x as f64, ct.y as f64, ct.z as f64];
    let r = cam.right();
    let ws = match sound.war.as_mut() {
        Some(ws) => ws,
        None => {
            let Some(c) = sfx.ctx.as_mut() else { return };
            sound.war.insert(WarSound {
                field: Field::new(c, Some(master), native),
                air: AirSound::new(),
                rotor_js: RotorSound::new(),
                rotors: Vec::new(),
                waves: Vec::new(),
                blasts: 0,
            })
        }
    };
    ws.field.listener(ear, [r.x as f64, r.y as f64, r.z as f64]);
    let Some(c) = sfx.ctx.as_mut() else { return };
    // (war3: the frame's events and snapshot of the threaded war, war.rs)
    if let Some(ev) = w.events() {
        for e in ev.ground {
            let Some(x) = e.get("x") else { continue };
            let fe = FieldEvent {
                e: e.name().to_string(),
                x: Some(x),
                y: e.get("y"),
                z: e.get("z").unwrap_or(f64::NAN),
                v: e.get("v").unwrap_or(f64::NAN),
                stumble: e.get("stumble").unwrap_or(f64::NAN),
                ammo: e.text("ammo").unwrap_or("").to_string(),
                big: e.get("big").unwrap_or(f64::NAN),
                unit: e.flag("unit").unwrap_or(false),
                pen: e.flag("pen"),
                kind: e.text("kind").map(str::to_string),
            };
            ws.field.event(c, sound.native.as_mut().map(|n| &mut n.weight), fe);
        }
        // the war's own explosions (the air war's, the ships'): native only (the JS's war.js `boomAt` is not ported)
        if let Some(n) = sound.native.as_mut() {
            for fx in ev.war {
                if let ngc_war::war::WarFx::Blast { p, r: radius, .. } = fx {
                    let d = m::hypot3(p.x - ear[0], p.y - ear[1], p.z - ear[2]);
                    if d < 3000.0 {
                        let to = Vec3::new((p.x - ear[0]) as f32, (p.y - ear[1]) as f32, (p.z - ear[2]) as f32);
                        let pan = if to.length() > 1.0 { to.normalize().dot(*r) as f64 } else { 0.0 };
                        n.weight.blast(c, d, (radius / 6.0).clamp(0.3, 4.0), pan);
                        ws.blasts += 1;
                    }
                }
            }
        }
    }
    // the air war's jets (AirSound: the JS's, both ways)
    let units: Vec<AirUnit> = w
        .aircraft()
        .into_iter()
        .map(|a| AirUnit {
            kind: a.kind.to_string(),
            dead: a.unit.state == UnitState::Dead,
            dying: a.unit.state == UnitState::Dying,
            p: Some(AV3 { x: a.unit.pos[0], y: a.unit.pos[1], z: a.unit.pos[2] }),
            v: AV3 { x: a.unit.vel[0], y: a.unit.vel[1], z: a.unit.vel[2] },
            eng: Some(a.engines.iter().map(|&(n, ab)| Eng { n, ab: Some(ab) }).collect()),
        })
        .collect();
    let e = Ear { x: ear[0], y: ear[1], z: ear[2] };
    ws.air.update(sfx, &units, e, true);
    // the rotorcraft
    let rotary: Vec<_> = w
        .rotary()
        .into_iter()
        .filter(|v| !matches!(v.unit.state, UnitState::Stowed | UnitState::Dead) && !v.crashed)
        .map(|v| {
            let (_, full) = spec_of(v.airframe);
            (
                v.unit.id,
                v.airframe,
                v.unit.pos,
                v.unit.vel,
                v.unit.yaw,
                (v.rotor / full).clamp(0.0, 1.2),
                v.coll,
                v.nacelle,
                v.n1,
            )
        })
        .collect();
    if !native {
        let list: Vec<Rotorcraft> = rotary
            .iter()
            .map(|&(_, kind, p, vel, _, nr, coll, nac, _)| Rotorcraft {
                kind: kind.to_string(),
                x: p[0],
                y: p[1],
                z: p[2],
                vx: Some(vel[0]),
                vy: Some(vel[1]),
                vz: Some(vel[2]),
                nr: Some(nr),
                load: Some(coll),
                nac,
                chirp: false,
            })
            .collect();
        ws.rotor_js.update(sfx, &list, e, time.delta_secs_f64(), 1500.0);
        return;
    }
    let Some(c) = sfx.ctx.as_mut() else { return };
    // native: the nearest three within 2 km get a rotor voice each (kept by unit while it stays among them)
    let mut near: Vec<_> = rotary
        .iter()
        .map(|t| (m::hypot3(t.2[0] - ear[0], t.2[1] - ear[1], t.2[2] - ear[2]), t))
        .filter(|(d, _)| *d < 2000.0)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(3);
    for slot in ws.rotors.iter_mut() {
        if slot.0.is_some_and(|id| !near.iter().any(|(_, t)| t.0 == id)) {
            slot.0 = None;
            slot.2.silence(c);
        }
    }
    for (d, &(id, kind, p, vel, yaw, nr, coll, _, n1)) in near {
        let k = match ws.rotors.iter().position(|s| s.0 == Some(id)) {
            Some(k) => k,
            None => {
                let k = match ws.rotors.iter().position(|s| s.0.is_none() && s.1 == kind) {
                    Some(k) => k,
                    None => {
                        let (spec, _) = spec_of(kind);
                        let wv = match ws.waves.iter().find(|w| w.0 == kind) {
                            Some(w) => w.1.clone(),
                            None => {
                                let wv = RotorVoice::waves(c, &spec);
                                ws.waves.push((kind, wv.clone()));
                                wv
                            }
                        };
                        let (Some(noise), Some(dest)) = (sfx.noise, sfx.master) else { return };
                        ws.rotors.push((None, kind, RotorVoice::new(c, spec, noise, dest, &wv)));
                        ws.rotors.len() - 1
                    }
                };
                ws.rotors[k].0 = Some(id);
                k
            }
        };
        // the listener in the aircraft's frame (its heading only): forward (sin yaw, 0, -cos yaw), right (cos, 0, sin)
        let dv = [ear[0] - p[0], ear[1] - p[1], ear[2] - p[2]];
        let (sy, cy) = yaw.sin_cos();
        let to_frame = |v: [f64; 3]| [v[0] * cy + v[2] * sy, v[1], v[0] * sy - v[2] * cy];
        let rel = to_frame(dv);
        let vrel = to_frame(vel);
        let to = Vec3::new(-dv[0] as f32, -dv[1] as f32, -dv[2] as f32);
        let pan = if d > 1.0 { to.normalize().dot(*r) as f64 } else { 0.0 };
        ws.rotors[k].2.update(
            c,
            &HeliIn {
                nr,
                n1: if n1 > 0.0 { n1 } else { nr.min(1.0) * 0.95 },
                torque: coll.clamp(0.0, 1.0),
                load: 0.6 + 0.8 * coll.clamp(0.0, 1.0),
                tas: m::hypot2(vel[0], vel[2]),
                vs: vel[1],
                nz: 1.0,
                vib: 0.0,
                inside: false,
                rel,
                vrel,
                pan,
                on: 1.0,
            },
        );
    }
}

/// The man on foot (foot.rs, footsound.rs): this frame's calls played in order on the infantry module (built at his
/// first sound on the master and kept, as marine.js `A()`), with the native weight layers; in a `--shot` run on foot
/// each call is also written down with the context's time for the lab ([`Sound::foot_record`]).
pub fn foot(game: Option<NonSendMut<crate::foot::FootGame>>, args: Res<crate::Args>, mut sound: ResMut<Sound>) {
    let Some(mut game) = game else { return };
    let calls = std::mem::take(&mut game.sound.calls);
    if calls.is_empty() {
        return;
    }
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    let Some(c) = sfx.ctx.as_mut() else {
        sound.foot_early += calls.len() as u64;
        return;
    };
    let master = sfx.master;
    let now = c.current_time();
    let f = sound.foot.get_or_insert_with(|| OnFoot::new(c, master));
    if sound.foot_rec.is_none() && args.shot.is_some() && args.foot {
        sound.foot_rec = Some(Vec::new());
    }
    for call in &calls {
        f.play(sfx, sound.native.as_mut().map(|n| &mut n.weight), call);
        if let Some(r) = sound.foot_rec.as_mut() {
            let mut j = call.to_json();
            j["t"] = serde_json::json!(now);
            r.push(j.to_string());
        }
    }
}

// ---- (controls, testui.rs: the pause ducks the sound and the settings' volume applies at once)
impl Sound {
    /// The master volume the sound was started at or last set to (1 = as the game mixes it).
    pub fn volume(&self) -> f32 {
        self.volume
    }
    /// Sets the master volume now (and for a device that opens later).
    pub fn set_volume(&mut self, v: f32) {
        self.volume = v;
        if let Ok(sfx) = self.sfx.get_mut()
            && let Some(vol) = sfx.ctx.as_ref().and_then(|c| c.volume())
        {
            vol.set(v);
        }
    }
}
// ---- (end controls)

impl Sound {
    /// The man on foot's calls of a `--shot` run, one JSON object a line (`t`: the context's time, s), for
    /// `examples/lab.rs`'s `foot-replay`.
    pub fn foot_record(&self) -> Option<String> {
        self.foot_rec.as_ref().map(|r| r.join("\n") + "\n")
    }
}

/// The sound board's list, for the test menu (`testui::entry(page, label, action)` when it is merged): name and what
/// it plays. Each name is `--soundtest <name>`.
pub fn soundtests() -> &'static [(&'static str, &'static str)] {
    ngc_audio::board::LIST
}

/// `--soundtest <name>`: one scenario of the sound board (`ngc_audio::board`) played over and over on the program's
/// own context, native or the JS's (`NGC_SOUND=js`). An unknown name is said in the log with the list.
pub fn board(args: Res<crate::Args>, time: Res<Time>, mut sound: ResMut<Sound>, mut b: Local<Option<Option<Board>>>) {
    let Some(name) = &args.soundtest else { return };
    let sound = &mut *sound;
    let Ok(sfx) = sound.sfx.get_mut() else { return };
    if sfx.ctx.is_none() {
        return;
    }
    let b = b.get_or_insert_with(|| {
        let made = Board::new(name);
        match &made {
            Some(_) => info!("sound: --soundtest {name}"),
            None => warn!(
                "sound: no sound test {name:?}; the list: {}",
                soundtests().iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
            ),
        }
        made
    });
    if let Some(b) = b {
        b.step(sfx, sound.native.as_mut().map(|n| &mut n.weight), time.delta_secs_f64().min(0.1));
    }
}
