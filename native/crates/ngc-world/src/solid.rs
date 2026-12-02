//! The lived-in world as something you bump into and stand on: a port of `game/js/world/solid.js` and
//! `game/js/interiors/roomsolid.js` (`roomParts`, `floorHere`, `KEEP`).
//!
//! Colliders (boxes in ground.js's pushBox convention, circles), floors (piers, jetties, rooms, stairs, bridge decks)
//! and surfaces, per 400 m chunk, built the first time something comes near it from the same seeded generators the
//! renderer builds the meshes from, kept in a 16 m grid. Enterable buildings are their rooms (rooms.rs plans: walls with
//! door gaps, furniture, live door leaves from doors.rs). A destroyed building (damage.rs) is a low heap of rubble.
//!
//! The JS keeps the door registry and the plan cache as module singletons; here they are the `doors` and `plans`
//! fields of [`Solid`]. The JS listens to the damage registry and drops a chunk when one of its buildings is destroyed;
//! here the owner calls [`Solid::on_destroyed`].

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, round, sin, to_int32};
use ngc_core::rng::Mulberry32;

use crate::chunkgen::{CHUNK, bld_dims, bld_key, chunk_content, is_building};
use crate::damage::Damage;
use crate::doors::{Doors, Host};
use crate::jsutil::js_num_str;
use crate::layout::{Item, P, ZonePiece, poles_of};
use crate::net::Net;
use crate::rooms::{DoorSpec, Plans, enterable, yaw_of};
use crate::sites::BOUND;

const GRID: f64 = 16.0;
#[inline]
fn k_of(i: i64, j: i64) -> i64 {
    i * 100003 + j
}
/// `LIFT`: a road surface's height over its profile.
fn lift(t: &str) -> f64 {
    match t {
        "tarmac" => 0.14,
        "lane" => 0.13,
        "street" => 0.12,
        "dirt" => 0.10,
        _ => 0.12,
    }
}

/// A solid part: a box (hw, hl) or a circle (r); a door leaf is read live from the registry.
#[derive(Clone, Copy, Debug)]
pub struct SPart {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub hw: f64,
    pub hl: f64,
    /// A circle's radius (a door leaf has r = its width: the JS index radius).
    pub r: Option<f64>,
    pub y0: f64,
    pub y1: f64,
    pub t: &'static str,
    pub soft: bool,
    pub room: bool,
    pub furn: bool,
    /// A door leaf (index into `Solid::doors`).
    pub door: Option<usize>,
}

impl SPart {
    fn bx(x: f64, z: f64, yaw: f64, hw: f64, hl: f64, y0: f64, y1: f64, t: &'static str) -> SPart {
        SPart { x, z, yaw, hw, hl, r: None, y0, y1, t, soft: false, room: false, furn: false, door: None }
    }
    fn circ(x: f64, z: f64, r: f64, y0: f64, y1: f64, t: &'static str) -> SPart {
        SPart {
            x,
            z,
            yaw: 0.0,
            hw: 0.0,
            hl: 0.0,
            r: Some(r),
            y0,
            y1,
            t,
            soft: false,
            room: false,
            furn: false,
            door: None,
        }
    }
}

/// A floor: a rectangle in an item frame at a height, or a ramp (`ry`: y at the axis' low end and high end).
#[derive(Clone, Copy, Debug)]
pub struct SFloor {
    pub x: f64,
    pub z: f64,
    pub c: f64,
    pub s: f64,
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
    pub y: f64,
    pub ry: Option<[f64; 2]>,
    pub ax: Option<char>,
    pub room: bool,
}

/// `floorHere(f, x, z)`: a floor's height at (x, z) (in its rectangle), or None.
pub fn floor_here(f: &SFloor, x: f64, z: f64) -> Option<f64> {
    let dx = x - f.x;
    let dz = z - f.z;
    let u = dx * f.c - dz * f.s;
    let v = dx * f.s + dz * f.c;
    if u < f.u0 || u > f.u1 || v < f.v0 || v > f.v1 {
        return None;
    }
    let Some(ry) = f.ry else { return Some(f.y) };
    let t = if f.ax == Some('v') { (v - f.v0) / (f.v1 - f.v0) } else { (u - f.u0) / (f.u1 - f.u0) };
    Some(ry[0] + (ry[1] - ry[0]) * t)
}

/// One chunk's colliders.
#[derive(Clone, Debug, Default)]
pub struct Chunk {
    pub id: u64,
    pub parts: Vec<SPart>,
    pub grid: HashMap<i64, Vec<usize>>,
    pub floors: Vec<SFloor>,
    /// Enterable buildings: (the item, its plan key).
    pub rooms: Vec<(Item, String)>,
    /// Field gates (door indices).
    pub gates: Vec<usize>,
    pub ms: f64,
}

/// `createWorldSolid(ctx)`.
pub struct Solid {
    pub doors: Doors,
    pub plans: Plans,
    chunks: HashMap<i64, usize>,
    chunk_order: Vec<i64>,
    store: Vec<Chunk>,
    zone_solid: Option<usize>,
    zone: Option<Vec<ZonePiece>>,
    zone_hf: Option<ZoneHf>,
    next_id: u64,
    pub chunks_built: u64,
}

type Hf<'a> = &'a mut dyn FnMut(&mut Net, f64, f64) -> f64;
/// main.js's terrainH for the zone's items, owned by the solid.
pub type ZoneHf = Box<dyn FnMut(&mut Net, f64, f64) -> f64>;

fn in_zone_chunk(i: i64, j: i64) -> bool {
    max(((i as f64 + 0.5) * CHUNK).abs(), ((j as f64 + 0.5) * CHUNK).abs()) < BOUND + 300.0 - CHUNK * 0.5
}

/// KEEP: the part of an enterable item that stays solid outside its rooms (the church tower and churchyard wall, the
/// filling station's canopy posts and sign).
fn keep(t: &str) -> Option<fn(usize) -> bool> {
    match t {
        "church" => Some(|i| i >= 3),
        "petrol" => Some(|i| i >= 1),
        _ => None,
    }
}

impl Solid {
    /// `createWorldSolid({ hf, zone, zoneHf })`: `zone` is the zone's pieces (life.js world.zone: zoneItems), `zone_hf`
    /// main.js's terrainH (the wild lands' hf is passed to each query).
    pub fn new(zone: Option<Vec<ZonePiece>>, zone_hf: Option<ZoneHf>) -> Solid {
        Solid {
            doors: Doors::new(),
            plans: Plans::new(),
            chunks: HashMap::new(),
            chunk_order: Vec::new(),
            store: Vec::new(),
            zone_solid: None,
            zone,
            zone_hf,
            next_id: 0,
            chunks_built: 0,
        }
    }

    /// One item -> its solid parts (`itemParts`).
    fn item_parts(&mut self, net: &mut Net, it: &Item, hf: Hf, out: &mut Vec<SPart>) {
        let ground = it.get("ground") == Some(&P::B(true));
        let y = if ground || it.num("y") == 0.0 && it.t != "field" { hf(net, it.x, it.z) } else { it.num("y") };
        let drop = {
            let d = it.num("drop");
            if d.is_nan() { 0.0 } else { d }
        };
        let y0 = y - drop - 0.3;
        let yaw = yaw_of(it);
        let c = cos(yaw);
        let s = sin(yaw);
        let t = it.t;
        let (ix, iz) = (it.x, it.z);
        let bx = |out: &mut Vec<SPart>, u: f64, v: f64, w: f64, d: f64, h: f64, soft: bool| {
            let mut p = SPart::bx(ix + c * u + s * v, iz - s * u + c * v, yaw, w / 2.0, d / 2.0, y0, y + h, t);
            p.soft = soft;
            out.push(p);
        };
        let circ = |out: &mut Vec<SPart>, u: f64, v: f64, r: f64, h: f64| {
            out.push(SPart::circ(ix + c * u + s * v, iz - s * u + c * v, r, y0, y + h, t));
        };
        let (w, d) = (it.num("w"), it.num("d"));
        let or = |v: f64, dflt: f64| if v.is_nan() || v == 0.0 { dflt } else { v };
        match t {
            "house" => bx(out, 0.0, 0.0, w, d, it.num("floors") * 2.8 + d * 0.6, false),
            "cottage" => bx(out, 0.0, 0.0, w, d, 2.6 + d * 0.72, false),
            "terrace" => bx(out, 0.0, 0.0, w, d, it.num("floors") * 3.0 + d * 0.45, false),
            "hall" => bx(out, 0.0, 0.0, w, d, 3.6 + d * 0.4, false),
            "church" => {
                bx(out, 0.0, 0.0, 20.0, 9.0, 12.0, false);
                bx(out, -2.0, 4.5 + 1.6, 3.4, 3.2, 4.8, false);
                bx(out, -13.0, 0.0, 6.0, 6.5, 8.5, false);
                bx(out, 12.5, 0.0, 5.5, 5.5, 30.0, false);
                let (yw, yd) = (36.0, 23.0);
                bx(out, 0.0, yd / 2.0, yw, 0.5, 0.9, true);
                bx(out, 0.0, -yd / 2.0, yw, 0.5, 0.9, true);
                let iy = it.num("yaw");
                let mut p =
                    SPart::bx(ix + c * yw / 2.0, iz - s * yw / 2.0, iy + PI / 2.0, yd / 2.0, 0.25, y0, y + 0.9, "wall");
                p.soft = true;
                out.push(p);
                let mut p =
                    SPart::bx(ix - c * yw / 2.0, iz + s * yw / 2.0, iy + PI / 2.0, yd / 2.0, 0.25, y0, y + 0.9, "wall");
                p.soft = true;
                out.push(p);
            }
            "petrol" => {
                bx(out, 0.0, -3.5, 7.4, 5.4, 3.5, false);
                for (u, v) in [(-4.0, 2.0), (4.0, 2.0), (-4.0, 5.0), (4.0, 5.0)] {
                    circ(out, u, v, 0.18, 4.4);
                }
                circ(out, 7.0, 5.5, 0.15, 7.0);
            }
            "barn" => bx(out, 0.0, 0.0, w, d, or(it.num("h"), 5.5) + d * 0.32, false),
            "openshed" => {
                for i in 0..=3 {
                    for sd in [-1.0, 1.0] {
                        bx(out, -w / 2.0 + i as f64 * w / 3.0, sd * d / 2.0, 0.3, 0.3, 4.5, false);
                    }
                }
            }
            "silo" => circ(out, 0.0, 0.0, 2.3, 12.6),
            "boatshed" => bx(out, 0.0, 0.0, 6.0, 10.0, 5.2, false),
            "garage" => bx(out, 0.0, 0.0, 3.4, 5.7, 2.7, false),
            "shed" => bx(out, 0.0, 0.0, 2.2, 2.6, 2.5, false),
            "lighthouse" => {
                circ(out, 0.0, 0.0, 2.6, or(it.num("h"), 18.0) + 4.0);
                bx(out, 5.5, 0.0, 6.0, 5.0, 6.2, false);
            }
            "mast" => {
                bx(out, 0.0, 0.0, 3.0, 3.0, or(it.num("h"), 70.0), false);
                bx(out, 7.0, 4.0, 4.3, 3.3, 2.8, false);
            }
            "phone" => bx(out, 0.0, 0.0, 1.05, 1.05, 2.7, false),
            "post" => circ(out, 0.0, 0.0, 0.3, 1.5),
            "shelter" => {
                bx(out, 0.0, -0.7, 3.0, 0.15, 2.4, false);
                bx(out, -1.5, 0.0, 0.12, 1.4, 2.4, false);
                bx(out, 1.5, 0.0, 0.12, 1.4, 2.4, false);
            }
            "memorial" => bx(out, 0.0, 0.0, 1.6, 1.6, 4.0, false),
            "car" => bx(out, 0.0, 0.0, 1.7, 4.3, 1.45, false),
            "tractor" => bx(out, 0.0, 0.0, 1.6, 3.6, 2.9, false),
            "woodpile" => bx(out, 0.0, 0.0, 2.2, 0.9, 1.2, false),
            "lamp" => circ(out, 0.0, 0.0, 0.14, 6.5),
            "school" => {
                bx(out, 0.0, -d / 2.0 + 4.0, w, 8.0, 4.2 + 3.0, false);
                for sd in [-1.0, 1.0] {
                    bx(out, sd * (w / 2.0 - 1.6), -d / 2.0 + 9.1, 2.4, 2.2, 3.5, false);
                    bx(out, sd * (w / 2.0 - 0.15), 0.0, 0.1, d - 0.4, 1.1, true);
                    bx(out, sd * (w / 4.0 + 0.7), d / 2.0 - 0.15, w / 2.0 - 1.6, 0.06, 1.15, true);
                }
            }
            "chapel" => bx(out, 0.0, -1.0, w, d - 2.0, 6.2 + w * 0.42, false),
            "vhall" => bx(out, 0.0, 0.0, w, d, 3.6 + d * 0.4, false),
            "parlour" => {
                bx(out, 0.0, 0.0, w, d, 4.1, false);
                circ(out, -w / 2.0 - 1.6, 0.0, 1.1, 6.4);
            }
            "office" => bx(out, 0.0, 0.0, 3.6, 3.0, 3.5, false),
            "pcar" => {
                let k = match it.get("kind") {
                    Some(P::S(k)) => *k,
                    _ => "",
                };
                bx(
                    out,
                    0.0,
                    0.0,
                    1.7,
                    if k == "mini" {
                        3.05
                    } else if k == "van" {
                        4.5
                    } else {
                        4.3
                    },
                    if k == "van" { 2.05 } else { 1.42 },
                    false,
                )
            }
            "landrover" => bx(out, 0.0, 0.0, 1.7, 4.4, 2.1, false),
            "trailer" => bx(out, 0.0, 0.4, 2.2, 4.4, 1.5, false),
            "picnic" => bx(out, 0.0, 0.0, 1.8, 1.6, 0.75, false),
            "psign" | "bin" => circ(out, 0.0, 0.0, 0.12, 2.4),
            "crane" => circ(out, 0.0, 0.0, 0.25, 3.6),
            "fueltank" => bx(out, 0.0, 0.0, 1.4, 2.8, 2.3, false),
            "fishbox" => bx(out, 0.85, 0.3, 2.5, 1.2, 0.65, false),
            "trough" => bx(out, 0.0, 0.0, 2.4, 0.7, 0.65, false),
            "churns" => bx(out, 0.0, 0.0, 1.6, 1.0, 1.8, false),
            "balestack" => bx(out, 1.6, 0.25, 4.2, 1.0, 1.7, false),
            "hboat" => {
                let l = or(it.num("L"), 4.2);
                bx(out, 0.0, 0.0, l * 0.38, l, 0.9, false)
            }
            "tree" => circ(out, 0.0, 0.0, 0.35 * or(it.num("s"), 1.0), 6.0),
            "field" => self.field_walls(net, it, hf, out),
            _ => {}
        }
    }

    /// A field's walls / hedges, segment by segment, with the gate in its gap.
    fn field_walls(&mut self, net: &mut Net, it: &Item, hf: Hf, out: &mut Vec<SPart>) {
        let mut r = Mulberry32::world(to_int32(it.num("seed")));
        r.next_f64(); // field(): tint = r() first, then the gate side
        let gap = r.int(0.0, 3.0) as usize;
        let hedge = it.get("wall") == Some(&P::S("hedge"));
        let yaw = it.num("yaw");
        let cy = cos(yaw);
        let sy = sin(yaw);
        let (w, d) = (it.num("w"), it.num("d"));
        let wpt = |u: f64, v: f64| (it.x + cy * u + sy * v, it.z - sy * u + cy * v);
        let sides = [
            [[-1.0, -1.0], [1.0, -1.0]],
            [[1.0, -1.0], [1.0, 1.0]],
            [[1.0, 1.0], [-1.0, 1.0]],
            [[-1.0, 1.0], [-1.0, -1.0]],
        ];
        for (k, [[ua, va], [ub, vb]]) in sides.into_iter().enumerate() {
            let len = hypot2((ub - ua) * w / 2.0, (vb - va) * d / 2.0);
            let n = max(1.0, round(len / 6.0)) as usize;
            for q in 0..n {
                let nf = n as f64;
                let qf = q as f64;
                if k == gap && q == n / 2 {
                    self.field_gate(net, it, hf, out, [ua, va, ub, vb], qf / nf, (qf + 1.0) / nf);
                    continue;
                }
                let t0 = qf / nf;
                let t1 = (qf + 1.0) / nf;
                let (x0, z0) = wpt((ua + (ub - ua) * t0) * (w / 2.0 + 1.0), (va + (vb - va) * t0) * (d / 2.0 + 1.0));
                let (x1, z1) = wpt((ua + (ub - ua) * t1) * (w / 2.0 + 1.0), (va + (vb - va) * t1) * (d / 2.0 + 1.0));
                let h0 = hf(net, x0, z0);
                let h1 = hf(net, x1, z1);
                let l = {
                    let v = hypot2(x1 - x0, z1 - z0);
                    if v == 0.0 { 1.0 } else { v }
                };
                let mut p = SPart::bx(
                    (x0 + x1) / 2.0,
                    (z0 + z1) / 2.0,
                    atan2(x1 - x0, z1 - z0),
                    if hedge { 0.6 } else { 0.3 },
                    l / 2.0,
                    min(h0, h1) - 0.3,
                    max(h0, h1) + (if hedge { 1.7 } else { 0.95 }),
                    if hedge { "hedge" } else { "wall" },
                );
                p.soft = true;
                out.push(p);
            }
        }
    }

    /// A five-bar gate hung in the field's gap (doors.rs 'gate').
    fn field_gate(&mut self, net: &mut Net, it: &Item, hf: Hf, out: &mut Vec<SPart>, s: [f64; 4], t0: f64, t1: f64) {
        let [ua, va, ub, vb] = s;
        let (w, d) = (it.num("w"), it.num("d"));
        let uu = |t: f64| (ua + (ub - ua) * t) * (w / 2.0 + 1.0);
        let vv = |t: f64| (va + (vb - va) * t) * (d / 2.0 + 1.0);
        let (u0, v0, u1, v1) = (uu(t0), vv(t0), uu(t1), vv(t1));
        let l = hypot2(u1 - u0, v1 - v0);
        let ax = if (u1 - u0).abs() > (v1 - v0).abs() { 'u' } else { 'v' };
        let um = (u0 + u1) / 2.0;
        let vm = (v0 + v1) / 2.0;
        let yaw = yaw_of(it);
        let c = cos(yaw);
        let sn = sin(yaw);
        let gy = hf(net, it.x + c * um + sn * vm, it.z - sn * um + c * vm);
        let dspec = DoorSpec {
            id: 0,
            u: um,
            v: vm,
            y: 0.0,
            w: min(l - 0.2, 3.6),
            h: 1.15,
            ax,
            hinge: -1.0,
            swing: 1.0,
            kind: "gate",
            c: 13156520.0,
            out: None,
            horizontal: false,
            locked: false,
            gate: true,
        };
        let key = format!("gate:{}:{}:{}", to_int32(it.num("seed")), js_num_str(round(it.x)), js_num_str(round(it.z)));
        let di = self.doors.register(&key, dspec, Host::new(it.x, it.z, yaw, gy));
        out.push(self.door_part(di, true));
    }

    fn door_part(&self, di: usize, soft: bool) -> SPart {
        let d = &self.doors.all[di];
        let p = d.part;
        SPart {
            x: p.x,
            z: p.z,
            yaw: p.yaw,
            hw: p.hw,
            hl: p.hl,
            r: Some(d.d.w),
            y0: p.y0,
            y1: p.y1,
            t: "door",
            soft,
            room: false,
            furn: false,
            door: Some(di),
        }
    }

    /// `roomParts`: an enterable building's walls, furniture, door leaves and floors.
    fn room_parts(
        &mut self,
        net: &mut Net,
        it: &Item,
        hf: Hf,
        parts: &mut Vec<SPart>,
        floors: &mut Vec<SFloor>,
    ) -> Option<String> {
        let mut h = |x: f64, z: f64| hf(net, x, z);
        let p = self.plans.plan_of(it, Some(&mut h))?.clone();
        let yaw = yaw_of(it);
        let c = cos(yaw);
        let s = sin(yaw);
        let y = it.num("y");
        let drop = {
            let d = it.num("drop");
            if d.is_nan() { 0.0 } else { d }
        } + 0.3;
        let bx = |parts: &mut Vec<SPart>, u0: f64, u1: f64, v0: f64, v1: f64, by0: f64, by1: f64, furn: bool| {
            let cu = (u0 + u1) / 2.0;
            let cv = (v0 + v1) / 2.0;
            let mut q = SPart::bx(
                it.x + c * cu + s * cv,
                it.z - s * cu + c * cv,
                yaw,
                (u1 - u0) / 2.0,
                (v1 - v0) / 2.0,
                y + (if by0 <= -0.29 { -drop } else { by0 }),
                y + by1,
                it.t,
            );
            q.room = true;
            q.furn = furn;
            parts.push(q);
        };
        for w in &p.walls {
            if w.u1 - w.u0 > 0.02 && w.v1 - w.v0 > 0.02 {
                bx(parts, w.u0, w.u1, w.v0, w.v1, w.y0, w.y1, false);
            }
        }
        for b in &p.solid {
            bx(parts, b.u0, b.u1, b.v0, b.v1, b.y0, b.y1, true);
        }
        let host = Host::new(it.x, it.z, yaw, y);
        for d in &p.doors {
            let di = self.doors.register(&format!("{}#{}", p.key, d.id), *d, host);
            parts.push(self.door_part(di, false));
        }
        for f in &p.floors {
            floors.push(SFloor {
                x: it.x,
                z: it.z,
                c,
                s,
                u0: f.u0,
                u1: f.u1,
                v0: f.v0,
                v1: f.v1,
                y: y + f.y,
                ry: f.ry.map(|r| [y + r[0], y + r[1]]),
                ax: f.ax,
                room: true,
            });
        }
        Some(p.key)
    }

    /// `anyItem`: one item, whatever it is.
    fn any_item(
        &mut self,
        net: &mut Net,
        dmg: &Damage,
        it: &Item,
        hf: Hf,
        parts: &mut Vec<SPart>,
        floors: &mut Vec<SFloor>,
        rooms: &mut Vec<(Item, String)>,
    ) {
        if is_building(it.t) && dmg.dead(&bld_key(it)) {
            let dd = bld_dims(it);
            let yaw = yaw_of(it);
            let c = cos(yaw);
            let s = sin(yaw);
            let dz = dd.dz;
            let drop = {
                let d = it.num("drop");
                if d.is_nan() { 0.0 } else { d }
            };
            let y = it.num("y");
            let mut p = SPart::bx(
                it.x + s * dz,
                it.z + c * dz,
                yaw,
                dd.w * 0.42,
                dd.d * 0.42,
                y - drop - 0.3,
                y + 0.9,
                "rubble",
            );
            p.soft = true;
            parts.push(p);
            return;
        }
        if it.t == "quay" || it.t == "jetty" {
            let z0 = if it.t == "quay" { 7.5 } else { 0.0 };
            let top = it.num("y") + 0.15;
            let yaw = it.num("yaw");
            let len = it.num("len");
            let (c, s) = (cos(yaw), sin(yaw));
            let fl = |u0: f64, u1: f64, v0: f64, v1: f64| SFloor {
                x: it.x,
                z: it.z,
                c,
                s,
                u0,
                u1,
                v0,
                v1,
                y: top,
                ry: None,
                ax: None,
                room: false,
            };
            floors.push(fl(-1.5, 1.5, z0 - 0.5, z0 + len));
            floors.push(fl(-3.5, 3.5, z0 + len, z0 + len + 3.0));
        } else if enterable(it.t) {
            // roomItem
            if let Some(kf) = keep(it.t) {
                let mut tmp = Vec::new();
                self.item_parts(net, it, hf, &mut tmp);
                for (i, p) in tmp.into_iter().enumerate() {
                    if kf(i) {
                        parts.push(p);
                    }
                }
            }
            match self.room_parts(net, it, hf, parts, floors) {
                Some(key) => rooms.push((it.clone(), key)),
                None => {
                    if keep(it.t).is_none() {
                        self.item_parts(net, it, hf, parts);
                    }
                }
            }
        } else {
            self.item_parts(net, it, hf, parts);
        }
    }

    /// Bridge parapets along a road's bridge segments.
    fn parapets(net: &Net, ri: usize, idx: &[usize], out: &mut Vec<SPart>) {
        let r = &net.roads[ri];
        let lf = lift(r.typ.name());
        for &i in idx {
            if r.br[i] == 0 || i + 1 >= r.xs.len() {
                continue;
            }
            let (ax, az, bx, bz) = (r.xs[i] as f64, r.zs[i] as f64, r.xs[i + 1] as f64, r.zs[i + 1] as f64);
            let dx = bx - ax;
            let dz = bz - az;
            let l = {
                let v = hypot2(dx, dz);
                if v == 0.0 { 1.0 } else { v }
            };
            let nx = -dz / l;
            let nz = dx / l;
            let y = min(r.ys[i] as f64, r.ys[i + 1] as f64) + lf;
            let yt = max(r.ys[i] as f64, r.ys[i + 1] as f64) + lf + 1.0;
            for sd in [1.0, -1.0] {
                let o = sd * (r.hw + 0.22);
                out.push(SPart::bx(
                    (ax + bx) / 2.0 + nx * o,
                    (az + bz) / 2.0 + nz * o,
                    atan2(dx, dz),
                    0.2,
                    l / 2.0 + 0.1,
                    y - 1.1,
                    yt,
                    "parapet",
                ));
            }
        }
    }

    fn index(&mut self, parts: Vec<SPart>, floors: Vec<SFloor>, rooms: Vec<(Item, String)>) -> Chunk {
        let mut grid: HashMap<i64, Vec<usize>> = HashMap::new();
        for (pi, p) in parts.iter().enumerate() {
            let rr = match p.r {
                Some(r) if r != 0.0 => r,
                _ => hypot2(p.hw, p.hl),
            };
            for j in ((p.z - rr) / GRID).floor() as i64..=((p.z + rr) / GRID).floor() as i64 {
                for i in ((p.x - rr) / GRID).floor() as i64..=((p.x + rr) / GRID).floor() as i64 {
                    grid.entry(k_of(i, j)).or_default().push(pi);
                }
            }
        }
        let gates = parts.iter().filter_map(|p| p.door.filter(|&d| self.doors.all[d].d.gate)).collect();
        self.next_id += 1;
        Chunk { id: self.next_id, parts, grid, floors, rooms, gates, ms: 0.0 }
    }

    fn zone(&mut self, net: &mut Net, dmg: &Damage, hf: Hf) -> usize {
        if let Some(z) = self.zone_solid {
            return z;
        }
        let (mut parts, mut floors, mut rooms) = (Vec::new(), Vec::new(), Vec::new());
        if let Some(pieces) = self.zone.clone() {
            let mut zhf = self.zone_hf.take();
            for e in &pieces {
                for it in &e.items {
                    match zhf.as_mut() {
                        Some(f) => self.any_item(net, dmg, it, &mut **f, &mut parts, &mut floors, &mut rooms),
                        None => self.any_item(net, dmg, it, hf, &mut parts, &mut floors, &mut rooms),
                    }
                }
                for &id in &e.roads {
                    if id < net.roads.len() {
                        let idx: Vec<usize> = (0..net.roads[id].xs.len()).collect();
                        Solid::parapets(net, id, &idx, &mut parts);
                    }
                }
            }
            self.zone_hf = zhf;
        }
        let c = self.index(parts, floors, rooms);
        self.store.push(c);
        let z = self.store.len() - 1;
        self.zone_solid = Some(z);
        z
    }

    fn chunk(&mut self, net: &mut Net, dmg: &Damage, hf: Hf, i: i64, j: i64) -> usize {
        let k = k_of(i, j);
        if let Some(&c) = self.chunks.get(&k) {
            return c;
        }
        if in_zone_chunk(i, j) {
            let c = self.zone(net, dmg, hf);
            self.insert_chunk(k, c);
            return c;
        }
        let content = chunk_content(net, i, j, hf);
        let (mut parts, mut floors, mut rooms) = (Vec::new(), Vec::new(), Vec::new());
        for it in &content.items {
            self.any_item(net, dmg, it, hf, &mut parts, &mut floors, &mut rooms);
        }
        for (ri, idx) in &content.roads {
            Solid::parapets(net, *ri, idx, &mut parts);
            for p in poles_of(&net.roads[*ri]) {
                if p.x >= content.x0 && p.x < content.x1 && p.z >= content.z0 && p.z < content.z1 {
                    let y = hf(net, p.x, p.z);
                    parts.push(SPart::circ(p.x, p.z, 0.2, y - 0.5, y + 9.0, "pole"));
                }
            }
        }
        let c = self.index(parts, floors, rooms);
        self.store.push(c);
        let ci = self.store.len() - 1;
        self.insert_chunk(k, ci);
        self.chunks_built += 1;
        if self.chunks.len() > 64 {
            // forget the oldest
            while !self.chunk_order.is_empty() {
                let kk = self.chunk_order.remove(0);
                self.chunks.remove(&kk);
                if self.chunks.len() <= 48 {
                    break;
                }
            }
        }
        ci
    }

    fn insert_chunk(&mut self, k: i64, c: usize) {
        if self.chunks.insert(k, c).is_none() {
            self.chunk_order.push(k);
        }
    }

    /// A building knocked down: its chunk's colliders (and rooms) are built again from the rubble.
    pub fn on_destroyed(&mut self, x: f64, z: f64) {
        let i = (x / CHUNK).floor() as i64;
        let j = (z / CHUNK).floor() as i64;
        if in_zone_chunk(i, j) {
            if let Some(zs) = self.zone_solid {
                let ks: Vec<i64> = self.chunks.iter().filter(|e| *e.1 == zs).map(|e| *e.0).collect();
                for k in ks {
                    self.chunks.remove(&k);
                    self.chunk_order.retain(|&o| o != k);
                }
            }
            self.zone_solid = None;
        } else {
            let k = k_of(i, j);
            if self.chunks.remove(&k).is_some() {
                self.chunk_order.retain(|&o| o != k);
            }
        }
    }

    /// The part as it is now (a door leaf is read from the registry).
    fn live(&self, p: &SPart) -> SPart {
        match p.door {
            Some(d) => self.door_part(d, p.soft),
            None => *p,
        }
    }

    /// `near(x, z, r)`: every solid part whose grid cell is within r of (x, z), each once, in the JS order.
    pub fn near(&mut self, net: &mut Net, dmg: &Damage, hf: Hf, x: f64, z: f64, r: f64) -> Vec<SPart> {
        let mut out = Vec::new();
        let mut seen: HashSet<(u64, usize)> = HashSet::new();
        for j in ((z - r) / GRID).floor() as i64..=((z + r) / GRID).floor() as i64 {
            for i in ((x - r) / GRID).floor() as i64..=((x + r) / GRID).floor() as i64 {
                let ci = self.chunk(
                    net,
                    dmg,
                    hf,
                    (i as f64 * GRID / CHUNK).floor() as i64,
                    (j as f64 * GRID / CHUNK).floor() as i64,
                );
                let c = &self.store[ci];
                let Some(a) = c.grid.get(&k_of(i, j)) else { continue };
                for &pi in a {
                    // a door leaf is one object in the JS wherever it is listed
                    let id = match c.parts[pi].door {
                        Some(d) => (u64::MAX, d),
                        None => (c.id, pi),
                    };
                    if seen.insert(id) {
                        out.push(self.live(&c.parts[pi]));
                    }
                }
            }
        }
        out
    }

    /// `floor(x, z, y, step)`: the floor (pier, room, stair, bridge deck) at (x, z) for something at height y.
    pub fn floor(&mut self, net: &mut Net, dmg: &Damage, hf: Hf, x: f64, z: f64, y: f64, step: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        let ci = self.chunk(net, dmg, hf, (x / CHUNK).floor() as i64, (z / CHUNK).floor() as i64);
        for f in &self.store[ci].floors {
            if let Some(fy) = floor_here(f, x, z)
                && fy <= y + step
                && best.is_none_or(|b| fy > b)
            {
                best = Some(fy);
            }
        }
        if let Some(r) = net.road_at(x, z)
            && r.bridge
        {
            let top = r.y + lift(r.typ);
            if top <= y + step && best.is_none_or(|b| top > b) {
                best = Some(top);
            }
        }
        best
    }

    /// `stairAt(x, z, y)`: on a building's stairs (a ramp floor) at height y?
    pub fn stair_at(&mut self, net: &mut Net, dmg: &Damage, hf: Hf, x: f64, z: f64, y: f64) -> bool {
        let ci = self.chunk(net, dmg, hf, (x / CHUNK).floor() as i64, (z / CHUNK).floor() as i64);
        for f in &self.store[ci].floors {
            if f.ry.is_none() {
                continue;
            }
            if let Some(fy) = floor_here(f, x, z)
                && (fy - y).abs() < 0.35
            {
                return true;
            }
        }
        false
    }

    /// `surface(x, z)`: "road" or "dirt" on a road, else None.
    pub fn surface(net: &mut Net, x: f64, z: f64) -> Option<&'static str> {
        net.road_at(x, z).map(|r| if r.surface == "dirt" { "dirt" } else { "road" })
    }

    /// `chunkAt(x, z)`.
    pub fn chunk_at(&mut self, net: &mut Net, dmg: &Damage, hf: Hf, x: f64, z: f64) -> &Chunk {
        let ci = self.chunk(net, dmg, hf, (x / CHUNK).floor() as i64, (z / CHUNK).floor() as i64);
        &self.store[ci]
    }

    /// `gatesNear(x, z, r)`: field gates within r (door indices).
    pub fn gates_near(&mut self, net: &mut Net, dmg: &Damage, hf: Hf, x: f64, z: f64, r: f64) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for j in ((z - r) / CHUNK).floor() as i64..=((z + r) / CHUNK).floor() as i64 {
            for i in ((x - r) / CHUNK).floor() as i64..=((x + r) / CHUNK).floor() as i64 {
                let ci = self.chunk(net, dmg, hf, i, j);
                for &d in &self.store[ci].gates {
                    let dd = &self.doors.all[d];
                    if (dd.cx - x).abs() < r && (dd.cz - z).abs() < r && !out.contains(&d) {
                        out.push(d);
                    }
                }
            }
        }
        out
    }

    /// `roomsNear(x, z, r)`: the enterable buildings within r: (item, plan key).
    pub fn rooms_near(&mut self, net: &mut Net, dmg: &Damage, hf: Hf, x: f64, z: f64, r: f64) -> Vec<(Item, String)> {
        let mut out: Vec<(Item, String)> = Vec::new();
        let mut seen: HashSet<(u64, usize)> = HashSet::new();
        for j in ((z - r) / CHUNK).floor() as i64..=((z + r) / CHUNK).floor() as i64 {
            for i in ((x - r) / CHUNK).floor() as i64..=((x + r) / CHUNK).floor() as i64 {
                let ci = self.chunk(net, dmg, hf, i, j);
                let c = &self.store[ci];
                for (k, rm) in c.rooms.iter().enumerate() {
                    if seen.contains(&(c.id, k)) || (rm.0.x - x).abs() > r || (rm.0.z - z).abs() > r {
                        continue;
                    }
                    seen.insert((c.id, k));
                    out.push(rm.clone());
                }
            }
        }
        out
    }
}
