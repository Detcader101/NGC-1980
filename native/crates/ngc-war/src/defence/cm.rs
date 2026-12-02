//! units/defence/cm.js: countermeasures (flares decoy missiles, chaff breaks radar locks, smoke blocks sight) and the
//! radar warning picture (RWR). The JS keeps this as module-level state (one war at a time): here it is one [`Cm`]
//! value the defence owns; `seq` (the decoys' ids) runs on across `reset` as the JS's does.
//!
//! The effects (`fx.add.spawn`, `fx.mix.spawn`) are the renderer's, but their dice are drawn here when the host has
//! effects ([`FxEnv`]); `drawRwr` / `createRwrCue` (canvas, DOM) are the program's.

use ngc_core::jsmath::{exp, hypot3, max, min, pow};

use crate::dice::Dice;

/// `CM_RULES.flare`.
pub mod flare {
    pub const BURN: f64 = 4.2;
    pub const EJECT: f64 = 24.0;
    pub const P: f64 = 0.62;
    pub const P_CLOSE: f64 = 0.3;
    pub const CLOSE: f64 = 45.0;
    pub const CONE: f64 = 0.5;
    pub const NEAR: f64 = 160.0;
}
/// `CM_RULES.chaff`.
pub mod chaff {
    pub const BLOOM: f64 = 0.25;
    pub const LIFE: f64 = 5.0;
    pub const R: f64 = 18.0;
    pub const RANGE: f64 = 320.0;
    pub const KEEP: f64 = 0.25;
    pub const JAM: f64 = 2.6;
    pub const P: f64 = 0.28;
    pub const EJECT: f64 = 14.0;
}
/// `CM_RULES.smoke`.
pub mod smoke {
    pub const GROW: f64 = 6.0;
    pub const LIFE: f64 = 20.0;
    pub const R0: f64 = 2.5;
    pub const R_MAX: f64 = 9.0;
    pub const DENS: f64 = 0.16;
    pub const EVERY: f64 = 1.5;
    pub const DRIFT: f64 = 0.6;
    pub const BLOCK: f64 = 1.0;
}

/// What the host's effects are, as cm.js reads them: whether there are any (their dice are drawn), and the wind
/// (`fx.wind`: x, z; SIM MODE's effects are a proxy whose wind reads as 0, 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxEnv {
    pub wind: Option<(f64, f64)>,
}

/// A burning flare.
#[derive(Clone, Debug, PartialEq)]
pub struct Flare {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub age: f64,
}

/// A chaff cloud.
#[derive(Clone, Debug, PartialEq)]
pub struct Chaff {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub age: f64,
    pub r: f64,
    pub bloomed: bool,
}

/// A smoke source (an M18 burning: `src`) or one of the plume's spheres.
#[derive(Clone, Debug, PartialEq)]
pub struct Smoke {
    pub id: u64,
    pub src: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub col: [f64; 3],
    /// a source: burn time, its clock, the next sphere, the visible puffs' accumulator
    pub burn: f64,
    pub t: f64,
    pub next: f64,
    pub puff_acc: f64,
    /// a sphere: radius, age, density
    pub r: f64,
    pub age: f64,
    pub dens: f64,
}

/// One threat on the radar warning scope.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Threat {
    pub kind: String,
    pub brg: f64,
    pub d: f64,
    pub lock: f64,
    pub locked: bool,
    pub firing: bool,
}

/// `RWR`: the picture the cockpits draw. Its threats are the pool's first `n` entries ([`Cm::threats`]): the JS
/// publishes the pooled objects themselves, so the next frame's `rwrAdd` rewrites what the published picture shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rwr {
    pub n: usize,
    pub mode: f64,
    pub p: f64,
    pub launch: bool,
    /// `RWR.locked` (undefined until the first publish: false)
    pub locked: bool,
    pub laser: bool,
    pub t: f64,
}

/// `CM.stats`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub flares: u64,
    pub chaff: u64,
    pub decoyed: u64,
    pub jammed: u64,
}

/// cm.js's module state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cm {
    pub flares: Vec<Flare>,
    pub chaff: Vec<Chaff>,
    pub smoke: Vec<Smoke>,
    pub seq: u64,
    pub stats: Stats,
    pub rwr: Rwr,
    /// `_pool` (never shrinks) and `_np`: the threats added this frame
    pool: Vec<Threat>,
    np: usize,
}

impl Cm {
    pub fn new() -> Cm {
        Cm::default()
    }

    /// `rwrBegin()`.
    pub fn rwr_begin(&mut self) {
        self.np = 0;
    }
    /// `rwrAdd(kind, brg, d, lock, locked, firing)`.
    pub fn rwr_add(&mut self, kind: &str, brg: f64, d: f64, lock: f64, locked: bool, firing: bool) {
        let t = Threat { kind: kind.into(), brg, d, lock, locked, firing };
        if self.np < self.pool.len() {
            self.pool[self.np] = t;
        } else {
            self.pool.push(t);
        }
        self.np += 1;
    }
    /// The RWR pool and its fill (`_pool`, `_np`), as a recorded state has them.
    pub fn set_pool(&mut self, pool: Vec<Threat>, np: usize) {
        self.pool = pool;
        self.np = np;
    }
    /// `RWR.threats`.
    pub fn threats(&self) -> &[Threat] {
        &self.pool[..self.rwr.n]
    }
    /// `rwrPublish(mode, p, t)`.
    pub fn rwr_publish(&mut self, mode: f64, p: f64, t: f64) {
        let n = self.np.min(12);
        let th = &self.pool[..n];
        let r = &mut self.rwr;
        r.n = n;
        r.mode = mode;
        r.p = p;
        r.t = t;
        r.launch = th.iter().any(|o| o.kind == "M");
        r.locked = th.iter().any(|o| o.locked && o.kind != "M");
        r.laser = th.iter().any(|o| o.kind == "L" && o.firing);
    }

    /// `dropFlare(x, y, z, vx, vy, vz)`: its id.
    pub fn drop_flare(&mut self, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64) -> u64 {
        self.seq += 1;
        self.flares.push(Flare { id: self.seq, x, y, z, vx, vy, vz, age: 0.0 });
        self.stats.flares += 1;
        self.seq
    }
    /// `dropChaff(x, y, z, vx, vy, vz)`: its id.
    pub fn drop_chaff(&mut self, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64) -> u64 {
        self.seq += 1;
        self.chaff.push(Chaff { id: self.seq, x, y, z, vx, vy, vz, age: 0.0, r: 0.5, bloomed: false });
        self.stats.chaff += 1;
        self.seq
    }
    /// `addSmoke(x, y, z, { burn = 60, col })`: a smoke source.
    pub fn add_smoke(&mut self, x: f64, y: f64, z: f64, burn: f64, col: [f64; 3]) -> u64 {
        self.seq += 1;
        self.smoke.push(Smoke {
            id: self.seq,
            src: true,
            x,
            y,
            z,
            col,
            burn,
            t: 0.0,
            next: 0.0,
            puff_acc: 0.0,
            r: 0.0,
            age: 0.0,
            dens: 0.0,
        });
        self.seq
    }
    /// `resetCM()` (`seq` runs on).
    pub fn reset(&mut self) {
        self.flares.clear();
        self.chaff.clear();
        self.smoke.clear();
        self.rwr_begin();
        self.rwr_publish(0.0, 0.0, 0.0);
    }

    /// `stepCM(dt, fx, groundH)`: flares fall and burn out, chaff blooms and hangs, smoke sources lay their plume.
    pub fn step(&mut self, dt: f64, fx: Option<FxEnv>, ground: Option<&dyn Fn(f64, f64) -> f64>, d: &mut dyn Dice) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let mut i = self.flares.len();
        while i > 0 {
            i -= 1;
            let f = &mut self.flares[i];
            f.age += dt;
            let k = exp(-1.6 * dt);
            f.vx *= k;
            f.vz *= k;
            f.vy = f.vy * k - 9.81 * dt * 0.75;
            f.x += f.vx * dt;
            f.y += f.vy * dt;
            f.z += f.vz * dt;
            let gy = ground.map_or(0.0, |g| g(f.x, f.z));
            if f.y < gy + 0.2 {
                f.y = gy + 0.2;
                f.vy = 0.0;
                f.vx *= 0.5;
                f.vz *= 0.5;
            }
            if f.age > flare::BURN {
                self.flares.swap_remove(i);
                continue;
            }
            if fx.is_some() {
                // the white-hot core, the halo, the smoke trail, sparks: drawn by the renderer
                let _fl = 0.8 + d.random() * 0.4;
                if d.random() < 0.9 {
                    d.random();
                }
                if d.random() < 0.3 {
                    d.random();
                    d.random();
                    d.random();
                }
            }
        }
        let wind = fx.and_then(|f| f.wind);
        let mut i = self.chaff.len();
        while i > 0 {
            i -= 1;
            let c = &mut self.chaff[i];
            c.age += dt;
            let k = exp(-4.0 * dt);
            c.vx *= k;
            c.vy = c.vy * k - 0.6 * dt;
            c.vz *= k;
            if let Some((wx, wz)) = wind {
                c.vx += wx * 0.3 * dt;
                c.vz += wz * 0.3 * dt;
            }
            c.x += c.vx * dt;
            c.y += c.vy * dt;
            c.z += c.vz * dt;
            c.r = min(chaff::R, 0.5 + chaff::R * (c.age / 1.2).sqrt());
            if c.age > chaff::LIFE {
                self.chaff.swap_remove(i);
                continue;
            }
            if fx.is_some() && c.age < 1.8 {
                // glitter, then a faint haze
                let n = if c.age < 0.3 { 14 } else { 3 };
                for _ in 0..n {
                    for _ in 0..5 {
                        d.random();
                    }
                }
            }
        }
        // smoke: sources lay plume spheres that drift with the wind, grow and thin out
        let (wx, wz) = match fx {
            Some(f) => f.wind.unwrap_or((1.0, 0.4)),
            None => (1.0, 0.4),
        };
        let mut i = self.smoke.len();
        while i > 0 {
            i -= 1;
            if self.smoke[i].src {
                let s = &mut self.smoke[i];
                s.t += dt;
                s.next -= dt;
                let on = s.t < s.burn;
                if on && s.next <= 0.0 {
                    s.next = smoke::EVERY;
                    let (x, y, z, col) = (s.x, s.y + 1.0, s.z, s.col);
                    self.seq += 1;
                    let id = self.seq;
                    self.smoke.push(Smoke {
                        id,
                        src: false,
                        x,
                        y,
                        z,
                        col,
                        burn: 0.0,
                        t: 0.0,
                        next: 0.0,
                        puff_acc: 0.0,
                        r: smoke::R0,
                        age: 0.0,
                        dens: 0.0,
                    });
                }
                let s = &mut self.smoke[i];
                if fx.is_some() && on {
                    // the visible plume: coloured puffs pouring out low, rising and rolling downwind
                    let start = min(1.0, s.t / 2.5);
                    s.puff_acc += dt * 14.0 * start;
                    while s.puff_acc > 1.0 {
                        s.puff_acc -= 1.0;
                        let _g = d.random();
                        let lo = d.random() < 0.45;
                        let _a = d.random();
                        if lo {
                            d.random();
                        }
                        for _ in 0..4 {
                            d.random();
                        }
                    }
                }
                if !on && s.t > s.burn + smoke::LIFE {
                    self.smoke.swap_remove(i);
                }
                continue;
            }
            let s = &mut self.smoke[i];
            s.age += dt;
            s.x += wx * smoke::DRIFT * dt;
            s.z += wz * smoke::DRIFT * dt;
            s.y += 0.35 * dt;
            s.r = min(smoke::R_MAX, smoke::R0 + (smoke::R_MAX - smoke::R0) * min(1.0, s.age / smoke::GROW));
            s.dens =
                smoke::DENS * min(1.0, s.age / 1.5) * max(0.0, min(1.0, (smoke::LIFE - s.age) / (smoke::LIFE * 0.3)));
            if s.age > smoke::LIFE {
                self.smoke.swap_remove(i);
            }
        }
    }

    /// `smokeOpacity(a, b)`: the summed smoke opacity along the segment (chord through each sphere x its density).
    pub fn smoke_opacity(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> f64 {
        if self.smoke.is_empty() {
            return 0.0;
        }
        let (dx, dy, dz) = (bx - ax, by - ay, bz - az);
        let l = or1(hypot3(dx, dy, dz));
        let (ux, uy, uz) = (dx / l, dy / l, dz / l);
        let mut acc = 0.0;
        for s in &self.smoke {
            if s.src || s.dens <= 0.0 {
                continue;
            }
            let (cx, cy, cz) = (s.x - ax, s.y - ay, s.z - az);
            let t = cx * ux + cy * uy + cz * uz;
            let (ex, ey, ez) = (cx - ux * t, cy - uy * t, cz - uz * t);
            let e2 = ex * ex + ey * ey + ez * ez;
            let r2 = s.r * s.r;
            if e2 >= r2 {
                continue;
            }
            let h = (r2 - e2).sqrt();
            let t0 = max(0.0, t - h);
            let t1 = min(l, t + h);
            if t1 > t0 {
                acc += (t1 - t0) * s.dens;
            }
        }
        acc
    }
    /// `smokeBlocks(a, b)`.
    pub fn smoke_blocks(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool {
        !self.smoke.is_empty() && self.smoke_opacity(ax, ay, az, bx, by, bz) >= smoke::BLOCK
    }
    /// `smokeStop(a, dir, L)`: where along the ray the smoke gets thick enough to stop a beam (`L` if never).
    #[allow(clippy::too_many_arguments)]
    pub fn smoke_stop(&self, ax: f64, ay: f64, az: f64, dx: f64, dy: f64, dz: f64, l: f64) -> f64 {
        if self.smoke.is_empty() {
            return l;
        }
        let (mut lo, mut hi) = (0.0, l);
        if self.smoke_opacity(ax, ay, az, ax + dx * l, ay + dy * l, az + dz * l) < smoke::BLOCK {
            return l;
        }
        for _ in 0..12 {
            let m = (lo + hi) / 2.0;
            if self.smoke_opacity(ax, ay, az, ax + dx * m, ay + dy * m, az + dz * m) >= smoke::BLOCK {
                hi = m;
            } else {
                lo = m;
            }
        }
        hi
    }
    /// `chaffAt(x, y, z, age = life)`: the first chaff cloud younger than `age` the point is in (its index).
    pub fn chaff_at(&self, x: f64, y: f64, z: f64, age: f64) -> Option<usize> {
        self.chaff.iter().position(|c| {
            c.age < age && pow(c.x - x, 2.0) + pow(c.y - y, 2.0) + pow(c.z - z, 2.0) < pow(c.r + 10.0, 2.0)
        })
    }
}

/// `x || 1`.
#[inline]
pub(crate) fn or1(x: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { 1.0 }
}
