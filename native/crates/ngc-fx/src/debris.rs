//! fx.js `class Debris`: boxes thrown by an explosion (and, in the RenderKit build, the door gun's brass: a second
//! instance, `fx.casings`) that fly, tumble, bounce, come to rest flat on the ground and stay, or splash and sink. A
//! ring with a hard cap (the oldest is overwritten). A smoky piece trails smoke while it flies.
//!
//! The draw list is the first `count` instances: `m` (16 per piece, column-major, `f32`: a unit box scaled, turned and
//! placed) and `c` (3 per piece, `f32`: the colour, linear, already multiplied by the piece's shade).

use ngc_core::dice::Dice;
use ngc_core::jsmath::{max, round};
use ngc_core::three::{Color, Euler, Matrix4, Order, Quaternion, Vector3};

use crate::decals::Decals;
use crate::fx::{Host, splash};
use crate::pool::{Motion, Pool};
use crate::{r1, r2};

/// One piece (the JS item object).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub rx: f64,
    pub ry: f64,
    pub rz: f64,
    pub wx: f64,
    pub wy: f64,
    pub wz: f64,
    pub sx: f64,
    pub sy: f64,
    pub sz: f64,
    pub moving: bool,
    pub sink: f64,
    pub smoky: bool,
    pub sinking: bool,
}

#[derive(Clone, Debug)]
pub struct Debris {
    pub max: usize,
    pub next: usize,
    /// `items` (its length is the JS array's)
    pub items: Vec<Option<Piece>>,
    /// `mesh.count`
    pub count: usize,
    /// instance matrices, 16 per slot
    pub m: Vec<f32>,
    /// instance colours, 3 per slot
    pub c: Vec<f32>,
}

impl Debris {
    pub fn new(max: usize) -> Debris {
        Debris { max, next: 0, items: Vec::new(), count: 0, m: vec![0f32; max * 16], c: vec![0f32; max * 3] }
    }

    /// `add(x, y, z, vx, vy, vz, size, color, smoky)`: ten dice (spin, tumble rates, the box's proportions), then the
    /// shade.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, d: &mut dyn Dice, pos: [f64; 3], vel: [f64; 3], size: f64, color: u32, smoky: bool) {
        let i = self.next;
        self.next = (self.next + 1) % self.max;
        self.count = self.count.max(i + 1);
        let rx = r1(d, 6.0);
        let ry = r1(d, 6.0);
        let rz = r1(d, 6.0);
        let wx = r2(d, -9.0, 9.0);
        let wy = r2(d, -9.0, 9.0);
        let wz = r2(d, -9.0, 9.0);
        let sx = size * r2(d, 0.5, 1.4);
        let sy = size * r2(d, 0.3, 0.9);
        let sz = size * r2(d, 0.5, 1.4);
        let p = Piece {
            x: pos[0],
            y: pos[1],
            z: pos[2],
            vx: vel[0],
            vy: vel[1],
            vz: vel[2],
            rx,
            ry,
            rz,
            wx,
            wy,
            wz,
            sx,
            sy,
            sz,
            moving: true,
            sink: 0.0,
            smoky,
            sinking: false,
        };
        if self.items.len() <= i {
            self.items.resize(i + 1, None);
        }
        self.items[i] = Some(p);
        let c = Color::from_hex(color as f64).multiply_scalar(r2(d, 0.6, 1.1));
        self.c[i * 3] = c.r as f32;
        self.c[i * 3 + 1] = c.g as f32;
        self.c[i * 3 + 2] = c.b as f32;
        self.write(i);
    }

    pub fn write(&mut self, i: usize) {
        let Some(d) = self.items[i] else { return };
        let q = Quaternion::from_euler(Euler::new(d.rx, d.ry, d.rz, Order::XYZ));
        let m = Matrix4::compose(Vector3::new(d.x, d.y - d.sink, d.z), q, Vector3::new(d.sx, d.sy, d.sz));
        for (o, e) in self.m[i * 16..i * 16 + 16].iter_mut().zip(m.elements) {
            *o = e as f32;
        }
    }

    /// `update(dt, fx)`: the pieces still moving. Smoke goes into `mix`, a splash into `mix` and `water`.
    pub fn update(&mut self, dt: f64, dice: &mut dyn Dice, host: &dyn Host, mix: &mut Pool, water: &mut Decals) {
        for i in 0..self.items.len() {
            let Some(mut d) = self.items[i] else { continue };
            if !d.moving {
                continue;
            }
            d.vy -= 18.0 * dt;
            d.x += d.vx * dt;
            d.y += d.vy * dt;
            d.z += d.vz * dt;
            d.rx += d.wx * dt;
            d.ry += d.wy * dt;
            d.rz += d.wz * dt;
            if d.smoky && dice.random() < 0.5 {
                let life = r2(dice, 1.0, 2.0);
                let m = Motion { grav: -0.4, drag: 1.0, wind: 0.5, ..Motion::default() };
                mix.spawn(dice, [d.x, d.y, d.z], [0.0, 0.5, 0.0], life, 0.6, 2.2, [0.15, 0.14, 0.13, 0.45], m);
            }
            let gy = host.ground_y(d.x, d.z);
            if d.y < gy + d.sy * 0.5 {
                if host.is_water(d.x, d.z) {
                    // splash and sink
                    if !d.sinking {
                        d.sinking = true;
                        splash(mix, water, dice, d.x, d.z, 0.4);
                    }
                    d.vx *= 0.9;
                    d.vz *= 0.9;
                    d.vy = max(d.vy, -1.0);
                    d.sink += dt * 1.5;
                    if d.sink > 3.0 {
                        d.moving = false;
                        d.sink = 50.0;
                    }
                } else if d.vy.abs() < 2.5 {
                    // comes to rest, flat
                    d.y = gy + d.sy * 0.45;
                    d.moving = false;
                    d.rx = round(d.rx / 1.571) * 1.571;
                    d.rz = round(d.rz / 1.571) * 1.571;
                } else {
                    d.y = gy + d.sy * 0.5;
                    d.vy *= -0.35;
                    d.vx *= 0.55;
                    d.vz *= 0.55;
                    d.wx *= 0.5;
                    d.wz *= 0.5;
                }
            }
            self.items[i] = Some(d);
            self.write(i);
        }
    }

    /// The draw list: `count` instance matrices (16 each) and colours (3 each). Borrowed.
    pub fn draw(&self) -> (&[f32], &[f32]) {
        (&self.m[..self.count * 16], &self.c[..self.count * 3])
    }

    /// The part of `clear()` that is the layer's.
    pub fn clear(&mut self) {
        self.items.clear();
        self.next = 0;
        self.count = 0;
    }
}
