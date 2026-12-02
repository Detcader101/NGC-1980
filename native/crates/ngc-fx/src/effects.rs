//! renderkit/effects.js `PARTICLE_PRESETS` and `createParticleSystem`, as rule and number: the presets, an emitter's
//! parameters (preset fields overridden by the options), the per-particle buffers its generator fills (origin,
//! velocity, two seeds), the uniforms and the kind (the shader's `RK_KIND`). And renderkit/gamefx.js's systems: the
//! fire, ember and burst slots and the rotor wash, with the buffers gamefx.js overwrites.
//!
//! The particles move on the GPU: [`motion`] is the vertex shader's motion and [`look`] the fragment shader's alpha
//! and tint, as Rust functions the program's shader can be checked against. **Transcribed, no golden** (the JS has
//! no CPU version of them; a JS mirror written for the purpose would not be an oracle).

use ngc_core::jsmath::{cos, max, sin, to_uint32};
use ngc_core::three::Color;

/// The kinds, in `PARTICLE_PRESETS` order (the index is the shader's `RK_KIND`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Smoke = 0,
    Dust = 1,
    Fire = 2,
    Sparks = 3,
    Rain = 4,
    Snow = 5,
    Temporal = 6,
}

impl Kind {
    pub const ALL: [Kind; 7] =
        [Kind::Smoke, Kind::Dust, Kind::Fire, Kind::Sparks, Kind::Rain, Kind::Snow, Kind::Temporal];
    pub fn name(self) -> &'static str {
        ["smoke", "dust", "fire", "sparks", "rain", "snow", "temporal"][self as usize]
    }
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.iter().copied().find(|k| k.name() == s)
    }
}

/// One preset (colours as sRGB hex).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub color: u32,
    pub end_color: u32,
    pub size: f64,
    pub speed: f64,
    pub gravity: f64,
    pub life: f64,
    pub opacity: f64,
    pub additive: bool,
    pub stretch: Option<f64>,
}

const fn pr(color: u32, end_color: u32, size: f64, speed: f64, gravity: f64, life: f64, opacity: f64) -> Preset {
    Preset { color, end_color, size, speed, gravity, life, opacity, additive: false, stretch: None }
}

/// `PARTICLE_PRESETS`, indexed by [`Kind`].
pub const PARTICLE_PRESETS: [Preset; 7] = [
    pr(0x6c706a, 0x383c39, 1.5, 0.8, 0.18, 5.0, 0.3),
    pr(0xb4a080, 0x807864, 1.2, 0.6, 0.03, 4.0, 0.27),
    Preset { additive: true, ..pr(0xffdb8a, 0xe05317, 0.8, 1.6, 0.2, 1.2, 0.8) },
    Preset { additive: true, ..pr(0xffe5ae, 0xd94b17, 0.06, 2.5, -4.0, 1.4, 1.0) },
    Preset { stretch: Some(15.0), ..pr(0xa6c2ca, 0x819da5, 0.07, -9.0, 0.0, 2.0, 0.35) },
    pr(0xe3e6df, 0xc2d2ce, 0.1, -0.6, 0.0, 7.0, 0.85),
    Preset { additive: true, ..pr(0xa4dbce, 0xb5a4df, 0.09, 0.3, 0.0, 4.0, 0.7) },
];

/// `createParticleSystem`'s options: `None` = the preset's (or the JS default).
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub kind: Kind,
    /// default 96
    pub count: f64,
    /// default 1980 (taken `>>> 0`)
    pub seed: f64,
    /// default 1
    pub spread: f64,
    /// default true
    pub looping: bool,
    pub color: Option<u32>,
    pub end_color: Option<u32>,
    pub size: Option<f64>,
    pub speed: Option<f64>,
    pub gravity: Option<f64>,
    pub life: Option<f64>,
    pub opacity: Option<f64>,
    pub additive: Option<bool>,
    pub stretch: Option<f64>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            kind: Kind::Smoke,
            count: 96.0,
            seed: 1980.0,
            spread: 1.0,
            looping: true,
            color: None,
            end_color: None,
            size: None,
            speed: None,
            gravity: None,
            life: None,
            opacity: None,
            additive: None,
            stretch: None,
        }
    }
}

/// One emitter: what the program uploads (per-instance attributes `rkOrigin` 3, `rkVelocity` 3, `rkSeed` 2, all
/// `f32`) and the uniforms; `fog` / `render_order` as the material and mesh have them.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSystem {
    pub kind: Kind,
    pub count: usize,
    pub additive: bool,
    /// the material takes the scene fog (gamefx.js turns it off for the additive kinds)
    pub fog: bool,
    pub render_order: i32,
    pub life: f64,
    pub gravity: f64,
    pub size: f64,
    pub stretch: f64,
    /// 1 = looping, 0 = one shot
    pub looping: f64,
    /// linear (three's `new Color(hex)`)
    pub color: Color,
    pub end_color: Color,
    pub opacity: f64,
    pub softness: f64,
    pub near: f64,
    pub far: f64,
    pub origin: Vec<f32>,
    pub velocity: Vec<f32>,
    pub seed: Vec<f32>,
}

/// The JS's `RangeError`s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeError(pub String);

fn positive(v: f64, name: &str, allow_zero: bool) -> Result<f64, RangeError> {
    if !v.is_finite() || (if allow_zero { v < 0.0 } else { v <= 0.0 }) {
        let what = if allow_zero { "nonnegative" } else { "positive" };
        return Err(RangeError(format!("{name} must be finite and {what}")));
    }
    Ok(v)
}

/// The emitter's generator (an LCG on a `u32`).
struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> f64 {
        // (Math.imul(state, 1664525) + 1013904223) >>> 0
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f64 / 4294967296.0
    }
}

/// `createParticleSystem(options)`.
pub fn create_particle_system(o: &Options) -> Result<ParticleSystem, RangeError> {
    let preset = PARTICLE_PRESETS[o.kind as usize];
    let count = o.count;
    if count.fract() != 0.0 || !count.is_finite() || count < 1.0 || count > 100000.0 {
        return Err(RangeError("count must be 1..100000".into()));
    }
    positive(o.spread, "spread", true)?;
    let life = o.life.unwrap_or(preset.life);
    let size = o.size.unwrap_or(preset.size);
    let speed = o.speed.unwrap_or(preset.speed);
    let stretch = o.stretch.or(preset.stretch);
    positive(life, "life", false)?;
    positive(size, "size", false)?;
    positive(stretch.unwrap_or(1.0), "stretch", false)?;
    let count = count as usize;
    let spread = o.spread;
    let (mut origin, mut velocity, mut seed) = (vec![0f32; count * 3], vec![0f32; count * 3], vec![0f32; count * 2]);
    let mut r = Lcg(to_uint32(o.seed));
    for i in 0..count {
        let a = (r.next() - 0.5) * spread;
        let b = (r.next() - 0.5) * spread * 0.2;
        let c = (r.next() - 0.5) * spread;
        origin[i * 3..i * 3 + 3].copy_from_slice(&[a as f32, b as f32, c as f32]);
        let a = (r.next() - 0.5) * speed.abs() * 0.5;
        let b = speed * (0.7 + r.next() * 0.6);
        let c = (r.next() - 0.5) * speed.abs() * 0.5;
        velocity[i * 3..i * 3 + 3].copy_from_slice(&[a as f32, b as f32, c as f32]);
        let a = r.next();
        let b = r.next();
        seed[i * 2..i * 2 + 2].copy_from_slice(&[a as f32, b as f32]);
    }
    Ok(ParticleSystem {
        kind: o.kind,
        count,
        additive: o.additive.unwrap_or(preset.additive),
        fog: true,
        render_order: 0,
        life,
        gravity: o.gravity.unwrap_or(preset.gravity),
        size,
        stretch: stretch.unwrap_or(1.0),
        looping: if o.looping { 1.0 } else { 0.0 },
        color: Color::from_hex(o.color.unwrap_or(preset.color) as f64),
        end_color: Color::from_hex(o.end_color.unwrap_or(preset.end_color) as f64),
        opacity: o.opacity.unwrap_or(preset.opacity),
        softness: 0.6,
        near: 0.1,
        far: 1000.0,
        origin,
        velocity,
        seed,
    })
}

/// gamefx.js `noFog`: the additive kinds skip the fog and fade by distance instead (drawn after the smoke).
fn no_fog(mut s: ParticleSystem) -> ParticleSystem {
    s.fog = false;
    s.render_order = 4;
    s
}

fn hex_opts(kind: Kind, count: f64, seed: f64, spread: f64) -> Options {
    Options { kind, count, seed, spread, ..Options::default() }
}

/// gamefx.js fire slot `i`: a brighter, taller flame (the hot core overlaps to white-yellow and blooms).
pub fn fire_slot(i: usize) -> ParticleSystem {
    let o = Options {
        life: Some(0.9),
        speed: Some(2.8),
        size: Some(0.8),
        stretch: Some(1.6),
        opacity: Some(0.4),
        color: Some(0xffb060),
        end_color: Some(0x9a2c08),
        ..hex_opts(Kind::Fire, 28.0, 1980.0 + i as f64 * 17.0, 1.3)
    };
    no_fog(create_particle_system(&o).expect("valid"))
}

/// gamefx.js ember slot `i`: rising embers over a fire slot.
pub fn embers_slot(i: usize) -> ParticleSystem {
    let o = Options {
        life: Some(2.6),
        speed: Some(2.6),
        gravity: Some(0.5),
        size: Some(0.09),
        opacity: Some(0.85),
        color: Some(0xffb060),
        end_color: Some(0xb8360c),
        ..hex_opts(Kind::Sparks, 18.0, 7.0 + i as f64 * 31.0, 1.2)
    };
    no_fog(create_particle_system(&o).expect("valid"))
}

/// gamefx.js burst slot `i`: a one-shot radial spray (its own LCG, seed `99 + i`, writes the velocities).
pub fn burst_slot(i: usize) -> ParticleSystem {
    let o = Options {
        looping: false,
        life: Some(1.3),
        speed: Some(1.0),
        gravity: Some(-11.0),
        size: Some(0.16),
        opacity: Some(1.0),
        color: Some(0xffcf86),
        end_color: Some(0xc8420e),
        ..hex_opts(Kind::Sparks, 56.0, 400.0 + i as f64 * 13.0, 0.4)
    };
    let mut s = no_fog(create_particle_system(&o).expect("valid"));
    let mut r = Lcg(99 + i as u32);
    for k in 0..56 {
        let az = r.next() * 6.2832;
        let el = -0.15 + r.next() * 1.15;
        let sp = 9.0 + r.next() * 19.0;
        let h = max(0.0, 1.0 - el * el).sqrt();
        s.velocity[k * 3] = (cos(az) * h * sp) as f32;
        s.velocity[k * 3 + 1] = (el * sp) as f32;
        s.velocity[k * 3 + 2] = (sin(az) * h * sp) as f32;
    }
    s
}

fn mk_wash(kind: Kind, color: u32, end_color: u32, seed: u32, size: f64) -> ParticleSystem {
    let o = Options {
        life: Some(1.5),
        speed: Some(1.0),
        gravity: Some(-0.6),
        size: Some(size),
        opacity: Some(0.3),
        color: Some(color),
        end_color: Some(end_color),
        ..hex_opts(kind, 64.0, seed as f64, 1.0)
    };
    let mut s = create_particle_system(&o).expect("valid");
    let mut r = Lcg(seed);
    for k in 0..64 {
        let az = r.next() * 6.2832;
        let rr = 2.0 + r.next() * 4.0;
        let sp = 8.0 + r.next() * 9.0;
        s.origin[k * 3] = (cos(az) * rr) as f32;
        s.origin[k * 3 + 1] = (r.next() * 0.4) as f32;
        s.origin[k * 3 + 2] = (sin(az) * rr) as f32;
        s.velocity[k * 3] = (cos(az) * sp) as f32;
        s.velocity[k * 3 + 1] = (0.4 + r.next() * 1.6) as f32;
        s.velocity[k * 3 + 2] = (sin(az) * sp) as f32;
    }
    s.render_order = 3;
    s
}

/// gamefx.js rotor wash over land: radial outflow from under the disc, the 'dust' kind (grows, turbulent edge).
pub fn wash_dust() -> ParticleSystem {
    mk_wash(Kind::Dust, 0xa08a66, 0x7a6e58, 61, 1.6)
}

/// gamefx.js rotor wash over water: the 'snow' kind (soft round drops, no turbulence).
pub fn wash_spray() -> ParticleSystem {
    mk_wash(Kind::Snow, 0xe2ecf0, 0xc4d2d8, 67, 0.7)
}

// ---------------------------------------------------------------------------------------------------- the shaders
// Transcribed from effects.js `particleVertex` / `particleFragment`. No golden: the JS has no CPU side for them.

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}
fn fract(x: f64) -> f64 {
    x - x.floor()
}
fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

/// One particle at the uniform time `time` (`rkTime`): its emitter-local centre and its age 0..1. Transcribed, no
/// golden.
pub fn motion(s: &ParticleSystem, i: usize, time: f64) -> ([f64; 3], f64) {
    let (o, v, sd) = (&s.origin[i * 3..i * 3 + 3], &s.velocity[i * 3..i * 3 + 3], &s.seed[i * 2..i * 2 + 2]);
    let elapsed = time + sd[0] as f64 * s.life * s.looping;
    let a0 = clamp01(elapsed / s.life);
    let age = a0 + (fract(elapsed / s.life) - a0) * s.looping;
    let t = age * s.life;
    let c = [
        o[0] as f64 + v[0] as f64 * t,
        o[1] as f64 + v[1] as f64 * t + 0.5 * s.gravity * t * t,
        o[2] as f64 + v[2] as f64 * t,
    ];
    (c, age)
}

/// The quad's half extents in view space and its roll for particle `i` at `age`: (width, height, angle). The rain kind
/// does not roll; smoke and dust grow from half to 2.3 times. Transcribed, no golden.
pub fn quad(s: &ParticleSystem, i: usize, age: f64) -> (f64, f64, f64) {
    let angle = if s.kind == Kind::Rain { 0.0 } else { s.seed[i * 2 + 1] as f64 * 6.2831853 };
    let growth = if (s.kind as u8) < 2 { 0.5 + age * 1.8 } else { 1.0 };
    (s.size * growth, s.stretch * s.size * growth, angle)
}

/// The fragment's alpha at the sprite centre (before the turbulence and the soft-depth test) and its tint, by age.
/// Fire and sparks are doubled. Transcribed, no golden.
pub fn look(s: &ParticleSystem, age: f64) -> (f64, [f64; 3]) {
    let alpha = s.opacity * smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(0.45, 1.0, age));
    let k = if matches!(s.kind, Kind::Fire | Kind::Sparks) { 2.0 } else { 1.0 };
    let mix = |a: f64, b: f64| (a + (b - a) * age) * k;
    (alpha, [mix(s.color.r, s.end_color.r), mix(s.color.g, s.end_color.g), mix(s.color.b, s.end_color.b)])
}
