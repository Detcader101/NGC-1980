//! fx.js `class Decals`: flat quads lying on the ground or the sea (one instanced layer per blend mode: `fx.scorch`,
//! `fx.water`), a ring with a hard cap (the oldest is overwritten). Each decal: position, yaw, size (can grow), opacity
//! (can fade), a tile of the 2 x 2 atlas: 0 scorch, 1 ring, 2 foam, 3 oil.
//!
//! The draw list is the first `n` instances: `m` (16 per decal, column-major, `f32`: the instance matrix, a unit quad
//! in the XZ plane scaled by the size, turned by the yaw about the surface normal) and `ad` (4 per decal, `f32`: 0, 0,
//! the opacity, the tile). An expired decal stays in the list with opacity 0.

use ngc_core::dice::Dice;
use ngc_core::jsmath::{max, min, pow};
use ngc_core::three::{Matrix4, Quaternion, Vector3};

/// One decal (the object `add` is given and keeps; the JS mutates it in place).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decal {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub size: f64,
    pub grow: f64,
    /// `a0`: the opacity it was given (`a ?? 1`)
    pub a0: f64,
    /// seconds; `f64::INFINITY` = permanent (a permanent decal is never touched again)
    pub life: f64,
    pub tile: f64,
    pub yaw: f64,
    /// the surface normal (`d.n`), or flat
    pub n: Option<Vector3>,
    pub t: f64,
    /// `d.fadeIn`: seconds to fade in (0 or absent = none)
    pub fade_in: Option<f64>,
    /// `d.pow`: the fade's exponent (`?? 1`)
    pub pow: Option<f64>,
    /// `d.follow`: something whose `vx`, `vz` the decal drifts with (the caller's key)
    pub follow: Option<u64>,
}

/// What a caller hands `add` (the JS object literal): `None` = the field is absent.
#[derive(Clone, Debug, Default)]
pub struct DecalSpec {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub size: f64,
    pub grow: Option<f64>,
    pub a: Option<f64>,
    pub life: Option<f64>,
    pub tile: f64,
    pub yaw: Option<f64>,
    pub n: Option<Vector3>,
    pub fade_in: Option<f64>,
    pub pow: Option<f64>,
    pub follow: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Decals {
    pub max: usize,
    pub n: usize,
    pub next: usize,
    /// `items`: `None` for a slot never written or expired (the JS's `undefined` / `null`); its length is the JS
    /// array's length
    pub items: Vec<Option<Decal>>,
    /// the instance attribute `aD` (4 per slot)
    pub ad: Vec<f32>,
    /// the instance matrices (16 per slot)
    pub m: Vec<f32>,
    /// `mesh.count`: instances drawn
    pub count: usize,
}

impl Decals {
    pub fn new(max: usize) -> Decals {
        Decals { max, n: 0, next: 0, items: Vec::new(), ad: vec![0f32; max * 4], m: vec![0f32; max * 16], count: 0 }
    }

    /// `add(d)`: the yaw is a die when the caller gives none. Returns the slot.
    pub fn add(&mut self, dice: &mut dyn Dice, s: DecalSpec) -> usize {
        let i = self.next;
        self.next = (self.next + 1) % self.max;
        self.n = min(self.max as f64, (self.n + 1) as f64) as usize;
        self.count = self.n;
        let yaw = match s.yaw {
            Some(y) => y,
            None => dice.random() * 6.283,
        };
        let d = Decal {
            x: s.x,
            y: s.y,
            z: s.z,
            size: s.size,
            grow: s.grow.unwrap_or(0.0),
            a0: s.a.unwrap_or(1.0),
            life: s.life.unwrap_or(f64::INFINITY),
            tile: s.tile,
            yaw,
            n: s.n,
            t: 0.0,
            fade_in: s.fade_in,
            pow: s.pow,
            follow: s.follow,
        };
        if self.items.len() <= i {
            self.items.resize(i + 1, None);
        }
        self.write(i, &d);
        self.items[i] = Some(d);
        i
    }

    /// `write(i, d)`: the instance matrix and the opacity.
    pub fn write(&mut self, i: usize, d: &Decal) {
        let k = if d.life == f64::INFINITY { 1.0 } else { 1.0 - d.t / d.life };
        let sz = d.size + d.grow * d.t;
        let up = Vector3::new(0.0, 1.0, 0.0);
        let qy = Quaternion::from_axis_angle(up, d.yaw);
        let q = match d.n {
            Some(n) => Quaternion::from_unit_vectors(up, n).multiply(qy),
            None => qy,
        };
        let m = Matrix4::compose(Vector3::new(d.x, d.y, d.z), q, Vector3::new(sz, 1.0, sz));
        for (o, e) in self.m[i * 16..i * 16 + 16].iter_mut().zip(m.elements) {
            *o = e as f32;
        }
        let fade_in = match d.fade_in {
            Some(f) if f != 0.0 && !f.is_nan() => min(1.0, d.t / f),
            _ => 1.0,
        };
        let fade = if d.life == f64::INFINITY { 1.0 } else { pow(max(0.0, k), d.pow.unwrap_or(1.0)) };
        self.ad[i * 4] = 0.0;
        self.ad[i * 4 + 1] = 0.0;
        self.ad[i * 4 + 2] = (d.a0 * fade_in * fade) as f32;
        self.ad[i * 4 + 3] = d.tile as f32;
    }

    /// `update(dt)`: age the decals that expire; `follow_vel(key)` is the `vx`, `vz` of what a decal follows.
    pub fn update(&mut self, dt: f64, follow_vel: &dyn Fn(u64) -> (f64, f64)) {
        for i in 0..self.n {
            let Some(Some(mut d)) = self.items.get(i).copied() else { continue };
            if d.life == f64::INFINITY {
                continue;
            }
            d.t += dt;
            if let Some(k) = d.follow {
                let (vx, vz) = follow_vel(k);
                d.x += vx * dt;
                d.z += vz * dt;
            }
            if d.t >= d.life {
                self.ad[i * 4 + 2] = 0.0;
                self.items[i] = None;
                continue;
            }
            self.write(i, &d);
            self.items[i] = Some(d);
        }
    }

    /// The draw list: `count` instance matrices (16 each) and `aD` (4 each). Borrowed.
    pub fn draw(&self) -> (&[f32], &[f32]) {
        (&self.m[..self.count * 16], &self.ad[..self.count * 4])
    }

    /// The part of `clear()` that is the layer's.
    pub fn clear(&mut self) {
        self.n = 0;
        self.next = 0;
        self.items.clear();
        self.count = 0;
    }
}
