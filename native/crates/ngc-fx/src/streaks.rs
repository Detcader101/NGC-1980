//! renderkit/fxlook.js `class Streaks` (the RenderKit build only): oriented quads stretched from a tail to a head (a
//! tracer, a ricochet spark, a burning fragment) or a camera-facing star (a muzzle flash), additive. A hard cap; a full
//! layer replaces a random live streak. And `WEAPON`, the explosion presets by weapon.
//!
//! The draw list is the first `n` instances, in the JS attribute layout:
//! - `p` (3, `aP`): the head, world metres;
//! - `d` (4, `aD`): xyz = head minus tail (metres), w = the tile (0 streak, 1 star);
//! - `col` (4, `aCol`): colour and alpha (the fade applied);
//! - `w` (1, `aW`): the width (a star: its side), metres.

use ngc_core::dice::Dice;
use ngc_core::jsmath::{hypot3, to_int32};

#[derive(Clone, Debug)]
pub struct Streaks {
    pub max: usize,
    pub n: usize,
    pub p: Vec<f32>,
    pub d: Vec<f32>,
    pub col: Vec<f32>,
    pub w: Vec<f32>,
    pub v: Vec<f32>,
    pub life: Vec<f32>,
    /// the life it was born with (`L`)
    pub l: Vec<f32>,
    pub a0: Vec<f32>,
    pub grav: Vec<f32>,
    pub fade: Vec<f32>,
}

/// `spawn`'s arguments after the life: tile 0 streak / 1 star; the head's velocity (sparks); gravity; fade (1 = the
/// alpha falls linearly over the life, 0 = constant). The JS defaults: tile 0, velocity 0, grav 0, fade 1.
#[derive(Clone, Copy, Debug)]
pub struct StreakMotion {
    pub tile: f64,
    pub vel: [f64; 3],
    pub grav: f64,
    pub fade: f64,
}

impl Default for StreakMotion {
    fn default() -> Self {
        StreakMotion { tile: 0.0, vel: [0.0; 3], grav: 0.0, fade: 1.0 }
    }
}

impl Streaks {
    pub fn new(max: usize) -> Streaks {
        let z = |k: usize| vec![0f32; max * k];
        Streaks {
            max,
            n: 0,
            p: z(3),
            d: z(4),
            col: z(4),
            w: z(1),
            v: z(3),
            life: z(1),
            l: z(1),
            a0: z(1),
            grav: z(1),
            fade: z(1),
        }
    }

    /// `spawn(x, y, z, dx, dy, dz, w, r, g, b, a, life, tile, vx, vy, vz, grav, fade)`.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        dice: &mut dyn Dice,
        head: [f64; 3],
        tail: [f64; 3],
        w: f64,
        rgba: [f64; 4],
        life: f64,
        m: StreakMotion,
    ) {
        let i = if self.n < self.max {
            self.n += 1;
            self.n - 1
        } else {
            to_int32(dice.random() * self.max as f64) as usize
        };
        let (i3, i4) = (i * 3, i * 4);
        self.p[i3] = head[0] as f32;
        self.p[i3 + 1] = head[1] as f32;
        self.p[i3 + 2] = head[2] as f32;
        self.d[i4] = tail[0] as f32;
        self.d[i4 + 1] = tail[1] as f32;
        self.d[i4 + 2] = tail[2] as f32;
        self.d[i4 + 3] = m.tile as f32;
        self.col[i4] = rgba[0] as f32;
        self.col[i4 + 1] = rgba[1] as f32;
        self.col[i4 + 2] = rgba[2] as f32;
        self.col[i4 + 3] = rgba[3] as f32;
        self.w[i] = w as f32;
        self.v[i3] = m.vel[0] as f32;
        self.v[i3 + 1] = m.vel[1] as f32;
        self.v[i3 + 2] = m.vel[2] as f32;
        self.life[i] = life as f32;
        self.l[i] = life as f32;
        self.a0[i] = rgba[3] as f32;
        self.grav[i] = m.grav as f32;
        self.fade[i] = m.fade as f32;
    }

    pub fn update(&mut self, dt: f64) {
        let mut i = self.n as isize - 1;
        while i >= 0 {
            let iu = i as usize;
            i -= 1;
            self.life[iu] = (self.life[iu] as f64 - dt) as f32;
            if self.life[iu] as f64 <= 0.0 {
                self.kill(iu);
                continue;
            }
            let (i3, i4) = (iu * 3, iu * 4);
            let v = &mut self.v;
            if self.grav[iu] != 0.0 || v[i3] != 0.0 || v[i3 + 1] != 0.0 || v[i3 + 2] != 0.0 {
                v[i3 + 1] = (v[i3 + 1] as f64 - self.grav[iu] as f64 * dt) as f32;
                let p = &mut self.p;
                p[i3] = (p[i3] as f64 + v[i3] as f64 * dt) as f32;
                p[i3 + 1] = (p[i3 + 1] as f64 + v[i3 + 1] as f64 * dt) as f32;
                p[i3 + 2] = (p[i3 + 2] as f64 + v[i3 + 2] as f64 * dt) as f32;
                // a moving spark's tail follows its velocity
                let sp = hypot3(v[i3] as f64, v[i3 + 1] as f64, v[i3 + 2] as f64);
                if sp > 1e-3 {
                    let d = &mut self.d;
                    let l = hypot3(d[i4] as f64, d[i4 + 1] as f64, d[i4 + 2] as f64) / sp;
                    d[i4] = (v[i3] as f64 * l) as f32;
                    d[i4 + 1] = (v[i3 + 1] as f64 * l) as f32;
                    d[i4 + 2] = (v[i3 + 2] as f64 * l) as f32;
                }
            }
            let t = 1.0 - self.life[iu] as f64 / self.l[iu] as f64;
            self.col[i4 + 3] = (self.a0[iu] as f64 * (1.0 - t * self.fade[iu] as f64)) as f32;
        }
    }

    pub fn kill(&mut self, i: usize) {
        self.n -= 1;
        let j = self.n;
        if i == j {
            return;
        }
        for k in 0..3 {
            self.p[i * 3 + k] = self.p[j * 3 + k];
            self.v[i * 3 + k] = self.v[j * 3 + k];
        }
        for k in 0..4 {
            self.d[i * 4 + k] = self.d[j * 4 + k];
            self.col[i * 4 + k] = self.col[j * 4 + k];
        }
        for a in [&mut self.w, &mut self.life, &mut self.l, &mut self.a0, &mut self.grav, &mut self.fade] {
            a[i] = a[j];
        }
    }

    /// The draw list: `aP` (3 each), `aD` (4), `aCol` (4), `aW` (1) for the `n` live streaks. Borrowed.
    pub fn draw(&self) -> [&[f32]; 4] {
        let n = self.n;
        [&self.p[..n * 3], &self.d[..n * 4], &self.col[..n * 4], &self.w[..n]]
    }

    pub fn clear(&mut self) {
        self.n = 0;
    }
}

/// One `WEAPON` preset: the explosion's scale and its options (`None`: the option is absent).
#[derive(Clone, Copy, Debug)]
pub struct Weapon {
    pub name: &'static str,
    pub s: f64,
    pub o: crate::fx::ExplodeOpts,
}

const fn opts() -> crate::fx::ExplodeOpts {
    crate::fx::ExplodeOpts {
        debris: None,
        crater: None,
        shake: None,
        fire: None,
        dust: None,
        heat: None,
        soot: None,
        color: None,
        slow: None,
        air: None,
        oil: None,
    }
}

/// renderkit/fxlook.js `WEAPON`: m16, cannon20, shell105, mk82, sam, fuel, wreck.
pub const WEAPON: [Weapon; 7] = {
    let mut m16 = opts();
    m16.debris = Some(0.0);
    m16.crater = Some(0.5);
    m16.shake = Some(0.0);
    let mut cannon20 = opts();
    cannon20.debris = Some(1.0);
    cannon20.crater = Some(1.2);
    cannon20.shake = Some(0.2);
    let mut shell105 = opts();
    shell105.debris = Some(5.0);
    shell105.crater = Some(3.0);
    shell105.fire = Some(0.0);
    shell105.dust = Some(1.6);
    shell105.heat = Some(0.75);
    let mut mk82 = opts();
    mk82.debris = Some(8.0);
    mk82.crater = Some(3.6);
    mk82.fire = Some(20.0);
    mk82.dust = Some(2.2);
    mk82.heat = Some(1.0);
    let mut sam = opts();
    sam.debris = Some(3.0);
    sam.air = Some(true);
    sam.heat = Some(0.6);
    sam.soot = Some(0.8);
    let mut fuel = opts();
    fuel.fire = Some(120.0);
    fuel.debris = Some(6.0);
    fuel.heat = Some(1.1);
    fuel.soot = Some(1.6);
    fuel.slow = Some(true);
    let mut wreck = opts();
    wreck.fire = Some(70.0);
    wreck.debris = Some(10.0);
    wreck.heat = Some(0.9);
    wreck.soot = Some(1.2);
    [
        Weapon { name: "m16", s: 0.25, o: m16 },
        Weapon { name: "cannon20", s: 0.55, o: cannon20 },
        Weapon { name: "shell105", s: 2.4, o: shell105 },
        Weapon { name: "mk82", s: 2.8, o: mk82 },
        Weapon { name: "sam", s: 2.2, o: sam },
        Weapon { name: "fuel", s: 2.6, o: fuel },
        Weapon { name: "wreck", s: 1.6, o: wreck },
    ]
};

/// `WEAPON[kind] || WEAPON.shell105`.
pub fn weapon(kind: &str) -> &'static Weapon {
    WEAPON.iter().find(|w| w.name == kind).unwrap_or(&WEAPON[2])
}
