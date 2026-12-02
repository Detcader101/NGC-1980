//! renderkit/gamefx.js, the CPU side: which GPU emitters show, where and how strongly. The particles themselves are
//! drawn by the program from `effects.rs` (their motion is a function of age and seed, done in the vertex shader).
//!
//! - `FIRE_SLOTS` burning-wreck flames + embers: each frame the nearest burning fx emitters claim a slot (fx.rs skips
//!   its own CPU flames for an emitter that has one).
//! - `BURST_SLOTS` explosion spark bursts, round robin; `burst` says false (the CPU sparks are used) past the fog.
//! - one rotor-downwash emitter (dust over land, spray over water) fed by `downwash` each frame, eased in and out.
//!
//! One clock, `t`, advanced only by the dt `update` is given (the game passes 0 while paused).
//! Each system's draw state (`Sys`) is what the JS writes into its mesh and uniforms: shown or not, the mesh's position
//! and uniform scale, the uniforms `rkSize`, `rkOpacity`, `rkTime`. A hidden system keeps its last values.

use ngc_core::jsmath::{hypot3, max, min, pow};
use ngc_core::three::Vector3;

use crate::fx::{Emitter, EmitterId};

pub const FIRE_SLOTS: usize = 10;
pub const BURST_SLOTS: usize = 8;

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = min(1.0, max(0.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}

/// One GPU particle system's per-frame state (mesh + uniforms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sys {
    pub visible: bool,
    pub pos: [f64; 3],
    /// `mesh.scale` (uniform)
    pub scale: f64,
    /// uniform `rkSize`
    pub size: f64,
    /// uniform `rkOpacity`
    pub opacity: f64,
    /// uniform `rkTime`: the seconds the shader animates by
    pub time: f64,
}

impl Sys {
    const fn new(size: f64, opacity: f64) -> Sys {
        Sys { visible: false, pos: [0.0; 3], scale: 1.0, size, opacity, time: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireSlot {
    /// the fx emitter burning in this slot
    pub e: Option<EmitterId>,
    /// `op` (set to 0 and never used by the JS)
    pub op: f64,
    /// effects.rs preset `fire_slot(i)`
    pub fire: Sys,
    /// effects.rs preset `embers_slot(i)`
    pub embers: Sys,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurstSlot {
    pub t0: f64,
    pub life: f64,
    pub op: f64,
    /// effects.rs preset `burst_slot(i)`
    pub s: Sys,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wash {
    pub k: f64,
    pub level: f64,
    pub wet: bool,
    pub fed: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// effects.rs `wash_dust()`
    pub dust: Sys,
    /// effects.rs `wash_spray()`
    pub spray: Sys,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameParticles {
    /// the clock `T`
    pub t: f64,
    pub cam: Vector3,
    pub fog_near: f64,
    pub fog_far: f64,
    pub fires: [FireSlot; FIRE_SLOTS],
    pub bursts: [BurstSlot; BURST_SLOTS],
    pub next_burst: usize,
    pub wash: Wash,
    /// `prefers-reduced-motion`: no embers
    pub reduced_motion: bool,
    /// scratch: the candidates (the JS keeps `cand` at module level and empties it each frame)
    cand: Vec<usize>,
}

impl GameParticles {
    pub fn new(reduced_motion: bool) -> GameParticles {
        GameParticles {
            t: 0.0,
            cam: Vector3::new(0.0, 0.0, 0.0),
            fog_near: 125.0,
            fog_far: 250.0,
            fires: [FireSlot { e: None, op: 0.0, fire: Sys::new(0.8, 0.4), embers: Sys::new(0.09, 0.85) }; FIRE_SLOTS],
            bursts: [BurstSlot { t0: -1e9, life: 1.3, op: 1.0, s: Sys::new(0.16, 1.0) }; BURST_SLOTS],
            next_burst: 0,
            wash: Wash {
                k: 0.0,
                level: 0.0,
                wet: false,
                fed: false,
                x: 0.0,
                y: 0.0,
                z: 0.0,
                dust: Sys::new(1.6, 0.3),
                spray: Sys::new(0.7, 0.3),
            },
            reduced_motion,
            cand: Vec::with_capacity(80),
        }
    }

    fn dist_fade(&self, x: f64, y: f64, z: f64) -> f64 {
        1.0 - smooth(self.fog_near, self.fog_far, hypot3(x - self.cam.x, y - self.cam.y, z - self.cam.z))
    }

    /// `setView(camera, fog)`: the camera's position; the fog's near and far when given.
    pub fn set_view(&mut self, cam: Vector3, fog: Option<(f64, f64)>) {
        self.cam = cam;
        if let Some((near, far)) = fog {
            self.fog_near = near;
            self.fog_far = far;
        }
    }

    /// `assignFires(emitters)`: burning emitters, nearest first (horizontal distance), claim the fire slots.
    pub fn assign_fires(&mut self, emitters: &mut [Emitter]) {
        let mut cand = std::mem::take(&mut self.cand);
        cand.clear();
        for (i, e) in emitters.iter_mut().enumerate() {
            if !e.chimney && e.t > 0.0 {
                e.rk_d = Some(pow(e.x - self.cam.x, 2.0) + pow(e.z - self.cam.z, 2.0));
                cand.push(i);
            }
        }
        // `cand.sort((a, b) => a.rkD - b.rkD)`: a consistent comparator, V8's sort is stable
        cand.sort_by(|&a, &b| {
            let d = emitters[a].rk_d.unwrap_or(0.0) - emitters[b].rk_d.unwrap_or(0.0);
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        cand.truncate(FIRE_SLOTS);
        // went out, fell back, or removed
        for f in self.fires.iter_mut() {
            if let Some(id) = f.e
                && !cand.iter().any(|&c| emitters[c].id == id)
            {
                if let Some(e) = emitters.iter_mut().find(|e| e.id == id) {
                    e.rk = None;
                }
                f.e = None;
            }
        }
        for &c in &cand {
            if emitters[c].rk.is_none() {
                let Some(fi) = self.fires.iter().position(|f| f.e.is_none()) else { break };
                self.fires[fi].e = Some(emitters[c].id);
                emitters[c].rk = Some(fi);
            }
        }
        self.cand = cand;
    }

    /// `burst(x, y, z, s)`: a spark burst on the GPU; false past the fog (the caller then makes CPU sparks).
    pub fn burst(&mut self, x: f64, y: f64, z: f64, s: f64) -> bool {
        if self.dist_fade(x, y, z) <= 0.0 {
            return false;
        }
        let op = self.dist_fade(x, y, z);
        let b = &mut self.bursts[self.next_burst];
        self.next_burst = (self.next_burst + 1) % BURST_SLOTS;
        b.t0 = self.t;
        b.s.pos = [x, y, z];
        b.s.scale = s.sqrt();
        b.s.size = 0.16 * min(2.0, s.sqrt());
        b.op = op;
        true
    }

    /// `downwash(x, y, z, k, wet)`: the rotor's wash this frame (k 0..1).
    pub fn downwash(&mut self, x: f64, y: f64, z: f64, k: f64, wet: bool) {
        let w = &mut self.wash;
        w.fed = true;
        w.x = x;
        w.y = y;
        w.z = z;
        w.k = k;
        w.wet = wet;
    }

    /// `update(dt)`. `emitters` is fx.emitters (the slots read their emitter's position, size and time left).
    pub fn update(&mut self, dt: f64, emitters: &[Emitter]) {
        self.t += dt;
        let calm = self.reduced_motion;
        for fi in 0..FIRE_SLOTS {
            // a slot's emitter is always in the list here (assignFires ran first this frame); a missing one is off
            let e = self.fires[fi].e.and_then(|id| emitters.iter().find(|e| e.id == id)).copied();
            let on = e.is_some();
            let f = &mut self.fires[fi];
            f.fire.visible = on;
            f.embers.visible = on && !calm;
            let Some(e) = e else { continue };
            let s = if e.s != 0.0 && !e.s.is_nan() { e.s } else { 1.0 };
            let fade = min(1.0, e.t / 2.0) * {
                let (cx, cy, cz, n, fa) = (self.cam.x, self.cam.y, self.cam.z, self.fog_near, self.fog_far);
                1.0 - smooth(n, fa, hypot3(e.x - cx, e.y - cy, e.z - cz))
            };
            let f = &mut self.fires[fi];
            f.fire.pos = [e.x, e.y + 0.1, e.z];
            f.fire.scale = s;
            f.fire.size = 0.85 * s;
            f.fire.opacity = 0.24 * fade;
            f.embers.pos = [e.x, e.y + 0.4 * s, e.z];
            f.embers.scale = s.sqrt();
            f.embers.opacity = 0.85 * fade;
            f.fire.time = self.t;
            f.embers.time = self.t;
        }
        for b in self.bursts.iter_mut() {
            let age = self.t - b.t0;
            let on = age >= 0.0 && age < b.life;
            b.s.visible = on;
            if on {
                b.s.opacity = b.op;
                b.s.time = age;
            }
        }
        // downwash: ease in/out so a skid touching down or lifting off does not pop
        let w = &mut self.wash;
        let target = if w.fed { w.k } else { 0.0 };
        w.fed = false;
        w.level += (target - w.level) * min(1.0, dt * 4.0);
        let t = self.t;
        let wash_one = |s: &mut Sys, w: &Wash, is_wet: bool| {
            let lv = if w.wet == is_wet { w.level } else { 0.0 };
            let on = lv > 0.02;
            s.visible = on;
            if !on {
                return;
            }
            s.pos = [w.x, w.y + 0.3, w.z];
            s.opacity = (if is_wet { 0.4 } else { 0.42 }) * min(1.0, lv * 1.4);
            s.time = t;
        };
        let wv = *w;
        wash_one(&mut w.dust, &wv, false);
        wash_one(&mut w.spray, &wv, true);
    }

    /// `clear()`.
    pub fn clear(&mut self, emitters: &mut [Emitter]) {
        for f in self.fires.iter_mut() {
            if let Some(id) = f.e
                && let Some(e) = emitters.iter_mut().find(|e| e.id == id)
            {
                e.rk = None;
            }
            f.e = None;
        }
        for b in self.bursts.iter_mut() {
            b.t0 = -1e9;
        }
        self.wash.level = 0.0;
    }
}
