//! fx.js `class Pool`: soft point-sprite particles (fire, sparks, smoke, spray, dust) in flat `Float32Array`s, with a
//! hard cap. A full pool replaces a random live particle. A dead particle's slot is filled by the last live one.
//!
//! The draw list the program takes each frame is the first `n` entries of four buffers, in the JS layout:
//! - `p` (3 per particle): position, world metres;
//! - `col` (4): colour r, g, b (0..1, the shader's working values) and alpha (0..1, the fade already applied);
//! - `size` (1): the sprite's size in metres (the shader turns it into pixels with `uScale / depth`);
//! - `heat` (1, the RenderKit build's lit pools only, attribute `aHeat`): a fireball's heat, 1 = white-yellow, 0 = smoke.
//!
//! The other arrays are the simulation's.

use ngc_core::dice::Dice;
use ngc_core::jsmath::{exp, max, min, to_int32};

/// One pool. Values live in `f32` as in the JS's `Float32Array`s; arithmetic is `f64` on the values read back.
#[derive(Clone, Debug)]
pub struct Pool {
    pub max: usize,
    /// live particles: slots `0..n`
    pub n: usize,
    /// additive blending (`fx.add`: the fade is `(1 - t)^2`), else normal blending (`fx.mix`)
    pub additive: bool,
    pub p: Vec<f32>,
    pub v: Vec<f32>,
    pub col: Vec<f32>,
    pub size: Vec<f32>,
    pub life: Vec<f32>,
    /// the life the particle was born with (`L`)
    pub l: Vec<f32>,
    pub s0: Vec<f32>,
    pub s1: Vec<f32>,
    pub rgb: Vec<f32>,
    pub a: Vec<f32>,
    pub grav: Vec<f32>,
    pub drag: Vec<f32>,
    pub wind: Vec<f32>,
    pub heat: Vec<f32>,
    pub hd: Vec<f32>,
}

/// A pool's draw list for one frame, in the JS attribute layout (`position`, `aCol`, `aSize`, `aHeat`).
#[derive(Clone, Copy, Debug)]
pub struct PoolDraw<'a> {
    pub n: usize,
    pub p: &'a [f32],
    pub col: &'a [f32],
    pub size: &'a [f32],
    pub heat: &'a [f32],
}

/// The arguments of `Pool.spawn` after the colour (the JS's defaults are 0).
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub grav: f64,
    pub drag: f64,
    pub wind: f64,
    pub heat: f64,
    pub hd: f64,
}

impl Pool {
    pub fn new(max: usize, additive: bool) -> Pool {
        let z = |k: usize| vec![0f32; max * k];
        Pool {
            max,
            n: 0,
            additive,
            p: z(3),
            v: z(3),
            col: z(4),
            size: z(1),
            life: z(1),
            l: z(1),
            s0: z(1),
            s1: z(1),
            rgb: z(3),
            a: z(1),
            grav: z(1),
            drag: z(1),
            wind: z(1),
            heat: z(1),
            hd: z(1),
        }
    }

    /// `spawn(x, y, z, vx, vy, vz, life, s0, s1, r, g, b, a, grav, drag, wind, heat, hd)`. A full pool draws one die
    /// for the slot it replaces (after the caller's own dice for the arguments: JS evaluates arguments first).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        d: &mut dyn Dice,
        pos: [f64; 3],
        vel: [f64; 3],
        life: f64,
        s0: f64,
        s1: f64,
        rgba: [f64; 4],
        m: Motion,
    ) {
        let i = if self.n < self.max {
            self.n += 1;
            self.n - 1
        } else {
            to_int32(d.random() * self.max as f64) as usize
        };
        let i3 = i * 3;
        self.p[i3] = pos[0] as f32;
        self.p[i3 + 1] = pos[1] as f32;
        self.p[i3 + 2] = pos[2] as f32;
        self.v[i3] = vel[0] as f32;
        self.v[i3 + 1] = vel[1] as f32;
        self.v[i3 + 2] = vel[2] as f32;
        self.life[i] = life as f32;
        self.l[i] = life as f32;
        self.s0[i] = s0 as f32;
        self.s1[i] = s1 as f32;
        self.rgb[i3] = rgba[0] as f32;
        self.rgb[i3 + 1] = rgba[1] as f32;
        self.rgb[i3 + 2] = rgba[2] as f32;
        self.a[i] = rgba[3] as f32;
        self.grav[i] = m.grav as f32;
        self.drag[i] = m.drag as f32;
        self.wind[i] = m.wind as f32;
        self.heat[i] = m.heat as f32;
        self.hd[i] = m.hd as f32;
    }

    /// `update(dt, wx, wz)`: age, drag, gravity (negative = buoyant), wind, then size, colour and alpha for the draw.
    pub fn update(&mut self, dt: f64, wx: f64, wz: f64) {
        let mut i = self.n as isize - 1;
        while i >= 0 {
            let iu = i as usize;
            self.life[iu] = (self.life[iu] as f64 - dt) as f32;
            if self.life[iu] as f64 <= 0.0 {
                self.kill(iu);
                i -= 1;
                continue;
            }
            let i3 = iu * 3;
            let dr = exp(-(self.drag[iu] as f64) * dt);
            let w = self.wind[iu] as f64;
            let (p, v) = (&mut self.p, &mut self.v);
            v[i3] = (v[i3] as f64 * dr + wx * w * dt) as f32;
            v[i3 + 1] = (v[i3 + 1] as f64 * dr - self.grav[iu] as f64 * dt) as f32;
            v[i3 + 2] = (v[i3 + 2] as f64 * dr + wz * w * dt) as f32;
            p[i3] = (p[i3] as f64 + v[i3] as f64 * dt) as f32;
            p[i3 + 1] = (p[i3 + 1] as f64 + v[i3 + 1] as f64 * dt) as f32;
            p[i3 + 2] = (p[i3 + 2] as f64 + v[i3 + 2] as f64 * dt) as f32;
            let t = 1.0 - self.life[iu] as f64 / self.l[iu] as f64;
            let i4 = iu * 4;
            let (s0, s1) = (self.s0[iu] as f64, self.s1[iu] as f64);
            self.size[iu] = (s0 + (s1 - s0) * t.sqrt()) as f32;
            // (a hot puff is full from birth)
            let fade = if self.additive {
                (1.0 - t) * (1.0 - t)
            } else {
                min(1.0, t * 10.0 + self.heat[iu] as f64 * 4.0) * (1.0 - t)
            };
            self.col[i4] = self.rgb[i3];
            self.col[i4 + 1] = self.rgb[i3 + 1];
            self.col[i4 + 2] = self.rgb[i3 + 2];
            self.col[i4 + 3] = (self.a[iu] as f64 * fade) as f32;
            if self.heat[iu] as f64 > 0.0 {
                self.heat[iu] = max(0.0, self.heat[iu] as f64 - self.hd[iu] as f64 * dt) as f32;
            }
            i -= 1;
        }
    }

    /// The draw list (live particles): positions (3 each), colours with alpha (4), sizes (1), heats (1). Borrowed,
    /// nothing allocated.
    pub fn draw(&self) -> PoolDraw<'_> {
        let n = self.n;
        PoolDraw { n, p: &self.p[..n * 3], col: &self.col[..n * 4], size: &self.size[..n], heat: &self.heat[..n] }
    }

    /// `kill(i)`: swap the last live particle into slot i.
    ///
    /// JS defect carried: `col` is not among the arrays moved, so the particle moved into slot i is drawn for the rest
    /// of this frame with the dead particle's colour and alpha (the moved one was already updated: the loop runs
    /// downwards). A dead particle's alpha is near zero, so the moved one blinks out for a frame.
    pub fn kill(&mut self, i: usize) {
        self.n -= 1;
        let j = self.n;
        if i == j {
            return;
        }
        for a in [&mut self.p, &mut self.v, &mut self.rgb] {
            a[i * 3] = a[j * 3];
            a[i * 3 + 1] = a[j * 3 + 1];
            a[i * 3 + 2] = a[j * 3 + 2];
        }
        for a in [
            &mut self.life,
            &mut self.l,
            &mut self.s0,
            &mut self.s1,
            &mut self.a,
            &mut self.grav,
            &mut self.drag,
            &mut self.wind,
            &mut self.size,
            &mut self.heat,
            &mut self.hd,
        ] {
            a[i] = a[j];
        }
    }
}
