//! A helicopter's rotors, turbines and gearbox as a native voice (not a port: the JS's `Sfx::huey` and
//! `rotorsound.js` are the ported voices, kept one switch away). Built on the same graph as the rest of the crate
//! (oscillators with periodic waves, filtered noise, gains driven by automation), driven each frame by the flight
//! model's own state and by where the listener is.
//!
//! What a rotor sounds like, and how this makes it (docs/ngc1980/findings/native-app-sound.md has the measurements):
//! - **The blade-passage thump.** Each blade passing pushes a pressure pulse at the listener: a pulse train at the
//!   blade-passage frequency (the UH-1H's two blades at 324 rpm: 10.8 Hz), heard through its harmonics from about 20
//!   to 200 Hz (the fundamental is felt more than heard). One oscillator per disc runs at the rotor's *revolution*
//!   rate with a periodic wave holding one pulse per blade, each blade slightly different (a two-bladed rotor's two
//!   blades never track exactly: the 1/rev "split" a real Huey has), so the spectrum has the 1/rev sub-harmonic
//!   too. The pulse is a blade's pressure signature (a negative thickness dip with a positive loading lobe behind
//!   it), not a sine.
//! - **Blade slap.** The impulsive crack: blade-vortex interaction (a blade hitting the tip vortex of the one before,
//!   when the wake stays in the disc: descending at moderate speed, a flare, a descending turn) and, at speed, the
//!   advancing tip's compressibility (high-speed impulsive noise, strongest ahead in the disc's plane). An N-shaped
//!   pulse wave per blade (energy from about 200 Hz to 2 kHz) and noise gated by a narrow pulse on the same
//!   revolution, both scaled by the slap computed from the state.
//! - **Rotor wash.** Broadband noise (the air) chopped at the blade rate: noise through a gain whose gain is
//!   modulated by a pulse on the same revolution (deeper outside than in the seat).
//! - **Tail rotor** (its own pulse wave at its own rate: the UH-1H's 55 Hz buzz), **gearbox** (mesh tones tied to the
//!   rotor's speed), **turbine** (a whine tied to N1, an exhaust roar tied to torque), each with its own place: the
//!   slap ahead, the exhaust behind, the tail rotor to the side and behind, the gearbox and the structure's thump in
//!   the seat.
//! - **Inside against outside.** In the seat the structure carries the thump (low-passed and lifted), the canopy and
//!   the helmet take the top off everything airborne, the turbine sits behind, the gearbox above. Outside it is all
//!   there, with the direction it is heard from, the inverse-distance law, the air's absorption of the highs (a far
//!   helicopter is a thud) and Doppler on each disc separately (a tandem's two rotors beat on a pass).
//!
//! The oscillators of a disc are made and started in the same call and always get the same frequency automation, so
//! they stay phase-locked: the chop of the wash and the crack sit on the thump's pulses.

use crate::{AudioCtx, Buffer, Node, Wave};

const C_SOUND: f64 = 340.0;
/// The distance (m) at which the outside levels below are set.
const REF_DIST: f64 = 30.0;
/// The turbulence's noise is about 0.0153 RMS: this scales it to 1.
const LFO_K: f64 = 65.0;

/// One rotor disc.
#[derive(Clone, Copy, Debug)]
pub struct Disc {
    pub blades: usize,
    /// at 100 % rotor speed
    pub rpm: f64,
    pub radius: f64,
    /// its hub in the aircraft's frame (m): x right, y up, z forward
    pub at: [f64; 3],
    /// each blade's strength (the blades' track split)
    pub track: &'static [f64],
    /// where its blades sit in the revolution against the first disc's (fraction of a revolution: a tandem's
    /// interleave)
    pub phase: f64,
}

/// A rotorcraft's sound: its discs, its tail rotor, its engines and gearbox, and the voice's levels.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub mains: &'static [Disc],
    pub tail: Option<Disc>,
    /// the gas producer's shaft (Hz at 100 % N1) and the order of it heard as the whine
    pub n1_hz: f64,
    pub whine_order: f64,
    pub engines: usize,
    /// gear-mesh tones: (Hz at 100 % rotor speed, level)
    pub gears: &'static [(f64, f64)],
    /// levels (linear, at 30 m outside): thump, slap, wash, tail rotor, turbine whine, exhaust, gearbox
    pub thump: f64,
    pub slap: f64,
    pub wash: f64,
    pub tail_level: f64,
    pub whine: f64,
    pub exhaust: f64,
    pub gearbox: f64,
}

/// UH-1H: two main blades at 324 rpm (10.8 blade passages a second), 7.32 m radius (TM 55-1520-210-10: 48 ft
/// diameter); two tail blades at 1,654 rpm (55 Hz), on the left of the fin; one T53-L-13 (N1 25,150 rpm at 100 %).
/// The gear-mesh frequencies are estimates (no tooth counts at hand): a planetary mesh near 535 Hz and the input bevel
/// near 2.5 kHz.
pub const UH1H: Spec = Spec {
    name: "UH-1H",
    mains: &[Disc { blades: 2, rpm: 324.0, radius: 7.32, at: [0.0, 2.6, 0.3], track: &[1.0, 0.9], phase: 0.0 }],
    tail: Some(Disc { blades: 2, rpm: 1654.0, radius: 1.3, at: [-0.45, 1.9, -11.6], track: &[1.0, 0.95], phase: 0.0 }),
    n1_hz: 25150.0 / 60.0,
    whine_order: 7.0,
    engines: 1,
    gears: &[(535.0, 1.0), (2530.0, 0.6)],
    thump: 0.55,
    slap: 0.32,
    wash: 0.42,
    tail_level: 0.06,
    whine: 0.008,
    exhaust: 0.05,
    gearbox: 0.006,
};

/// CH-46E: two three-bladed rotors in tandem at 264 rpm (13.2 blade passages a second each), 7.62 m radius, hubs
/// about 10 m apart, the blades interleaved (the synchronising shaft keeps them a sixth of a revolution apart);
/// two T58s.
pub const CH46E: Spec = Spec {
    name: "CH-46E",
    mains: &[
        Disc { blades: 3, rpm: 264.0, radius: 7.62, at: [0.0, 3.6, 5.1], track: &[1.0, 0.94, 0.97], phase: 0.0 },
        Disc { blades: 3, rpm: 264.0, radius: 7.62, at: [0.0, 4.6, -5.1], track: &[0.96, 1.0, 0.92], phase: 1.0 / 6.0 },
    ],
    tail: None,
    n1_hz: 26300.0 / 60.0,
    whine_order: 6.0,
    engines: 2,
    gears: &[(420.0, 1.0), (1900.0, 0.5)],
    thump: 0.5,
    slap: 0.25,
    wash: 0.11,
    tail_level: 0.0,
    whine: 0.014,
    exhaust: 0.05,
    gearbox: 0.006,
};

/// MV-22B in helicopter mode: two three-bladed proprotors at 412 rpm (20.6 Hz), 5.8 m radius, 14 m apart; two AE
/// 1107Cs. (In aeroplane mode the program passes a lower `nr`: 333 rpm.)
pub const MV22: Spec = Spec {
    name: "MV-22B",
    mains: &[
        Disc { blades: 3, rpm: 412.0, radius: 5.8, at: [7.0, 2.5, 0.0], track: &[1.0, 0.95, 0.97], phase: 0.0 },
        Disc { blades: 3, rpm: 412.0, radius: 5.8, at: [-7.0, 2.5, 0.0], track: &[0.97, 1.0, 0.94], phase: 0.25 },
    ],
    tail: None,
    n1_hz: 23000.0 / 60.0,
    whine_order: 8.0,
    engines: 2,
    gears: &[(610.0, 1.0)],
    thump: 0.45,
    slap: 0.3,
    wash: 0.12,
    tail_level: 0.0,
    whine: 0.012,
    exhaust: 0.06,
    gearbox: 0.004,
};

/// The WASP (the game's small rotary drone): four two-bladed fans at about 5,400 rpm (180 Hz blade passages),
/// slightly out of step so that they beat; an electric drive (no turbine; a motor whine instead).
pub const WASP: Spec = Spec {
    name: "WASP",
    mains: &[
        Disc { blades: 2, rpm: 5400.0, radius: 0.35, at: [0.6, 0.3, 0.6], track: &[1.0, 0.9], phase: 0.0 },
        Disc { blades: 2, rpm: 5455.0, radius: 0.35, at: [-0.6, 0.3, 0.6], track: &[1.0, 0.93], phase: 0.3 },
        Disc { blades: 2, rpm: 5370.0, radius: 0.35, at: [0.6, 0.3, -0.6], track: &[0.95, 1.0], phase: 0.6 },
        Disc { blades: 2, rpm: 5420.0, radius: 0.35, at: [-0.6, 0.3, -0.6], track: &[1.0, 0.92], phase: 0.1 },
    ],
    tail: None,
    n1_hz: 0.0,
    whine_order: 0.0,
    engines: 0,
    gears: &[(1440.0, 1.0)],
    thump: 0.06,
    slap: 0.02,
    wash: 0.05,
    tail_level: 0.0,
    whine: 0.0,
    exhaust: 0.0,
    gearbox: 0.01,
};

/// What the voice is told each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct HeliIn {
    /// rotor speed, fraction of 100 %
    pub nr: f64,
    /// gas producer speed, fraction of 100 %
    pub n1: f64,
    /// engine torque, fraction of the maximum (the UH-1H's gauge / 60 psi)
    pub torque: f64,
    /// rotor thrust over weight (1 in a steady hover)
    pub load: f64,
    /// airspeed (m/s)
    pub tas: f64,
    /// vertical speed (m/s, up +)
    pub vs: f64,
    /// load factor (g)
    pub nz: f64,
    /// the flight model's vibration (0..1: retreating-blade stall, settling, mast bumping)
    pub vib: f64,
    /// the listener is in the cabin
    pub inside: bool,
    /// the listener's position in the aircraft's frame (m: x right, y up, z forward)
    pub rel: [f64; 3],
    /// the aircraft's velocity relative to the listener, in the aircraft's frame (m/s)
    pub vrel: [f64; 3],
    /// where the listener hears it (-1 left .. 1 right)
    pub pan: f64,
    /// the voice's level (0 = silent, 1 = full)
    pub on: f64,
}

/// What the voice computed at its last update (for tests, the lab and the report).
#[derive(Clone, Copy, Debug, Default)]
pub struct HeliOut {
    pub slap: f64,
    pub bvi: f64,
    pub hsi: f64,
    pub tip_mach: f64,
    pub dist: f64,
    pub doppler: f64,
}

/// One period of a shape `s(phi)` (phi in [0, 1)) as a periodic wave's coefficients, up to `n` harmonics, sampled
/// at 4096 points. Returns the coefficients and the shape's mean over its peak-to-peak range (for gates).
fn coeffs(shape: &dyn Fn(f64) -> f64, n: usize) -> (Vec<f32>, Vec<f32>, f64) {
    const N: usize = 4096;
    let s: Vec<f64> = (0..N).map(|i| shape(i as f64 / N as f64)).collect();
    let mean = s.iter().sum::<f64>() / N as f64;
    let (lo, hi) = s.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let mut re = vec![0.0f32; n + 1];
    let mut im = vec![0.0f32; n + 1];
    for k in 1..=n {
        let (mut a, mut b) = (0.0, 0.0);
        for (i, v) in s.iter().enumerate() {
            let w = std::f64::consts::TAU * (k * i % N) as f64 / N as f64;
            a += v * w.cos();
            b += v * w.sin();
        }
        re[k] = (2.0 * a / N as f64) as f32;
        im[k] = (2.0 * b / N as f64) as f32;
    }
    (re, im, if hi > lo { (mean - lo) / (hi - lo) } else { 0.0 })
}

/// The distance from `phi` to the nearest `at` on the circle of one revolution (signed, in revolutions).
fn wrap(phi: f64, at: f64) -> f64 {
    let d = phi - at;
    d - d.round()
}

/// The waves of one disc (built once per disc shape; kept by the context for ever, so a voice made again reuses
/// nothing but is cheap to remake from these).
#[derive(Clone, Copy, Debug)]
pub struct DiscWaves {
    thump: Wave,
    slap: Wave,
    gate: Wave,
    gate_mean: f64,
    crack: Wave,
    crack_mean: f64,
}

impl DiscWaves {
    pub fn new(c: &mut AudioCtx, d: &Disc) -> DiscWaves {
        let b = d.blades as f64;
        let blades: Vec<(f64, f64)> =
            (0..d.blades).map(|i| (i as f64 / b + d.phase, d.track.get(i).copied().unwrap_or(1.0))).collect();
        let g = |x: f64, s: f64| (-0.5 * (x / s) * (x / s)).exp();
        // the pulse widths in revolutions, scaled with the blade passage (a 2-bladed rotor's passage is half a rev)
        let per = 1.0 / b;
        let (st, ss, sg, sc) = (0.024 * per, 0.0036 * per, 0.075 * per, 0.012 * per);
        // the blade's pressure signature: a dip with a lobe either side (zero area: its energy in the harmonics
        // from ~5 to ~30 times the blade rate, as a real rotor's), on a broader dip (the felt fundamental)
        let thump = |phi: f64| {
            blades
                .iter()
                .map(|&(at, a)| {
                    let x = wrap(phi, at);
                    let h = (x / st) * (x / st);
                    a * (-(1.0 - h) * g(x, st) - 0.3 * g(x - 0.5 * st, 1.8 * st))
                })
                .sum::<f64>()
        };
        let slap = |phi: f64| {
            blades
                .iter()
                .map(|&(at, a)| {
                    let x = wrap(phi, at);
                    -a * (x / ss) * g(x, ss)
                })
                .sum::<f64>()
        };
        let gate = |phi: f64| blades.iter().map(|&(at, a)| a * g(wrap(phi, at), sg)).sum::<f64>();
        let crack = |phi: f64| blades.iter().map(|&(at, a)| a * a * g(wrap(phi, at), sc)).sum::<f64>();
        // harmonics of the revolution: enough for the thump to 400 Hz, the slap to ~3 kHz on the slowest rotor
        let hz = d.rpm / 60.0;
        let n = |top: f64| ((top / hz).ceil() as usize).clamp(8, 1024);
        let mk = |c: &mut AudioCtx, sh: &dyn Fn(f64) -> f64, top: f64| {
            let (re, im, mean) = coeffs(sh, n(top));
            (c.create_periodic_wave(&re, &im, Some(false)), mean)
        };
        let (thump, _) = mk(c, &thump, 400.0);
        let (slap, _) = mk(c, &slap, 3000.0);
        let (gate, gate_mean) = mk(c, &gate, 600.0);
        let (crack, crack_mean) = mk(c, &crack, 3000.0);
        DiscWaves { thump, slap, gate, gate_mean, crack, crack_mean }
    }
}

struct DiscNodes {
    oscs: [Node; 4],
    /// the turbulence: the shared slow noise into the four oscillators' frequency (identically: they stay locked)
    /// and into the thump's level
    fm: Node,
    am: Node,
    /// thump, slap: their outside and inside gains
    thump_out: Node,
    thump_in: Node,
    slap_out: Node,
    slap_in: Node,
    /// the wash's gain and its modulation depth (a gain into the wash gain's `gain`)
    wash_g: Node,
    wash_d: Node,
    crack_g: Node,
    crack_d: Node,
    waves: DiscWaves,
    disc: Disc,
}

/// A started noise source (the shared 2 s noise, looped, from a random place) through a filter.
fn noise(c: &mut AudioCtx, buf: Buffer, ty: &str, f: f64, q: f64) -> (Node, Node) {
    let s = c.create_buffer_source();
    c.set_buffer(s, Some(buf));
    c.set_loop(s, true);
    let fl = c.create_biquad_filter();
    c.set_type(fl, ty);
    c.set_value(fl.frequency(), f);
    c.set_value(fl.Q(), q);
    c.connect(s, fl);
    let r = (c.random)();
    c.start_offset(s, 0.0, r * 1.9);
    (s, fl)
}

fn gain(c: &mut AudioCtx, v: f64) -> Node {
    let g = c.create_gain();
    c.set_value(g.gain(), v);
    g
}

fn filter(c: &mut AudioCtx, ty: &str, f: f64, q: f64) -> Node {
    let fl = c.create_biquad_filter();
    c.set_type(fl, ty);
    c.set_value(fl.frequency(), f);
    c.set_value(fl.Q(), q);
    fl
}

fn smooth(x: f64, a: f64, b: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A rotorcraft's native voice. See the module's notes.
pub struct RotorVoice {
    pub spec: Spec,
    discs: Vec<DiscNodes>,
    tail: Option<DiscNodes>,
    /// the noise sources (the wash's and the crack's rates follow the first disc's Doppler factor)
    wash_src: Node,
    crack_src: Node,
    ex_src: Node,
    lfo_src: Node,
    whine: Vec<Node>,
    whine_out: Node,
    whine_in: Node,
    exhaust_f: Node,
    exhaust_out: Node,
    exhaust_in: Node,
    gears: Vec<Node>,
    gear_out: Node,
    gear_in: Node,
    wash_out: Node,
    wash_in: Node,
    /// outside: the air's low-pass, the panner, the distance; inside: the canopy's low-pass and the structure's path
    air: Node,
    pan: Node,
    out_g: Node,
    cab_g: Node,
    structure_g: Node,
    master: Node,
    all: Vec<Node>,
    pub last: HeliOut,
}

impl RotorVoice {
    /// Makes the voice on `c`, connected to `dest`, silent until [`RotorVoice::update`]. `noise`: a buffer of white
    /// noise (`Sfx::noise`). `waves`: one [`DiscWaves`] per main disc and one for the tail rotor (if any), in order
    /// (make them with [`RotorVoice::waves`] once and keep them).
    pub fn new(c: &mut AudioCtx, spec: Spec, noise_buf: Buffer, dest: Node, waves: &[DiscWaves]) -> RotorVoice {
        let mut all = Vec::new();
        let master = gain(c, 0.0);
        c.connect(master, dest);
        // outside: everything airborne -> air absorption -> pan -> distance; inside: the canopy and helmet
        let out_sum = gain(c, 1.0);
        let air = filter(c, "lowpass", 16000.0, 0.6);
        let pan = c.create_stereo_panner();
        let out_g = gain(c, 0.0);
        c.connect(out_sum, air);
        c.connect(air, pan);
        c.connect(pan, out_g);
        c.connect(out_g, master);
        let cab_sum = gain(c, 1.0);
        let canopy = filter(c, "lowpass", 1900.0, 0.5);
        let cab_g = gain(c, 0.0);
        c.connect(cab_sum, canopy);
        c.connect(canopy, cab_g);
        c.connect(cab_g, master);
        // the structure: the thump through the airframe, below ~150 Hz, lifted at the bottom
        let st_sum = gain(c, 1.0);
        let st_lp = filter(c, "lowpass", 150.0, 0.8);
        let st_shelf = filter(c, "lowshelf", 70.0, 0.7);
        c.set_value(st_shelf.gain(), 6.0);
        let structure_g = gain(c, 0.0);
        c.connect(st_sum, st_lp);
        c.connect(st_lp, st_shelf);
        c.connect(st_shelf, structure_g);
        c.connect(structure_g, master);
        all.extend([master, out_sum, air, pan, out_g, cab_sum, canopy, cab_g, st_sum, st_lp, st_shelf, structure_g]);

        // the shared noises: the wash (the air moved by the disc) and the crack's band
        // the wash's band: no hard edges. A gentle low-pass (one stage, Q 0.5: 12 dB an octave from ~1.2 kHz) and a
        // faint high band above 2.5 kHz (the air's hiss, chopped as well, as the recording's chop reaches 8 kHz), on a
        // high-pass at 60 Hz that rolls off over an octave
        let (wash_src, wash_f0) = noise(c, noise_buf, "lowpass", 1200.0, 0.5);
        let wash_f = gain(c, 1.0);
        c.connect(wash_f0, wash_f);
        let wash_air = filter(c, "highpass", 2500.0, 0.5);
        let wash_air_g = gain(c, 0.07);
        c.connect(wash_src, wash_air);
        c.connect(wash_air, wash_air_g);
        c.connect(wash_air_g, wash_f);
        let wash_hp = filter(c, "highpass", 60.0, 0.5);
        c.connect(wash_f, wash_hp);
        all.extend([wash_air, wash_air_g]);
        let wash_out = gain(c, 1.0);
        let wash_in = gain(c, 0.0);
        let wash_sum = gain(c, 1.0);
        c.connect(wash_sum, wash_out);
        c.connect(wash_sum, wash_in);
        c.connect(wash_out, out_sum);
        c.connect(wash_in, cab_sum);
        let (crack_src, crack_f) = noise(c, noise_buf, "bandpass", 1500.0, 0.6);
        let crack_sum = gain(c, 1.0);
        c.connect(crack_sum, out_sum);
        let crack_in = gain(c, 0.9);
        c.connect(crack_sum, crack_in);
        c.connect(crack_in, cab_sum);
        all.extend([
            wash_src, wash_f0, wash_f, wash_hp, wash_out, wash_in, wash_sum, crack_src, crack_f, crack_sum, crack_in,
        ]);

        // the turbulence: slow noise (the 2 s noise played at 0.37 and low-passed at 4 Hz: about 0.0153 RMS, scaled to
        // 1 by LFO_K): the governor's hunting and the air's gusts, a little different every blade passage
        let lfo_src = c.create_buffer_source();
        c.set_buffer(lfo_src, Some(noise_buf));
        c.set_loop(lfo_src, true);
        c.set_value(lfo_src.playback_rate(), 0.37);
        let lfo = filter(c, "lowpass", 4.0, 0.7071);
        c.connect(lfo_src, lfo);
        c.start(lfo_src);
        all.extend([lfo_src, lfo]);
        let mk_disc = |c: &mut AudioCtx, d: Disc, w: DiscWaves, tail: bool, all: &mut Vec<Node>| -> DiscNodes {
            let mk_osc = |c: &mut AudioCtx, wave: Wave| {
                let o = c.create_oscillator();
                c.set_periodic_wave(o, wave);
                c.set_value(o.frequency(), d.rpm / 60.0);
                o
            };
            let oscs = [mk_osc(c, w.thump), mk_osc(c, w.slap), mk_osc(c, w.gate), mk_osc(c, w.crack)];
            let fm = gain(c, 0.0);
            c.connect(lfo, fm);
            for o in oscs {
                c.connect_param(fm, o.frequency());
                c.start(o);
            }
            let thump_out = gain(c, 0.0);
            let thump_in = gain(c, 0.0);
            let am = gain(c, 0.0);
            c.connect(lfo, am);
            c.connect_param(am, thump_out.gain());
            c.connect_param(am, thump_in.gain());
            c.connect(oscs[0], thump_out);
            c.connect(oscs[0], thump_in);
            c.connect(thump_out, out_sum);
            c.connect(thump_in, if tail { cab_sum } else { st_sum });
            let slap_hp = filter(c, "highpass", if tail { 90.0 } else { 160.0 }, 0.6);
            c.connect(oscs[1], slap_hp);
            let slap_out = gain(c, 0.0);
            let slap_in = gain(c, 0.0);
            c.connect(slap_hp, slap_out);
            c.connect(slap_hp, slap_in);
            c.connect(slap_out, out_sum);
            c.connect(slap_in, cab_sum);
            // the wash through this disc's chop (and the crack noise through its narrow gate)
            let wash_g = gain(c, 0.0);
            let wash_d = gain(c, 0.0);
            c.connect(if tail { crack_f } else { wash_hp }, wash_g);
            c.connect(oscs[2], wash_d);
            c.connect_param(wash_d, wash_g.gain());
            c.connect(wash_g, wash_sum);
            let crack_g = gain(c, 0.0);
            let crack_d = gain(c, 0.0);
            c.connect(crack_f, crack_g);
            c.connect(oscs[3], crack_d);
            c.connect_param(crack_d, crack_g.gain());
            c.connect(crack_g, crack_sum);
            all.extend(oscs);
            all.extend([fm, am]);
            all.extend([thump_out, thump_in, slap_hp, slap_out, slap_in, wash_g, wash_d, crack_g, crack_d]);
            DiscNodes {
                oscs,
                fm,
                am,
                thump_out,
                thump_in,
                slap_out,
                slap_in,
                wash_g,
                wash_d,
                crack_g,
                crack_d,
                waves: w,
                disc: d,
            }
        };
        let discs: Vec<DiscNodes> =
            spec.mains.iter().zip(waves.iter()).map(|(d, w)| mk_disc(c, *d, *w, false, &mut all)).collect();
        let tail = spec.tail.zip(waves.get(spec.mains.len()).copied()).map(|(d, w)| mk_disc(c, d, w, true, &mut all));

        // the turbines: a whine (a triangle at an order of N1, band-passed) and the exhaust (low-passed noise)
        let whine_sum = gain(c, 1.0);
        let whine_bp = filter(c, "bandpass", 3000.0, 1.2);
        c.connect(whine_sum, whine_bp);
        let mut whine = Vec::new();
        for k in 0..spec.engines {
            let o = c.create_oscillator();
            c.set_type(o, "triangle");
            c.set_value(o.frequency(), 100.0 + k as f64);
            c.connect(o, whine_sum);
            c.start(o);
            whine.push(o);
        }
        let whine_out = gain(c, 0.0);
        let whine_in = gain(c, 0.0);
        c.connect(whine_bp, whine_out);
        c.connect(whine_bp, whine_in);
        c.connect(whine_out, out_sum);
        c.connect(whine_in, cab_sum);
        let (ex_src, exhaust_f) = noise(c, noise_buf, "lowpass", 420.0, 0.7);
        let exhaust_out = gain(c, 0.0);
        let exhaust_in = gain(c, 0.0);
        c.connect(exhaust_f, exhaust_out);
        c.connect(exhaust_f, exhaust_in);
        c.connect(exhaust_out, out_sum);
        c.connect(exhaust_in, cab_sum);
        all.extend([whine_sum, whine_bp, whine_out, whine_in, ex_src, exhaust_f, exhaust_out, exhaust_in]);
        all.extend(whine.iter().copied());
        // the gearbox: sines at the mesh frequencies
        let gear_sum = gain(c, 1.0);
        let mut gears = Vec::new();
        for (k, &(_, lv)) in spec.gears.iter().enumerate() {
            let o = c.create_oscillator();
            c.set_type(o, if k == 0 { "triangle" } else { "sine" });
            let g = gain(c, lv);
            c.connect(o, g);
            c.connect(g, gear_sum);
            c.start(o);
            gears.push(o);
            all.extend([o, g]);
        }
        let gear_out = gain(c, 0.0);
        let gear_in = gain(c, 0.0);
        c.connect(gear_sum, gear_out);
        c.connect(gear_sum, gear_in);
        c.connect(gear_out, out_sum);
        c.connect(gear_in, cab_sum);
        all.extend([gear_sum, gear_out, gear_in]);

        RotorVoice {
            spec,
            discs,
            tail,
            wash_src,
            crack_src,
            ex_src,
            lfo_src,
            whine,
            whine_out,
            whine_in,
            exhaust_f,
            exhaust_out,
            exhaust_in,
            gears,
            gear_out,
            gear_in,
            wash_out,
            wash_in,
            air,
            pan,
            out_g,
            cab_g,
            structure_g,
            master,
            all,
            last: HeliOut::default(),
        }
    }

    /// The waves a voice of `spec` needs (main discs, then the tail rotor): build once per spec, pass to every
    /// [`RotorVoice::new`].
    pub fn waves(c: &mut AudioCtx, spec: &Spec) -> Vec<DiscWaves> {
        spec.mains.iter().chain(spec.tail.iter()).map(|d| DiscWaves::new(c, d)).collect()
    }

    /// Drive the voice for this frame. See [`HeliIn`].
    pub fn update(&mut self, c: &mut AudioCtx, o: &HeliIn) {
        let t = c.current_time();
        let tc = 0.05;
        let sp = |c: &mut AudioCtx, p: crate::Param, v: f64| {
            c.set_target_at_time(p, if v.is_finite() { v } else { 0.0 }, t, tc)
        };
        let s = &self.spec;
        let nr = o.nr.max(0.0);
        let rot = (nr * 1.05).min(1.0);
        let ld = o.load.clamp(0.0, 2.0);
        let r = o.rel;
        let dist = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt().max(0.5);
        let (fw, el, side) = (r[2] / dist, r[1] / dist, r[0].abs() / dist);

        // ---- blade slap: blade-vortex interaction and the advancing tip
        let disc0 = s.mains[0];
        let omega_r = disc0.rpm / 60.0 * std::f64::consts::TAU * disc0.radius * nr;
        let tip_mach = (omega_r + o.tas.max(0.0)) / C_SOUND;
        let hsi = smooth(tip_mach, 0.80, 0.93);
        // the wake stays in the disc when descending at moderate speed (most at ~ -2.5 m/s and 15-35 m/s), in a flare
        // or a descending turn (load factor over 1 while sinking), and when the model's vibration says so
        let sink = smooth(-o.vs, 0.5, 2.5) * (1.0 - smooth(-o.vs, 6.0, 10.0));
        let spd_win = smooth(o.tas, 6.0, 15.0) * (1.0 - smooth(o.tas, 40.0, 55.0));
        let turn = smooth(o.nz, 1.08, 1.5) * (0.4 + 0.6 * smooth(-o.vs, 0.0, 2.0));
        let bvi = ((sink * spd_win) + turn * 0.8 + o.vib * 0.6).min(1.0) * rot;
        // the slap is heard where it radiates: BVI ahead and below the disc; HSI ahead, in the disc's plane
        let dir_bvi = if o.inside { 1.0 } else { (0.55 + 0.45 * fw.max(-0.2)) * (0.7 + 0.3 * (-el).max(0.0)) };
        let dir_hsi = if o.inside { 0.7 } else { fw.max(0.0).powf(1.5) * (1.0 - el.abs()).powi(2) };
        let slap = rot * rot * (0.12 + 0.88 * bvi * dir_bvi + 1.2 * hsi * dir_hsi + 0.25 * (ld - 1.0).max(0.0));

        // ---- outside: distance, air, direction
        let dgain = REF_DIST / dist.max(6.0);
        // ISO 9613-1 at 20 C / 70 %, roughly: alpha(f) ~ 2e-9 f^2 dB/m; the low-pass sits where alpha * d = 3 dB
        let air_f = (3.0 / (2e-9 * dist)).sqrt().clamp(400.0, 18000.0);
        let (inside, out_k, in_k) = if o.inside { (true, 0.0, 1.0) } else { (false, 1.0, 0.0) };
        let thump_dir = 0.8 + 0.2 * (-el).max(0.0);
        let exhaust_dir = 0.35 + 0.65 * (-fw).max(0.0);
        let intake_dir = 0.6 + 0.4 * fw.max(0.0);
        let tail_dir = 0.55 + 0.25 * side + 0.2 * (-fw).max(0.0);

        sp(c, self.master.gain(), o.on.clamp(0.0, 4.0));
        sp(c, self.out_g.gain(), out_k * dgain * 0.8);
        sp(c, self.cab_g.gain(), in_k * 0.6);
        sp(c, self.structure_g.gain(), in_k * 0.4);
        sp(c, self.air.frequency(), air_f);
        sp(c, self.pan.pan(), if inside { 0.0 } else { o.pan.clamp(-1.0, 1.0) });

        // ---- each disc, with its own Doppler factor
        let dop_at = |at: [f64; 3]| {
            let d = [r[0] - at[0], r[1] - at[1], r[2] - at[2]];
            let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.5);
            let closing = (o.vrel[0] * d[0] + o.vrel[1] * d[1] + o.vrel[2] * d[2]) / n;
            if inside { 1.0 } else { (C_SOUND / (C_SOUND - closing.clamp(-150.0, 150.0))).clamp(0.6, 1.8) }
        };
        let mut dop0 = 1.0;
        let wash_depth = if inside { 0.65 } else { 0.78 };
        let n_main = self.discs.len() as f64;
        // each disc's own distance (a tandem's nearer rotor is the louder: its blade rate shows through the
        // interleave)
        let near = |at: [f64; 3]| {
            if inside {
                1.0
            } else {
                let d = [r[0] - at[0], r[1] - at[1], r[2] - at[2]];
                (dist / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(3.0)).clamp(0.5, 2.0)
            }
        };
        for (i, d) in self.discs.iter().enumerate() {
            let dop = dop_at(d.disc.at);
            let nk = near(d.disc.at);
            if i == 0 {
                dop0 = dop;
            }
            let f = (d.disc.rpm / 60.0 * nr * dop).max(0.05);
            for osc in d.oscs {
                sp(c, osc.frequency(), f);
            }
            // +-1.2 % of the revolution rate (RMS), and the thump's level +-15 %
            sp(c, d.fm.gain(), f * 0.012 * LFO_K);
            let k = nk / n_main.sqrt();
            let thump = s.thump * k * rot * rot * (0.55 + 0.45 * ld.min(1.6)) * (1.0 + 0.5 * bvi);
            sp(c, d.thump_out.gain(), thump * thump_dir);
            sp(c, d.thump_in.gain(), thump * 0.9);
            sp(c, d.am.gain(), thump * 0.15 * LFO_K);
            let sl = s.slap * k * slap;
            sp(c, d.slap_out.gain(), sl);
            sp(c, d.slap_in.gain(), sl * 1.1);
            let wash = s.wash * k * rot * rot * (0.6 + 0.4 * ld.min(1.6));
            sp(c, d.wash_g.gain(), wash * (1.0 - wash_depth + wash_depth * d.waves.gate_mean));
            sp(c, d.wash_d.gain(), wash * wash_depth * (1.0 - d.waves.gate_mean));
            let cr = s.slap * k * 0.5 * rot * rot * (0.6 * bvi * dir_bvi + 0.9 * hsi * dir_hsi);
            sp(c, d.crack_g.gain(), cr * d.waves.crack_mean);
            sp(c, d.crack_d.gain(), cr * (1.0 - d.waves.crack_mean));
        }
        if let Some(d) = &self.tail {
            let dop = dop_at(d.disc.at);
            let f = (d.disc.rpm / 60.0 * nr * dop).max(0.05);
            for osc in d.oscs {
                sp(c, osc.frequency(), f);
            }
            // the tail rotor's thrust follows the main rotor's torque
            let tl = s.tail_level * rot * rot * (0.6 + 0.6 * o.torque.clamp(0.0, 1.2));
            sp(c, d.thump_out.gain(), tl * tail_dir);
            sp(c, d.thump_in.gain(), tl * 0.25);
            sp(c, d.slap_out.gain(), tl * 0.5 * tail_dir);
            sp(c, d.slap_in.gain(), tl * 0.1);
            // its buzz on the wash noise's band (the narrow band of the crack noise, chopped at 55 Hz)
            sp(c, d.wash_g.gain(), tl * 0.3 * d.waves.gate_mean);
            sp(c, d.wash_d.gain(), tl * 0.3 * (1.0 - d.waves.gate_mean));
            sp(c, d.crack_g.gain(), 0.0);
            sp(c, d.crack_d.gain(), 0.0);
        }
        sp(c, self.wash_out.gain(), 1.0);
        sp(c, self.wash_in.gain(), 0.55);
        sp(c, self.wash_src.playback_rate(), dop0);
        sp(c, self.crack_src.playback_rate(), dop0);

        // ---- turbine, exhaust, gearbox
        let n1 = o.n1.max(0.0);
        for (k, w) in self.whine.iter().enumerate() {
            sp(c, w.frequency(), (s.n1_hz * s.whine_order * n1 * (1.0 + 0.004 * k as f64) * dop0).max(1.0));
        }
        let whine = s.whine * smooth(n1, 0.05, 0.5);
        sp(c, self.whine_out.gain(), whine * intake_dir);
        sp(c, self.whine_in.gain(), whine * 1.4);
        let ex = s.exhaust * smooth(n1, 0.3, 0.7) * (0.45 + 0.55 * o.torque.clamp(0.0, 1.2));
        sp(c, self.exhaust_out.gain(), ex * exhaust_dir);
        sp(c, self.exhaust_in.gain(), ex * 0.5);
        sp(c, self.exhaust_f.frequency(), 300.0 + 350.0 * o.torque.clamp(0.0, 1.2));
        for (g, &(hz, _)) in self.gears.iter().zip(s.gears) {
            sp(c, g.frequency(), (hz * nr * dop0).max(1.0));
        }
        let gb = s.gearbox * rot * (0.6 + 0.4 * o.torque.clamp(0.0, 1.2));
        sp(c, self.gear_out.gain(), gb * 0.15);
        sp(c, self.gear_in.gain(), gb * 3.0);

        self.last = HeliOut { slap, bvi, hsi, tip_mach, dist, doppler: dop0 };
    }

    /// Fade the voice out (it keeps running, silent).
    pub fn silence(&mut self, c: &mut AudioCtx) {
        let t = c.current_time();
        c.set_target_at_time(self.master.gain(), 0.0, t, 0.1);
    }

    /// Stop and give back every node (the voice is done with).
    pub fn release(self, c: &mut AudioCtx) {
        let t = c.current_time();
        for d in self.discs.iter().chain(self.tail.iter()) {
            for o in d.oscs {
                c.stop_at(o, t + 0.2);
            }
        }
        for o in self
            .whine
            .iter()
            .chain(self.gears.iter())
            .chain([self.wash_src, self.crack_src, self.ex_src, self.lfo_src].iter())
        {
            c.stop_at(*o, t + 0.2);
        }
        c.set_target_at_time(self.master.gain(), 0.0, t, 0.05);
        for n in self.all {
            c.release(n);
        }
    }
}
