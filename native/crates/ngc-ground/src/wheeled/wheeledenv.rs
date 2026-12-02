//! game/js/units/wheeled/wheeledenv.js: the game world as vehiclefm.js sees it, built on the ground host (ground.js):
//! the terrain through a 1 m lattice cache with bilinear interpolation (road ribbons lifted), bridge decks, ship decks,
//! surfaces per 1 m cell, the sea, and collisions (the ground host, the world's buildings and posts, other vehicles,
//! the fenced shafts, bridge parapets, faces too steep to drive). Expression by expression.
//!
//! Shape: `createWorldEnv({ GR, terrainH, holes, world })` is a [`WorldEnv`] (the shared caches); the per-vehicle
//! state the JS keeps on `V` (`near`, `boxes`, `circles`, `others`, `onBridge`, `bridgeRoad`, `shipNear`,
//! `deckLevel`, `_deck`) is a [`VehWorld`]; `W.forVehicle(V)` is a [`VehicleEnv`] built for each step (it borrows the
//! caches, the host, the world and the vehicle's state; `yNow()` = the sim's `pos[1]`, which vehiclefm.js does not
//! move inside a step). `terrainH` is the world's ([`GroundWorld::terrain_h`]); `o.world` is a [`WheeledWorld`].

use super::tyre::surf;
use super::vehiclefm::{CollideOut, Env, GroundOut};
use crate::root::ground::{Circ, GBox, GroundHost, GroundWorld, deck_h, push_box};
use ngc_core::jsmath;
use ngc_world::net::RoadHere;
use std::collections::HashMap;

/// `CK(i, j)`: the cell key.
#[inline]
fn ck(i: f64, j: f64) -> i64 {
    (i * 4194304.0 + j) as i64
}
/// `LIFT[type] ?? 0.12` (world/chunkgen.js LIFT).
pub fn lift(ty: &str) -> f64 {
    match ty {
        "tarmac" => 0.14,
        "lane" => 0.13,
        "street" => 0.12,
        "dirt" => 0.10,
        _ => 0.12,
    }
}
/// `FROM_GR[name] ?? SURF.grass`: the ground host's surface names as tyre.js indices.
pub fn from_gr(name: &str) -> usize {
    match name {
        "road" => surf::TARMAC,
        "deck" => surf::DECK,
        "rock" => surf::ROCK,
        "grass" => surf::GRASS,
        "sand" => surf::SAND,
        "mud" => surf::MUD,
        "water" => surf::SAND,
        "hole" => surf::ROCK,
        "dirt" => surf::DIRT,
        _ => surf::GRASS,
    }
}

/// A point on a road (`world.roadPoint(world.roadById(id), s, 0)`): position and direction.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoadPt {
    pub x: f64,
    pub z: f64,
    pub dx: f64,
    pub dz: f64,
}
/// A building box near the vehicle (`buildingsNear(...).boxes[i]`, ground host style), with its id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WBox {
    pub b: GBox,
    pub id: Option<String>,
}
/// A post, tree or lamp near the vehicle (`buildingsNear(...).circles[i]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WCircle {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub y0: f64,
    pub y1: f64,
    pub id: Option<String>,
}

/// `o.world` of `createWorldEnv` (the WORLD's queries); defaults = the piece is absent.
pub trait WheeledWorld: GroundWorld {
    /// `!!world.roadAt`.
    fn has_world_road_at(&self) -> bool {
        false
    }
    /// `world.roadAt(x, z)` (world/net.js).
    fn world_road_at(&mut self, _x: f64, _z: f64) -> Option<RoadHere> {
        None
    }
    /// `!!world.roadPoint`.
    fn has_road_point(&self) -> bool {
        false
    }
    /// `world.roadPoint(world.roadById(road), s, 0)`.
    fn road_point(&mut self, _road: i64, _s: f64) -> RoadPt {
        RoadPt::default()
    }
    /// `world.buildingsNear(x, z, r)` (wheeledworld.js `WO.near`); none = no buildings.
    fn buildings_near(&mut self, _x: f64, _z: f64, _r: f64) -> (Vec<WBox>, Vec<WCircle>) {
        (Vec::new(), Vec::new())
    }
    /// `world.vehiclesNear(V, x, z, r)`: the other wheeled vehicles' boxes (`id` = their def); none = no such query.
    fn vehicles_near(&mut self, _me: Option<u64>, _x: f64, _z: f64, _r: f64) -> Option<Vec<GBox>> {
        None
    }
    /// `world.shipNear(x, z, r)`; none = no such query (then a ship is always near).
    fn ship_near(&mut self, _x: f64, _z: f64, _r: f64) -> Option<bool> {
        None
    }
}

/// What wheeledenv.js keeps on the vehicle `V`.
#[derive(Clone, Debug, Default)]
pub struct VehWorld {
    /// `V.self`: the craft (its own footprint is skipped).
    pub self_id: Option<u64>,
    pub near: bool,
    pub boxes: Vec<WBox>,
    pub circles: Vec<WCircle>,
    pub others: Option<Vec<GBox>>,
    pub on_bridge: Option<f64>,
    pub bridge_road: Option<RoadHere>,
    pub ship_near: bool,
    /// `V.deckLevel` (undefined until a deck is found; never cleared)
    pub deck_level: Option<f64>,
    /// `V._deck`: the last height query stood on a deck
    pub on_deck: bool,
    /// `co`: the per-vehicle collision circle (its normal carries over)
    co: Circ,
}
impl VehWorld {
    pub fn new(self_id: Option<u64>) -> VehWorld {
        VehWorld { self_id, co: Circ::new(0.0, 0.0, 0.0, 0.0, 0.0), ..Default::default() }
    }
}

/// `{ h, gx, gz }`: the bilinear terrain and its gradient.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Terr {
    pub h: f64,
    pub gx: f64,
    pub gz: f64,
}

/// `createWorldEnv(o)`: the shared caches.
#[derive(Clone, Debug, Default)]
pub struct WorldEnv {
    pub h: HashMap<i64, f64>,
    pub su: HashMap<i64, usize>,
    pub br: HashMap<i64, f64>,
    pub hits: u64,
    pub misses: u64,
    /// `holes`: the cave shafts (x, z, r).
    pub holes: Vec<[f64; 3]>,
}

impl WorldEnv {
    pub fn new(holes: Vec<[f64; 3]>) -> WorldEnv {
        WorldEnv { holes, ..Default::default() }
    }
    fn road_lift(w: &mut dyn WheeledWorld, x: f64, z: f64) -> f64 {
        if !w.has_world_road_at() {
            return 0.0;
        }
        match w.world_road_at(x, z) {
            Some(r) if !r.bridge => lift(r.typ),
            _ => 0.0,
        }
    }
    fn lat(&mut self, w: &mut dyn WheeledWorld, i: f64, j: f64) -> f64 {
        let k = ck(i, j);
        if let Some(h) = self.h.get(&k) {
            self.hits += 1;
            return *h;
        }
        let h = w.terrain_h(i, j) + Self::road_lift(w, i, j);
        self.h.insert(k, h);
        self.misses += 1;
        h
    }
    /// `terr(x, z)`: bilinear terrain height and gradient on the 1 m lattice.
    pub fn terr(&mut self, w: &mut dyn WheeledWorld, x: f64, z: f64) -> Terr {
        let i = x.floor();
        let j = z.floor();
        let u = x - i;
        let v = z - j;
        let h00 = self.lat(w, i, j);
        let h10 = self.lat(w, i + 1.0, j);
        let h01 = self.lat(w, i, j + 1.0);
        let h11 = self.lat(w, i + 1.0, j + 1.0);
        Terr {
            h: h00 * (1.0 - u) * (1.0 - v) + h10 * u * (1.0 - v) + h01 * (1.0 - u) * v + h11 * u * v,
            gx: (h10 - h00) * (1.0 - v) + (h11 - h01) * v,
            gz: (h01 - h00) * (1.0 - u) + (h11 - h10) * u,
        }
    }
    /// `surfAt(x, z)`: the tyre.js surface per 1 m cell (and the bridge deck height there).
    pub fn surf_at(&mut self, gr: &GroundHost, w: &mut dyn WheeledWorld, x: f64, z: f64) -> usize {
        let i = x.floor();
        let j = z.floor();
        let k = ck(i, j);
        if let Some(s) = self.su.get(&k) {
            return *s;
        }
        let cx = i + 0.5;
        let cz = j + 0.5;
        let r = if w.has_world_road_at() { w.world_road_at(cx, cz) } else { None };
        let s;
        match r {
            Some(r) if (!r.surface.is_empty() && r.road >= 0) || r.road == -1 => {
                s = if r.surface == "dirt" { surf::DIRT } else { surf::TARMAC };
                if r.bridge {
                    self.br.insert(k, r.y + lift(r.typ));
                }
            }
            _ => {
                let gw: &mut dyn GroundWorld = w;
                let smp = gr.sample(gw, cx, cz);
                let mut t = from_gr(smp.surface);
                // wet sand at the tide line and under the shallows is firm
                if t == surf::SAND && smp.h < 0.8 {
                    t = surf::DIRT;
                }
                s = t;
            }
        }
        self.su.insert(k, s);
        s
    }
    /// `bridgeAt(x, z)`.
    pub fn bridge_at(&mut self, gr: &GroundHost, w: &mut dyn WheeledWorld, x: f64, z: f64) -> Option<f64> {
        self.surf_at(gr, w, x, z);
        self.br.get(&ck(x.floor(), z.floor())).copied()
    }
    /// `stats()`: cells cached and the lattice's hit rate.
    pub fn stats(&self) -> (usize, f64) {
        (self.h.len(), self.hits as f64 / jsmath::max(1.0, (self.hits + self.misses) as f64))
    }

    /// `W.frame(V)`: once per vehicle frame before stepping (broadphase, bridge under it, the deck level).
    /// `pos`, `vel`: the sim's; `l`: its `spec.dims.L`.
    pub fn frame(
        &mut self,
        gr: &GroundHost,
        w: &mut dyn WheeledWorld,
        v: &mut VehWorld,
        pos: [f64; 3],
        vel: [f64; 3],
        l: f64,
    ) {
        if self.h.len() > 400000 {
            self.h.clear();
        }
        if self.su.len() > 200000 {
            self.su.clear();
            self.br.clear();
        }
        let (x, z, y) = (pos[0], pos[2], pos[1]);
        let reach = l * 0.6 + 2.0 + jsmath::hypot2(vel[0], vel[2]) * 0.1;
        let mut bp = Circ::new(x, z, reach, y - 1.0, y + 4.0);
        {
            let gw: &mut dyn GroundWorld = w;
            v.near = gr.collide(gw, &mut bp, v.self_id) > 0;
        }
        let (boxes, circles) = w.buildings_near(x, z, reach + 8.0);
        v.boxes = boxes;
        v.circles = circles;
        v.others = w.vehicles_near(v.self_id, x, z, reach + 8.0);
        let by = self.bridge_at(gr, w, x, z);
        v.on_bridge = match by {
            Some(b) if y > b - 1.2 => Some(b),
            _ => None,
        };
        v.bridge_road = None;
        if v.on_bridge.is_some() && w.has_world_road_at() {
            if let Some(mut r) = w.world_road_at(x, z) {
                if r.bridge && r.road >= 0 {
                    r.y += lift(r.typ);
                    v.bridge_road = Some(r);
                }
            }
        }
        v.ship_near = w.ship_near(x, z, 140.0).unwrap_or(true);
        let d = if v.ship_near { deck_h(w, x, z, None) } else { -1e9 };
        if d > -1e8 && (d - y).abs() < 3.0 {
            v.deck_level = Some(d);
        }
    }
}

/// `W.forVehicle(V)`: the vehiclefm env of one vehicle for one step.
pub struct VehicleEnv<'a> {
    pub we: &'a mut WorldEnv,
    pub gr: &'a GroundHost,
    pub w: &'a mut dyn WheeledWorld,
    pub v: &'a mut VehWorld,
    /// `yNow()`: the sim's `pos[1]` (constant through a step)
    pub y: f64,
}

impl VehicleEnv<'_> {
    /// `height(x, z)`.
    pub fn height(&mut self, x: f64, z: f64) -> f64 {
        let t = self.we.terr(self.w, x, z).h;
        let y = self.y;
        let d = if self.v.ship_near { deck_h(self.w, x, z, None) } else { -1e9 };
        if d > -1e8 && d >= t - 0.05 {
            if d < y + 2.5 && d > y - 3.0 {
                self.v.on_deck = true;
                return d;
            }
            if d >= y + 2.5 {
                if let Some(dl) = self.v.deck_level {
                    if (dl - y).abs() < 3.0 {
                        self.v.on_deck = true;
                        return dl;
                    }
                }
            }
        }
        self.v.on_deck = false;
        if let Some(b) = self.we.bridge_at(self.gr, self.w, x, z) {
            if b > t && y > b - 1.5 {
                return b;
            }
        }
        t
    }
    /// `normal(x, z, out)`.
    pub fn normal(&mut self, x: f64, z: f64, out: &mut GroundOut) {
        if self.v.on_deck {
            out.nx = 0.0;
            out.ny = 1.0;
            out.nz = 0.0;
            return;
        }
        let g = self.we.terr(self.w, x, z);
        let b = self.we.bridge_at(self.gr, self.w, x, z);
        if let Some(b) = b {
            if b > g.h && self.y > b - 1.5 {
                out.nx = 0.0;
                out.ny = 1.0;
                out.nz = 0.0;
                return;
            }
        }
        let l = jsmath::hypot3(g.gx, 1.0, g.gz);
        out.nx = -g.gx / l;
        out.ny = 1.0 / l;
        out.nz = -g.gz / l;
    }
    /// `surface(x, z)`.
    pub fn surface(&mut self, x: f64, z: f64) -> usize {
        if self.v.on_deck { surf::DECK } else { self.we.surf_at(self.gr, self.w, x, z) }
    }
    fn take(
        best: &mut (f64, f64, f64, f64, Option<String>),
        d: f64,
        ax: f64,
        ay: f64,
        az: f64,
        who: impl Fn() -> String,
    ) {
        if d > best.0 {
            *best = (d, ax, ay, az, Some(who()));
        }
    }
}

impl Env for VehicleEnv<'_> {
    fn g(&self) -> f64 {
        // `GR.G || 9.81`
        crate::root::ground::GRAV
    }
    fn ground(&mut self, x: f64, z: f64, out: &mut GroundOut) {
        // makeTerrainEnv's ground() without a deck function
        out.vx = 0.0;
        out.vy = 0.0;
        out.vz = 0.0;
        out.mu = Some(1.0);
        out.h = self.height(x, z);
        self.normal(x, z, out);
        out.surf = self.surface(x, z);
    }
    fn has_water(&self) -> bool {
        true
    }
    fn water(&mut self, x: f64, z: f64) -> f64 {
        let t = self.we.terr(self.w, x, z).h;
        if t >= 0.0 {
            return f64::NEG_INFINITY;
        }
        if self.v.ship_near && deck_h(self.w, x, z, None) > -1e8 {
            return f64::NEG_INFINITY;
        }
        0.0
    }
    fn has_collide(&self) -> bool {
        true
    }
    fn collide(&mut self, x: f64, y: f64, z: f64, r: f64, out: &mut CollideOut) -> bool {
        let mut best: (f64, f64, f64, f64, Option<String>) = (0.0, 0.0, 0.0, 0.0, None);
        if self.v.near {
            let co = &mut self.v.co;
            co.x = x;
            co.z = z;
            co.r = r;
            co.y0 = Some(y - r);
            co.y1 = Some(y + r);
            let gw: &mut dyn GroundWorld = self.w;
            if self.gr.collide(gw, co, self.v.self_id) > 0 {
                let dx = co.x - x;
                let dz = co.z - z;
                let d = jsmath::hypot2(dx, dz);
                if d > 1e-6 {
                    Self::take(&mut best, d, dx / d, 0.0, dz / d, || "ground".into());
                }
            }
        }
        for b in &self.v.boxes {
            if y + r < b.b.y0 || y - r > b.b.y1 {
                continue;
            }
            let co = &mut self.v.co;
            co.x = x;
            co.z = z;
            co.r = r;
            co.y0 = Some(y - r);
            co.y1 = Some(y + r);
            if push_box(co, &b.b) {
                let dx = co.x - x;
                let dz = co.z - z;
                let d = jsmath::hypot2(dx, dz);
                if d > 1e-6 {
                    Self::take(&mut best, d, dx / d, 0.0, dz / d, || b.id.clone().unwrap_or_else(|| "building".into()));
                }
            }
        }
        if let Some(others) = &self.v.others {
            for b in others {
                if y + r < b.y0 || y - r > b.y1 {
                    continue;
                }
                let co = &mut self.v.co;
                co.x = x;
                co.z = z;
                co.r = r;
                co.y0 = Some(y - r);
                co.y1 = Some(y + r);
                if push_box(co, b) {
                    let dx = co.x - x;
                    let dz = co.z - z;
                    let d = jsmath::hypot2(dx, dz);
                    if d > 1e-6 {
                        // the JS carries the other vehicle's def object; here its id
                        Self::take(&mut best, d + 0.001, dx / d, 0.0, dz / d, || {
                            format!("def:{}", b.id.map_or(String::from("null"), |i| i.to_string()))
                        });
                    }
                }
            }
        }
        for c in &self.v.circles {
            if y + r < c.y0 || y - r > c.y1 {
                continue;
            }
            let dx = x - c.x;
            let dz = z - c.z;
            let d = jsmath::hypot2(dx, dz);
            let m = r + c.r;
            if d < m && d > 1e-6 {
                Self::take(&mut best, m - d, dx / d, 0.0, dz / d, || c.id.clone().unwrap_or_else(|| "post".into()));
            }
        }
        for hl in &self.we.holes {
            let dx = x - hl[0];
            let dz = z - hl[1];
            let d = jsmath::hypot2(dx, dz);
            let m = r + hl[2];
            if d < m && d > 1e-6 {
                Self::take(&mut best, m - d, dx / d, 0.0, dz / d, || "shaft".into());
            }
        }
        // bridge parapets: keep a vehicle on the deck between its kerbs
        if let Some(br) = self.v.bridge_road.clone() {
            if self.w.has_road_point() && (y - br.y).abs() < 2.5 {
                let p = self.w.road_point(br.road, br.s);
                let lat = (x - p.x) * -p.dz + (z - p.z) * p.dx;
                let lim = br.hw + 0.05;
                if lat.abs() + r > lim {
                    let s = jsmath::sign(lat);
                    let s = if s == 0.0 || s.is_nan() { 1.0 } else { s };
                    Self::take(&mut best, lat.abs() + r - lim, p.dz * s, 0.0, -p.dx * s, || "parapet".into());
                }
            }
        }
        // terrain too steep to drive: a face, not a slope
        let t = self.we.terr(self.w, x, z);
        let bot = y - r;
        if t.h > bot + 0.02 {
            let l = jsmath::hypot3(t.gx, 1.0, t.gz);
            let tny = 1.0 / l;
            if tny < 0.55 && !self.v.on_deck {
                Self::take(&mut best, (t.h - bot) * tny, -t.gx / l, tny, -t.gz / l, || "cliff".into());
            }
        }
        if best.0 <= 0.0 {
            return false;
        }
        out.depth = best.0;
        out.nx = best.1;
        out.ny = best.2;
        out.nz = best.3;
        out.vx = 0.0;
        out.vy = 0.0;
        out.vz = 0.0;
        out.mu = Some(0.45);
        out.id = best.4;
        true
    }
}
