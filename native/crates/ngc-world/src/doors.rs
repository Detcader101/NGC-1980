//! Doors, gates and hatches: a port of `game/js/interiors/doors.js` (`KINDS`, `createDoorWorld`): their state, their
//! swing, and the collider each leaf is. One registry for the whole game in the JS (`DOORS`); one [`Doors`] here,
//! which the caller owns.
//!
//! A door lives in a host frame (a building's item frame): the plan door `d` ([`DoorSpec`]) in host coordinates, the
//! host's transform, its floor level. `register` returns the same door for the same key, so state survives a chunk
//! being rebuilt.

use std::collections::{HashMap, HashSet};

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin};

use crate::rooms::DoorSpec;

/// A kind's leaf: how far it opens (rad), how long it takes (s), how thick it is (m), the dogs of a watertight door.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub open: f64,
    pub t: f64,
    pub thick: f64,
    pub dogs: f64,
}

/// `KINDS` (an unknown kind is a house door).
pub fn kind(k: &str) -> Kind {
    let (open, t, thick, dogs) = match k {
        "inner" => (1.5, 0.7, 0.04, 0.0),
        "shop" => (1.45, 0.8, 0.05, 0.0),
        "church" => (1.4, 1.6, 0.08, 0.0),
        "mil" => (1.5, 0.8, 0.05, 0.0),
        "barn" => (1.55, 2.4, 0.08, 0.0),
        "garage" => (1.0, 1.6, 0.05, 0.0),
        "wt" => (1.55, 1.8, 0.08, 0.9),
        "hatch" => (1.5, 1.4, 0.08, 0.0),
        "gate" => (1.6, 1.2, 0.08, 0.0),
        _ => (1.45, 0.9, 0.05, 0.0),
    };
    Kind { open, t, thick, dogs }
}

#[inline]
fn ease(a: f64) -> f64 {
    a * a * (3.0 - 2.0 * a)
}

/// A host frame: world = (x, z) + (c u + s v, -s u + c v), heading `yaw`, floor level `y0`.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub y0: f64,
}

impl Host {
    /// `doorHost(it)` / a field gate's host: the item frame at (x, z) turned by yaw, floor at y0.
    pub fn new(x: f64, z: f64, yaw: f64, y0: f64) -> Host {
        Host { x, z, yaw, y0 }
    }
    #[inline]
    fn to_world(self, u: f64, v: f64) -> (f64, f64) {
        let c = cos(self.yaw);
        let s = sin(self.yaw);
        (self.x + c * u + s * v, self.z - s * u + c * v)
    }
}

/// A collider box (ground.js pushBox convention), or a circle when `r` is set and the part is not a door.
#[derive(Clone, Copy, Debug, Default)]
pub struct Part {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub hw: f64,
    pub hl: f64,
    pub y0: f64,
    pub y1: f64,
}

/// The leaf now, in the host frame: hinge point, direction from the hinge along the leaf, its length, angle, lift.
#[derive(Clone, Copy, Debug, Default)]
pub struct Leaf {
    pub hu: f64,
    pub hv: f64,
    pub du: f64,
    pub dv: f64,
    pub len: f64,
    pub ang: f64,
    pub lift: f64,
}

/// A registered door.
#[derive(Clone, Debug)]
pub struct Door {
    pub key: String,
    pub d: DoorSpec,
    pub host: Host,
    pub k: Kind,
    pub a: f64,
    pub want: f64,
    pub dogs: f64,
    /// The leaf as a world collider (kept up to date).
    pub part: Part,
    pub cx: f64,
    pub cz: f64,
    pub cy: f64,
    cell: Option<i64>,
    pub locked: bool,
}

/// A door event: opened / closed (locked: refused; shut: a watertight door's dogs are on).
#[derive(Clone, Debug)]
pub struct Event {
    pub door: usize,
    pub open: bool,
    pub locked: bool,
    pub shut: bool,
}

const G: f64 = 16.0;
#[inline]
fn cell(x: f64, z: f64) -> i64 {
    (x / G).floor() as i64 * 100003 + (z / G).floor() as i64
}

/// The registry (`createDoorWorld()`).
#[derive(Default)]
pub struct Doors {
    pub all: Vec<Door>,
    by_key: HashMap<String, usize>,
    /// The moving doors in insertion order (`Set` iteration order).
    moving: Vec<usize>,
    moving_set: HashSet<usize>,
    grid: HashMap<i64, Vec<usize>>,
    pub events: Vec<Event>,
}

impl Doors {
    pub fn new() -> Doors {
        Doors::default()
    }

    /// `register(key, d, host)`: the same door for the same key (its plan and host refreshed).
    pub fn register(&mut self, key: &str, d: DoorSpec, host: Host) -> usize {
        if let Some(&i) = self.by_key.get(key) {
            self.all[i].d = d;
            self.all[i].host = host;
            self.place(i);
            return i;
        }
        let k = kind(d.kind);
        let i = self.all.len();
        self.all.push(Door {
            key: key.to_string(),
            d,
            host,
            k,
            a: 0.0,
            want: 0.0,
            dogs: 0.0,
            part: Part { x: 0.0, z: 0.0, yaw: 0.0, hw: 0.5, hl: 0.05, y0: 0.0, y1: 2.0 },
            cx: 0.0,
            cz: 0.0,
            cy: 0.0,
            cell: None,
            locked: d.locked,
        });
        self.by_key.insert(key.to_string(), i);
        self.place(i);
        i
    }

    pub fn get(&self, key: &str) -> Option<usize> {
        self.by_key.get(key).copied()
    }

    /// `place(D)`: the doorway's centre in the world and its grid cell; then the leaf.
    pub fn place(&mut self, i: usize) {
        let (cx, cz, cy, c) = {
            let dr = &self.all[i];
            let d = &dr.d;
            let (x, z) = dr.host.to_world(d.u, d.v);
            let cy = dr.host.y0 + d.y + (if d.horizontal { -2.2 } else { d.h * 0.45 });
            (x, z, cy, cell(x, z))
        };
        let old = self.all[i].cell;
        {
            let dr = &mut self.all[i];
            dr.cx = cx;
            dr.cz = cz;
            dr.cy = cy;
        }
        if old != Some(c) {
            if let Some(oc) = old
                && let Some(a) = self.grid.get_mut(&oc)
                && let Some(p) = a.iter().position(|&x| x == i)
            {
                a.remove(p);
            }
            self.grid.entry(c).or_default().push(i);
            self.all[i].cell = Some(c);
        }
        self.update(i);
    }

    /// `leaf(D)`: the leaf in the host frame.
    pub fn leaf(&self, i: usize) -> Leaf {
        let dr = &self.all[i];
        let d = &dr.d;
        let k = ease(dr.a);
        let ang = k * dr.k.open;
        let mut out = Leaf { len: d.w, ang, lift: 0.0, ..Leaf::default() };
        if d.kind == "garage" {
            // up-and-over: the whole leaf goes up and in
            out.hu = if d.ax == 'u' { d.u + d.w / 2.0 } else { d.u };
            out.hv = if d.ax == 'u' { d.v } else { d.v + d.w / 2.0 };
            out.du = if d.ax == 'u' { -1.0 } else { 0.0 };
            out.dv = if d.ax == 'u' { 0.0 } else { -1.0 };
            out.lift = k;
            return out;
        }
        let hg = if d.hinge == 0.0 || d.hinge.is_nan() { 1.0 } else { d.hinge };
        let sw = if d.swing == 0.0 || d.swing.is_nan() { 1.0 } else { d.swing };
        let ca = cos(ang);
        let sa = sin(ang);
        if d.ax == 'u' {
            out.hu = d.u + hg * d.w / 2.0;
            out.hv = d.v;
            out.du = -hg * ca;
            out.dv = sw * sa;
        } else {
            out.hu = d.u;
            out.hv = d.v + hg * d.w / 2.0;
            out.du = sw * sa;
            out.dv = -hg * ca;
        }
        out
    }

    /// `update(D)`: the leaf's world collider.
    pub fn update(&mut self, i: usize) {
        let l = self.leaf(i);
        let dr = &mut self.all[i];
        let h = dr.host;
        let d = dr.d;
        let mu = l.hu + l.du * l.len / 2.0;
        let mv = l.hv + l.dv * l.len / 2.0;
        let (x, z) = h.to_world(mu, mv);
        let p = &mut dr.part;
        p.x = x;
        p.z = z;
        let hy = h.yaw;
        let c = cos(hy);
        let s = sin(hy);
        let dx = c * l.du + s * l.dv;
        let dz = -s * l.du + c * l.dv;
        p.yaw = atan2(-dz, dx);
        p.hw = l.len / 2.0;
        p.hl = max(0.06, dr.k.thick);
        let y0 = h.y0 + d.y;
        if d.kind == "garage" {
            p.y0 = y0 + l.lift * (d.h - 0.2);
            p.y1 = y0 + d.h;
        } else if d.kind == "hatch" {
            p.y0 = y0;
            p.y1 = y0 + 0.9 * sin(l.ang);
        } else {
            p.y0 = y0 - 0.05;
            p.y1 = y0 + d.h;
        }
    }

    fn start(&mut self, i: usize) {
        if self.moving_set.insert(i) {
            self.moving.push(i);
        }
    }

    pub fn toggle(&mut self, i: usize) -> bool {
        if self.all[i].want > 0.5 { self.close(i) } else { self.open(i) }
    }
    pub fn open(&mut self, i: usize) -> bool {
        if self.all[i].locked {
            self.events.push(Event { door: i, open: false, locked: true, shut: false });
            return false;
        }
        if self.all[i].want == 1.0 {
            return true;
        }
        let dr = &mut self.all[i];
        dr.want = 1.0;
        dr.dogs = if dr.a < 0.01 && dr.k.dogs != 0.0 { dr.k.dogs } else { 0.0 };
        self.start(i);
        self.events.push(Event { door: i, open: true, locked: false, shut: false });
        true
    }
    pub fn close(&mut self, i: usize) -> bool {
        if self.all[i].want == 0.0 {
            return true;
        }
        self.all[i].want = 0.0;
        self.all[i].dogs = 0.0;
        self.start(i);
        self.events.push(Event { door: i, open: false, locked: false, shut: false });
        true
    }
    pub fn set(&mut self, i: usize, open: bool) {
        let v = if open { 1.0 } else { 0.0 };
        self.all[i].want = v;
        self.all[i].a = v;
        self.update(i);
    }

    /// `step(dt)`: move the leaves.
    pub fn step(&mut self, dt: f64) {
        // a JS Set iterated while entries are deleted: every entry present at its turn is visited once
        let mut k = 0;
        while k < self.moving.len() {
            let i = self.moving[k];
            if self.all[i].dogs > 0.0 {
                self.all[i].dogs -= dt;
                k += 1;
                continue;
            }
            let dr = &mut self.all[i];
            let v = dt / dr.k.t;
            dr.a += max(-v, min(v, dr.want - dr.a));
            let mut removed = false;
            if (dr.a - dr.want).abs() < 1e-4 {
                dr.a = dr.want;
                removed = true;
                if dr.want == 0.0 && dr.k.dogs != 0.0 {
                    dr.dogs = 0.0;
                    self.events.push(Event { door: i, open: false, locked: false, shut: true });
                }
            }
            self.place(i);
            if removed {
                self.moving.remove(k);
                self.moving_set.remove(&i);
            } else {
                k += 1;
            }
        }
    }

    /// `near(x, z, r)`: doors whose doorway is near (x, z).
    pub fn near(&self, x: f64, z: f64, r: f64) -> Vec<usize> {
        let mut out = Vec::new();
        for i in ((x - r) / G).floor() as i64..=((x + r) / G).floor() as i64 {
            for j in ((z - r) / G).floor() as i64..=((z + r) / G).floor() as i64 {
                if let Some(a) = self.grid.get(&(i * 100003 + j)) {
                    for &dd in a {
                        let d = &self.all[dd];
                        if (d.cx - x).abs() < r + 2.0 && (d.cz - z).abs() < r + 2.0 {
                            out.push(dd);
                        }
                    }
                }
            }
        }
        out
    }

    /// `nearest(x, y, z, fx, fz, reach)`: the door someone at (x, y feet, z) looking along (fx, fz) means.
    pub fn nearest(&self, x: f64, y: f64, z: f64, fx: f64, fz: f64, reach: f64) -> Option<usize> {
        let mut best = None;
        let mut bs = -1e9;
        for dd in self.near(x, z, reach + 1.0) {
            let d = &self.all[dd];
            let dx = d.cx - x;
            let dz = d.cz - z;
            let dist = hypot2(dx, dz);
            if dist > reach || (d.cy - (y + 1.0)).abs() > 1.6 {
                continue;
            }
            let along = if dist > 1e-3 { (dx * fx + dz * fz) / dist } else { 1.0 };
            let sc = along * 1.5 - dist;
            if along < -0.35 && dist > 0.9 {
                continue;
            }
            if sc > bs {
                bs = sc;
                best = Some(dd);
            }
        }
        best
    }
}
