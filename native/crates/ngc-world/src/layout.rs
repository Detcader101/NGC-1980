//! What stands where: a port of `game/js/world/layout.js` (houses along the streets, the church and pub on the
//! square, shops, farmyards with their fields, harbours, lighthouses, power-line poles, radio masts, the control
//! zone's island items). Pure and seeded, cached per [`Net`].
//!
//! Why it is in the ground's crate: every building lot is levelled into the terrain (`footing` -> `addPad`), so the
//! lots of every town and farm near a point are part of `islandH` there. Lots are laid out in the JS order, drawing
//! the same dice, so the platforms land where the JS puts them; the items themselves are data for the renderer and
//! the colliders.
//!
//! An item: `t` (type), x, z and named properties (y = floor level, yaw: front = local +z faces the street, drop =
//! plinth below the floor, w, d, seed, ...), as the JS objects have them. Colours are the JS's hex numbers.

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin, to_int32};
use ngc_core::rng::{Mulberry32, hash2};

use crate::airbase::raw_h;
use crate::jsutil::{js_num_str, v8_sort};
use crate::net::{CELL, Net, RoadKind, Size, pad_of, plaza_r, struct_angle, zone_reserved};
use crate::sites::{BOUND, ISLANDS, Site, SiteKind};

use std::f64::consts::PI;

/// `PAL` of `world/models.js`: the palettes the lots draw from (only what layout.js picks).
pub mod pal {
    pub const WALLS: [u32; 9] =
        [0xe9e5da, 0xe8e0c8, 0xe6d6a8, 0xdcc0a8, 0xc9d3d6, 0xb4ada0, 0xd8d2c4, 0xefe9de, 0xd9c79a];
    pub const ROOFS: [u32; 7] = [0x4b515b, 0x3d424a, 0x575d66, 0xa3553b, 0x8e4a33, 0x6b4330, 0x5c5048];
    pub const DOORS: [u32; 8] = [0x2f5a3a, 0x8a2a22, 0x2a4a7a, 0x222222, 0x5a3a22, 0xc9a227, 0x3f6f7f, 0xe8e8e0];
    pub const CARS: [u32; 12] = [
        0xb8b4a8, 0x8a2a20, 0x2e4a6e, 0x2f5a3a, 0xd6c27a, 0x6e6a62, 0xe6e2d6, 0x8a6a3a, 0x3a3a3e, 0xa04a1a, 0x5a7a8a,
        0x7a2a4a,
    ];
}
const CARK: [&str; 7] = ["saloon", "saloon", "hatch", "hatch", "estate", "mini", "van"];
const FARM_WALLS: [u32; 4] = [0xe9e5da, 0xe8e0c8, 0xd8d2c4, 0x9a9384];

/// A property value of an item.
#[derive(Clone, Debug, PartialEq)]
pub enum P {
    N(f64),
    S(&'static str),
    B(bool),
}

/// One placed thing.
#[derive(Clone, Debug)]
pub struct Item {
    pub t: &'static str,
    pub x: f64,
    pub z: f64,
    pub props: Vec<(&'static str, P)>,
}

impl Item {
    pub fn new(t: &'static str, x: f64, z: f64) -> Item {
        Item { t, x, z, props: Vec::with_capacity(12) }
    }
    pub fn n(mut self, k: &'static str, v: f64) -> Item {
        self.set(k, P::N(v));
        self
    }
    pub fn s(mut self, k: &'static str, v: &'static str) -> Item {
        self.set(k, P::S(v));
        self
    }
    pub fn b(mut self, k: &'static str, v: bool) -> Item {
        self.set(k, P::B(v));
        self
    }
    /// `{ ...f }` of a footing: y and drop.
    fn f(self, f: (f64, f64)) -> Item {
        self.n("y", f.0).n("drop", f.1)
    }
    pub fn set(&mut self, k: &'static str, v: P) {
        if let Some(e) = self.props.iter_mut().find(|e| e.0 == k) {
            e.1 = v;
        } else {
            self.props.push((k, v));
        }
    }
    pub fn get(&self, k: &str) -> Option<&P> {
        self.props.iter().find(|e| e.0 == k).map(|e| &e.1)
    }
    /// A numeric property (NaN when absent, as `undefined` reads in arithmetic).
    pub fn num(&self, k: &str) -> f64 {
        match self.get(k) {
            Some(P::N(v)) => *v,
            _ => f64::NAN,
        }
    }
}

/// `r() * 1e9 | 0`.
#[inline]
fn seed(r: &mut Mulberry32) -> f64 {
    to_int32(r.next_f64() * 1e9) as f64
}
#[inline]
fn pick(r: &mut Mulberry32, a: &[u32]) -> f64 {
    a[r.pick_index(a.len())] as f64
}

/// `toW(x, z, yaw, u, v)`: world point of local (u, v) in a frame at (x, z) turned by yaw (THREE rotation.y).
#[inline]
pub fn to_w(x: f64, z: f64, yaw: f64, u: f64, v: f64) -> (f64, f64) {
    (x + cos(yaw) * u + sin(yaw) * v, z - sin(yaw) * u + cos(yaw) * v)
}

const CORN: [[f64; 2]; 5] = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5], [0.0, 0.0]];

/// The ground a lot is levelled from (`E.hf`): `ground0` while the lived-in world lays itself out, or the caller's
/// height function (main.js's terrainH for the zone's island items).
pub enum Hf<'a> {
    Ground0,
    Ext(&'a dyn Fn(&mut Net, f64, f64) -> f64),
}

impl Net {
    fn hf(&mut self, hf: &Hf, x: f64, z: f64) -> f64 {
        match hf {
            Hf::Ground0 => self.ground0(x, z),
            Hf::Ext(f) => f(self, x, z),
        }
    }

    /// `footing(x, z, yaw, w, d, hf, maxStep)`: floor level and plinth for a w x d footprint, or None in the sea or on a
    /// cliff. `steep` = `Some(E.steep)` when the lots are levelled into platforms (`E.pads`: the wild lands and the
    /// zone villages): then a platform at the mean height is added to the ground (`addPad`).
    pub(crate) fn footing(
        &mut self,
        x: f64,
        z: f64,
        yaw: f64,
        w: f64,
        d: f64,
        hf: &Hf,
        max_step: f64,
        steep: Option<f64>,
    ) -> Option<(f64, f64)> {
        let c = cos(yaw);
        let s = sin(yaw);
        let mut lo = 1e9;
        let mut hi = -1e9;
        let mut sum = 0.0;
        for [u, v] in CORN {
            let px = x + c * u * w + s * v * d;
            let pz = z - s * u * w + c * v * d;
            let h = self.hf(hf, px, pz);
            lo = min(lo, h);
            hi = max(hi, h);
            sum += h;
        }
        if lo < 1.3 || hi - lo > steep.unwrap_or(max_step) {
            return None;
        }
        if steep.is_some() {
            // a platform at the mean height (cut and fill balance), then a short plinth
            let y = max(1.5, sum / CORN.len() as f64);
            let hu = w / 2.0 + 0.8;
            let hv = d / 2.0 + 0.8;
            let mut near = 1e9;
            for [u, v] in
                [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0], [0.0, 1.0], [0.0, -1.0], [1.0, 0.0], [-1.0, 0.0]]
            {
                let (px, pz) = to_w(x, z, yaw, u * hu, v * hv);
                near = min(near, self.edge_dist0(px, pz));
            }
            let sh = max(0.6, min(min(near - 1.9, 3.0 + 1.1 * max(hi - y, y - lo)), 10.0));
            self.add_pad(x, z, y, yaw, hu, hv, sh);
            return Some((y + 0.15, 0.5));
        }
        Some((hi + 0.2, hi + 0.2 - lo + 0.35))
    }

    /// `clearOfRoads`: clear of every road / square / quay by `m` metres at the corners and edge midpoints.
    fn clear_of_roads(&self, x: f64, z: f64, yaw: f64, w: f64, d: f64, m: f64) -> bool {
        for [u, v] in [
            [-0.5, -0.5],
            [0.5, -0.5],
            [0.5, 0.5],
            [-0.5, 0.5],
            [0.0, 0.5],
            [0.0, -0.5],
            [0.5, 0.0],
            [-0.5, 0.0],
            [0.0, 0.0],
        ] {
            let (px, pz) = to_w(x, z, yaw, u * w, v * d);
            if self.edge_dist0(px, pz) < m {
                return false;
            }
        }
        true
    }

    /// The items of a settlement's lots (`townItems(s)`), laid out once and cached.
    pub fn town_items(&mut self, si: usize) -> &[Item] {
        let id = self.settlements[si].id.clone();
        if !self.cache_t.contains_key(&id) {
            let items = self.lay_town(si);
            self.cache_t.insert(id.clone(), items);
        }
        &self.cache_t[&id]
    }

    /// The items of a farm (`farmItems(f)`), laid out once and cached.
    pub fn farm_items(&mut self, fi: usize) -> &[Item] {
        let id = self.farms[fi].id.clone();
        if !self.cache_f.contains_key(&id) {
            let items = self.lay_farm(fi);
            self.cache_f.insert(id.clone(), items);
        }
        &self.cache_f[&id]
    }

    /// Every settlement whose lots are laid out, by id.
    pub fn town_items_cached(&self, id: &str) -> Option<&Vec<Item>> {
        self.cache_t.get(id)
    }
    pub fn farm_items_cached(&self, id: &str) -> Option<&Vec<Item>> {
        self.cache_f.get(id)
    }

    fn lay_town(&mut self, si: usize) -> Vec<Item> {
        let zone = self.settlements[si].zone;
        if !zone {
            // every road, street and track that can pass our lots exists first
            let s = &self.settlements[si];
            let (x, z, r) = (s.x, s.z, s.r);
            self.prep_area(x, z, r + 80.0);
        }
        let steep = if zone { 9.0 } else { 6.0 };
        if !zone {
            self.town_of(si);
        }
        let s = self.settlements[si].clone();
        let lay = s.layout.clone().unwrap_or_default();
        let pr = if zone { 9.0 } else { plaza_r(&s) };
        let block = s.site.map(|i| (i, self.zone_sites.iter().find(|z| z.i == i).unwrap().slots));
        let mut lines: Vec<Line> = Vec::new();
        if let Some(node) = self.nodes.get(&s.id) {
            for &(road, end) in &node.roads {
                let rr = &self.roads[road];
                lines.push(Line { r: road, end, max: min(rr.len, s.r * (if zone { 1.3 } else { 1.15 })) });
            }
        }
        for &id in &lay.streets {
            lines.push(Line { r: id, end: 0, max: self.roads[id].len });
        }
        {
            let key = |l: &Line| -> String {
                let rr = &self.roads[l.r];
                match &rr.key {
                    Some(k) if !k.is_empty() => k.clone(),
                    _ => format!("{}{}", rr.kind.name(), js_num_str(rr.xs[1] as f64)),
                }
            };
            let keys: Vec<(usize, String)> = lines.iter().map(|l| (l.r, key(l))).collect();
            let kof = |l: &Line| keys.iter().find(|k| k.0 == l.r).unwrap().1.clone();
            v8_sort(&mut lines, |a, b| if kof(a) < kof(b) { -1.0 } else { 1.0 });
        }
        let mut t = Town {
            s: s.clone(),
            r: Mulberry32::world(s.seed ^ 0x2c1b3c6d),
            items: Vec::new(),
            occ: Vec::new(),
            pr,
            lines,
            block,
            steep,
        };
        t.occ.push([s.x, s.z, pr + 2.0]);
        let dens = match s.size {
            Size::Hamlet => 0.7,
            Size::Village => 0.82,
            Size::Town => 0.9,
        };
        // the church (villages and towns) and the war memorial on the square
        if s.size != Size::Hamlet {
            for k in 0..16 {
                let a = k as f64 * 2.4 + t.r.next_f64() * 0.3;
                let x = s.x + cos(a) * (pr + 17.0);
                let z = s.z + sin(a) * (pr + 17.0);
                let yaw = atan2(s.x - x, s.z - z);
                if !t.free(x, z, 14.0) || t.blocked(x, z, 16.0) || !self.clear_of_roads(x, z, yaw, 30.0, 18.0, 0.5) {
                    continue;
                }
                let Some(f) = self.footing(x, z, yaw, 28.0, 11.0, &Hf::Ground0, 3.5, Some(steep)) else { continue };
                let sd = seed(&mut t.r);
                t.add(Item::new("church", x, z).n("yaw", yaw).f(f).n("seed", sd), 16.0);
                break;
            }
            let yaw = t.r.next_f64() * 6.0;
            t.items.push(
                Item::new("memorial", s.x + 2.0, s.z - 1.0)
                    .n("yaw", yaw)
                    .n("y", 0.0)
                    .b("ground", true)
                    .n("drop", 0.3)
                    .n("seed", 1.0),
            );
            for _ in 0..3 {
                let a = t.r.next_f64() * 6.28;
                let x = s.x + cos(a) * (pr - 1.5);
                let z = s.z + sin(a) * (pr - 1.5);
                t.items.push(
                    Item::new("bench", x, z)
                        .n("yaw", atan2(s.x - x, s.z - z))
                        .n("y", 0.0)
                        .b("ground", true)
                        .n("drop", 0.0)
                        .n("seed", 0.0),
                );
            }
        }
        self.civic(&mut t);
        // the houses along each street, densest near the square
        for li in 0..t.lines.len() {
            for side in [-1.0, 1.0] {
                let l = t.lines[li];
                let lkind = self.roads[l.r].kind;
                let mut sd = pr + 3.0 + t.r.next_f64() * 4.0;
                while sd < l.max - 4.0 {
                    let dist = if lkind == RoadKind::Street { 0.35 * s.r + sd * 0.6 } else { sd };
                    let cen = max(0.0, 1.0 - dist / s.r);
                    let oc = 1.0 - cen;
                    if t.r.next_f64() > dens * (1.0 - 0.55 * (oc * oc)) || dist > s.r * 1.15 {
                        sd += 6.0 + t.r.next_f64() * 6.0;
                        continue;
                    }
                    let big = s.size == Size::Town && cen > 0.45;
                    let mid = (s.size == Size::Town && cen > 0.2) || (s.size == Size::Village && cen > 0.55);
                    if big && t.r.next_f64() < 0.75 {
                        let units = t.r.int(2.0, 4.0);
                        let uw = t.r.range(5.5, 7.0);
                        let w = units * uw;
                        let d = t.r.range(8.0, 10.0);
                        let back = t.r.range(0.8, 2.2);
                        let it = self.try_lot(
                            &mut t,
                            l,
                            sd + w / 2.0,
                            side,
                            w,
                            d,
                            back,
                            &|r, it| {
                                let floors = if r.next_f64() < 0.6 { 3.0 } else { 2.0 };
                                let roof = pick(r, &pal::ROOFS[..4]);
                                let sd = seed(r);
                                it.n("w", w)
                                    .n("d", d)
                                    .n("units", units)
                                    .n("floors", floors)
                                    .b("shops", true)
                                    .n("roof", roof)
                                    .n("seed", sd)
                            },
                            "terrace",
                        );
                        sd += if it.is_some() { w + t.r.range(0.5, 3.0) } else { 5.0 };
                    } else if mid && t.r.next_f64() < 0.5 {
                        let units = t.r.int(2.0, 3.0);
                        let uw = t.r.range(5.5, 6.5);
                        let w = units * uw;
                        let d = t.r.range(7.5, 9.0);
                        let back = t.r.range(1.5, 4.0);
                        let it = self.try_lot(
                            &mut t,
                            l,
                            sd + w / 2.0,
                            side,
                            w,
                            d,
                            back,
                            &|r, it| {
                                let shops = r.next_f64() < 0.5;
                                let roof = pick(r, &pal::ROOFS);
                                let sd = seed(r);
                                it.n("w", w)
                                    .n("d", d)
                                    .n("units", units)
                                    .n("floors", 2.0)
                                    .b("shops", shops)
                                    .n("roof", roof)
                                    .n("seed", sd)
                            },
                            "terrace",
                        );
                        sd += if it.is_some() { w + t.r.range(2.0, 5.0) } else { 5.0 };
                    } else {
                        let cottage = if s.size == Size::Hamlet { t.r.next_f64() < 0.6 } else { t.r.next_f64() < 0.25 };
                        let w = if cottage { t.r.range(6.5, 8.5) } else { t.r.range(7.5, 10.5) };
                        let d = if cottage { t.r.range(5.0, 6.0) } else { t.r.range(6.5, 8.5) };
                        let back = t.r.range(3.0, 7.0);
                        let it = self.try_lot(
                            &mut t,
                            l,
                            sd + w / 2.0,
                            side,
                            w,
                            d,
                            back,
                            &|r, it| {
                                let floors = if cottage {
                                    1.0
                                } else if r.next_f64() < 0.7 {
                                    2.0
                                } else {
                                    1.0
                                };
                                let wall = pick(r, &pal::WALLS);
                                let roof = pick(r, &pal::ROOFS);
                                let door = pick(r, &pal::DOORS);
                                let rt = if r.next_f64() < 0.22 { "hip" } else { "gable" };
                                let sd = seed(r);
                                it.n("w", w)
                                    .n("d", d)
                                    .n("floors", floors)
                                    .n("wall", wall)
                                    .n("roof", roof)
                                    .n("door", door)
                                    .s("roofType", rt)
                                    .n("seed", sd)
                            },
                            if cottage { "cottage" } else { "house" },
                        );
                        if let Some(ii) = it {
                            let h = t.items[ii].clone();
                            self.garden(&mut t, &h);
                        }
                        sd += if it.is_some() { w + t.r.range(4.0, 12.0) } else { 5.0 };
                    }
                }
            }
        }
        // island villages are small and steep: fill in with cottages wherever the ground allows, facing the square
        if s.zone {
            let (mut k, mut n) = (0, 0);
            while k < 90 && n < 12 {
                k += 1;
                let a = t.r.next_f64() * 6.283;
                let d = pr + 10.0 + t.r.next_f64() * s.r * 1.2;
                let x = s.x + cos(a) * d;
                let z = s.z + sin(a) * d;
                let yaw = atan2(s.x - x, s.z - z);
                let cot = t.r.next_f64() < 0.6;
                let w = if cot { t.r.range(6.5, 8.0) } else { t.r.range(7.5, 9.5) };
                let dd = if cot { t.r.range(5.0, 6.0) } else { t.r.range(6.5, 8.0) };
                let rad = hypot2(w, dd) / 2.0;
                if !t.free(x, z, rad + 1.0)
                    || t.blocked(x, z, rad)
                    || !self.clear_of_roads(x, z, yaw, w + 1.0, dd + 1.0, 1.0)
                {
                    continue;
                }
                let Some(f) = self.footing(x, z, yaw, w, dd, &Hf::Ground0, 4.2, Some(steep)) else { continue };
                let wall = pick(&mut t.r, &pal::WALLS);
                let roof = pick(&mut t.r, &pal::ROOFS);
                let door = pick(&mut t.r, &pal::DOORS);
                let sd = seed(&mut t.r);
                let it = Item::new(if cot { "cottage" } else { "house" }, x, z)
                    .n("yaw", yaw)
                    .f(f)
                    .n("w", w)
                    .n("d", dd)
                    .n("floors", if cot { 1.0 } else { 2.0 })
                    .n("wall", wall)
                    .n("roof", roof)
                    .n("door", door)
                    .s("roofType", "gable")
                    .n("seed", sd);
                let ii = t.add(it, rad);
                let h = t.items[ii].clone();
                self.garden(&mut t, &h);
                n += 1;
            }
        }
        // street furniture: phone box and post box by the square, lamps along town streets, a bus shelter
        if s.size != Size::Hamlet {
            for (ty, d) in [("phone", pr + 2.5), ("post", pr + 2.0)] {
                let a = t.r.next_f64() * 6.28;
                let x = s.x + cos(a) * d;
                let z = s.z + sin(a) * d;
                t.items.push(
                    Item::new(ty, x, z)
                        .n("yaw", atan2(s.x - x, s.z - z))
                        .n("y", 0.0)
                        .b("ground", true)
                        .n("drop", 0.0)
                        .n("seed", 0.0),
                );
            }
            for li in 0..t.lines.len() {
                let l = t.lines[li];
                let (kind, hw) = (self.roads[l.r].kind, self.roads[l.r].hw);
                if kind == RoadKind::Link && li % 2 == 0 {
                    let p = self.pt(l, min(l.max - 6.0, s.r * 0.85));
                    let x = p.x - p.dz * (hw + 2.2);
                    let z = p.z + p.dx * (hw + 2.2);
                    if t.free(x, z, 2.0) {
                        t.items.push(
                            Item::new("shelter", x, z)
                                .n("yaw", atan2(p.dz, -p.dx))
                                .n("y", 0.0)
                                .b("ground", true)
                                .n("drop", 0.0)
                                .n("seed", 0.0),
                        );
                    }
                }
                if s.size == Size::Town || kind == RoadKind::Street {
                    let mut sd = pr + 8.0;
                    while sd < min(l.max, s.r * 0.8) {
                        let p = self.pt(l, sd);
                        if p.br == 0 {
                            let x = p.x + p.dz * (hw + 0.6);
                            let z = p.z - p.dx * (hw + 0.6);
                            if t.free(x, z, 0.5) {
                                t.items.push(
                                    Item::new("lamp", x, z)
                                        .n("yaw", atan2(-p.dz, p.dx))
                                        .n("y", 0.0)
                                        .b("ground", true)
                                        .n("drop", 0.0)
                                        .n("seed", 0.0),
                                );
                            }
                        }
                        sd += 32.0;
                    }
                }
                if kind == RoadKind::Link {
                    let p = self.pt(l, min(l.max - 2.0, s.r));
                    let x = p.x + p.dz * (hw + 1.2);
                    let z = p.z - p.dx * (hw + 1.2);
                    let sd = seed(&mut t.r);
                    t.items.push(
                        Item::new("sign", x, z)
                            .n("yaw", atan2(p.dx, p.dz))
                            .n("y", 0.0)
                            .b("ground", true)
                            .n("drop", 0.0)
                            .n("seed", sd),
                    );
                }
            }
            if s.size == Size::Town && !t.lines.is_empty() {
                // a filling station on the main road out of town
                let l = t.lines[0];
                for k in 0..6 {
                    let it = self.try_lot(
                        &mut t,
                        l,
                        s.r * (0.7 + k as f64 * 0.08),
                        if k % 2 == 1 { 1.0 } else { -1.0 },
                        16.0,
                        12.0,
                        1.5,
                        &|r, it| {
                            let sd = seed(r);
                            it.n("w", 16.0).n("d", 12.0).n("seed", sd)
                        },
                        "petrol",
                    );
                    if it.is_some() {
                        break;
                    }
                }
            }
        }
        self.street_life(&mut t);
        // the harbour: stone quay, a timber pier, boat sheds, pots; boats moor along the pier
        if let Some(q) = lay.quay {
            let mut len = 18.0;
            while len < 60.0 {
                if raw_h(q.x + cos(q.a) * (len + 9.0), q.z + sin(q.a) * (len + 9.0)) < -3.5 {
                    break;
                }
                len += 4.0;
            }
            let yaw = atan2(cos(q.a), sin(q.a)); // local +z points out to sea
            let sea = raw_h(q.x + cos(q.a) * (len * 0.5 + 9.0), q.z + sin(q.a) * (len * 0.5 + 9.0));
            let sd = seed(&mut t.r);
            t.items.push(
                Item::new("quay", q.x, q.z)
                    .n("y", q.y)
                    .n("yaw", yaw)
                    .n("drop", q.y - min(0.0, sea))
                    .n("len", len)
                    .n("seed", sd)
                    .b("harbour", true),
            );
            for sdi in [-1.0, 1.0] {
                let (x, z) = to_w(q.x, q.z, yaw, sdi * 13.0, -3.0);
                if !t.free(x, z, 6.0) || !self.clear_of_roads(x, z, yaw, 6.0, 10.0, 0.5) {
                    continue;
                }
                if let Some(f) = self.footing(x, z, yaw, 6.0, 10.0, &Hf::Ground0, 4.2, Some(steep)) {
                    let sd = seed(&mut t.r);
                    t.add(Item::new("boatshed", x, z).n("yaw", yaw).f(f).n("seed", sd), 6.0);
                }
            }
            let (lx, lz) = to_w(q.x, q.z, yaw, 6.0, -5.0);
            let sd = seed(&mut t.r);
            t.items.push(Item::new("pots", lx, lz).n("yaw", yaw).n("y", q.y).n("drop", 0.0).n("seed", sd));
            self.harbour(&mut t, q.x, q.z, q.y, yaw, len);
            // a lighthouse on the most seaward point near the harbour
            if !s.zone && s.size != Size::Hamlet {
                let mut best: Option<(f64, f64, i32)> = None;
                for k in 0..40 {
                    let a = q.a + ((k % 10) as f64 - 4.5) * 0.25;
                    let d = 80.0 + (k / 10) as f64 * 70.0;
                    let x = q.x + cos(a) * d;
                    let z = q.z + sin(a) * d;
                    let h = raw_h(x, z);
                    if h < 2.5 || h > 40.0 || self.edge_dist0(x, z) < 6.0 || !t.free(x, z, 12.0) {
                        continue;
                    }
                    let mut wet = 0;
                    for j in 0..12 {
                        let jf = j as f64;
                        if raw_h(x + cos(jf * 0.52) * 60.0, z + sin(jf * 0.52) * 60.0) < 0.0 {
                            wet += 1;
                        }
                    }
                    if best.is_none_or(|b| wet > b.2) {
                        best = Some((x, z, wet));
                    }
                }
                if let Some(b) = best
                    && b.2 >= 5
                    && let Some(f) = self.footing(b.0, b.1, 0.0, 6.0, 6.0, &Hf::Ground0, 6.0, Some(steep))
                {
                    let sd = seed(&mut t.r);
                    t.add(Item::new("lighthouse", b.0, b.1).n("yaw", q.a).f(f).n("seed", sd), 10.0);
                }
            }
        }
        t.items
    }

    /// `pt(R, end, sd)`: the point at arc distance sd from the line's square end, the direction away from the square.
    fn pt(&self, l: Line, sd: f64) -> Pt {
        let r = &self.roads[l.r];
        let t = if l.end == 1 { r.len - sd } else { sd };
        let mut i = 0;
        while i + 2 < r.xs.len() && (r.s[i + 1] as f64) < t {
            i += 1;
        }
        let den = {
            let v = r.s[i + 1] as f64 - r.s[i] as f64;
            if v == 0.0 { 1.0 } else { v }
        };
        let f = min(1.0, max(0.0, (t - r.s[i] as f64) / den));
        let mut dx = r.xs[i + 1] as f64 - r.xs[i] as f64;
        let mut dz = r.zs[i + 1] as f64 - r.zs[i] as f64;
        let ln = {
            let v = hypot2(dx, dz);
            if v == 0.0 { 1.0 } else { v }
        };
        dx /= ln;
        dz /= ln;
        if l.end == 1 {
            dx = -dx;
            dz = -dz;
        }
        Pt {
            x: r.xs[i] as f64 + (r.xs[i + 1] as f64 - r.xs[i] as f64) * f,
            z: r.zs[i] as f64 + (r.zs[i + 1] as f64 - r.zs[i] as f64) * f,
            dx,
            dz,
            br: r.br[i],
        }
    }

    /// `tryLot`: stand a w x d building facing the road at arc distance sd on `side`, `back` m behind the edge.
    /// `mk` adds the item's own properties (drawing its dice) once the lot is taken.
    fn try_lot(
        &mut self,
        t: &mut Town,
        l: Line,
        sd: f64,
        side: f64,
        w: f64,
        d: f64,
        back: f64,
        mk: &dyn Fn(&mut Mulberry32, Item) -> Item,
        ty: &'static str,
    ) -> Option<usize> {
        let p = self.pt(l, sd);
        if p.br != 0 {
            return None;
        }
        let nx = -p.dz * side;
        let nz = p.dx * side;
        let off = self.roads[l.r].hw + back + d / 2.0;
        let x = p.x + nx * off;
        let z = p.z + nz * off;
        let yaw = atan2(-nx, -nz);
        let rad = hypot2(w, d) / 2.0;
        if !t.free(x, z, rad) || t.blocked(x, z, rad) {
            return None;
        }
        if !self.clear_of_roads(x, z, yaw, w + 1.0, d + 1.0, 1.0) {
            return None;
        }
        let f = self.footing(x, z, yaw, w, d, &Hf::Ground0, 4.2, Some(t.steep))?;
        let it = mk(&mut t.r, Item::new(ty, x, z).n("yaw", yaw).f(f));
        Some(t.add(it, rad))
    }

    /// `along`: the first lot along the streets that takes a w x d building.
    fn along(
        &mut self,
        t: &mut Town,
        w: f64,
        d: f64,
        back: f64,
        mk: &dyn Fn(&mut Mulberry32, Item) -> Item,
        ty: &'static str,
        from: f64,
        to: f64,
    ) -> Option<usize> {
        let mut k = 0usize;
        while k < 24 && !t.lines.is_empty() {
            let l = t.lines[k % t.lines.len()];
            let sd = max(t.pr + 12.0, t.s.r * (from + (to - from) * ((k as f64 * 0.37) % 1.0)));
            if sd > l.max - w / 2.0 - 2.0 {
                k += 1;
                continue;
            }
            let it = self.try_lot(t, l, sd, if k % 2 == 1 { 1.0 } else { -1.0 }, w, d, back, mk, ty);
            if it.is_some() {
                return it;
            }
            k += 1;
        }
        None
    }

    /// `civic`: the pub on the square, the school with its sign, the chapel and the village hall.
    fn civic(&mut self, t: &mut Town) {
        let s = t.s.clone();
        let pr = t.pr;
        if s.size != Size::Hamlet || t.r.next_f64() < 0.45 {
            let w = t.r.range(9.0, 12.0);
            let d = t.r.range(8.0, 9.5);
            let rad = hypot2(w, d) / 2.0;
            let mk_pub = move |r: &mut Mulberry32, it: Item| {
                let roof = pick(r, &pal::ROOFS);
                let sd = seed(r);
                it.b("pub", true)
                    .b("shops", true)
                    .n("w", w)
                    .n("d", d)
                    .n("units", 1.0)
                    .n("floors", 2.0)
                    .n("roof", roof)
                    .n("seed", sd)
            };
            let mut placed = false;
            for k in 0..14 {
                let a = k as f64 * 2.05 + 0.7 + t.r.next_f64() * 0.3;
                let dist = pr + 2.6 + rad + (if k > 7 { 5.0 } else { 0.0 });
                let x = s.x + cos(a) * dist;
                let z = s.z + sin(a) * dist;
                let yaw = atan2(s.x - x, s.z - z);
                if !t.free(x, z, rad) || t.blocked(x, z, rad) || !self.clear_of_roads(x, z, yaw, w + 1.0, d + 1.0, 1.0)
                {
                    continue;
                }
                let Some(f) = self.footing(x, z, yaw, w, d, &Hf::Ground0, 4.2, Some(t.steep)) else { continue };
                let it = mk_pub(&mut t.r, Item::new("terrace", x, z).n("yaw", yaw).f(f));
                t.add(it, rad);
                placed = true;
                // tables at the side, the landlord's car
                for (u, v, ty, rr) in [
                    (w / 2.0 + 2.2, 1.2, "picnic", 1.3),
                    (w / 2.0 + 2.2, -1.6, "picnic", 1.3),
                    (-w / 2.0 - 2.4, -0.5, "pcar", 2.3),
                ] {
                    let (px, pz) = to_w(x, z, yaw, u, v);
                    if !t.free(px, pz, rr)
                        || t.blocked(px, pz, rr)
                        || self.edge_dist0(px, pz) < rr
                        || self.ground0(px, pz) < 1.2
                    {
                        continue;
                    }
                    t.occ.push([px, pz, rr]);
                    let sd = seed(&mut t.r);
                    let kind = CARK[t.r.pick_index(CARK.len())];
                    let paint = pick(&mut t.r, &pal::CARS);
                    t.items.push(
                        Item::new(ty, px, pz)
                            .n("y", 0.0)
                            .b("ground", true)
                            .n("yaw", yaw)
                            .n("drop", 0.0)
                            .n("seed", sd)
                            .s("kind", kind)
                            .n("paint", paint),
                    );
                }
                break;
            }
            if !placed && s.size != Size::Hamlet {
                self.along(t, w, d, 2.0, &mk_pub, "terrace", 0.1, 0.5); // no room on the square: on the main street
            }
        }
        if s.size == Size::Hamlet || t.lines.is_empty() {
            return;
        }
        let sw = t.r.range(16.0, 20.0);
        let sdp = 15.0;
        let sch = self.along(
            t,
            sw,
            sdp,
            2.0,
            &|r, it| {
                let sd = seed(r);
                it.n("w", sw).n("d", sdp).n("seed", sd)
            },
            "school",
            0.25,
            0.7,
        );
        if let Some(si) = sch {
            let sc = t.items[si].clone();
            let (x, z) = to_w(sc.x, sc.z, sc.num("yaw"), sw / 2.0 + 2.5, sdp / 2.0 + 0.9);
            if t.free(x, z, 0.6) {
                t.items.push(
                    Item::new("psign", x, z)
                        .s("kind", "school")
                        .n("y", 0.0)
                        .b("ground", true)
                        .n("yaw", sc.num("yaw") + PI / 2.0)
                        .n("drop", 0.0)
                        .n("seed", 0.0),
                );
            }
        }
        if s.size == Size::Town || t.r.next_f64() < 0.4 {
            self.along(
                t,
                9.0,
                13.0,
                2.0,
                &|r, it| {
                    let sd = seed(r);
                    it.n("w", 9.0).n("d", 13.0).n("seed", sd)
                },
                "chapel",
                0.2,
                0.6,
            );
        }
        if s.size == Size::Town || t.r.next_f64() < 0.55 {
            self.along(
                t,
                14.0,
                8.0,
                2.5,
                &|r, it| {
                    let wall = pick(r, &pal::WALLS);
                    let roof = pick(r, &pal::ROOFS);
                    let door = pick(r, &pal::DOORS);
                    let sd = seed(r);
                    it.n("w", 14.0).n("d", 8.0).n("wall", wall).n("roof", roof).n("door", door).n("seed", sd)
                },
                "vhall",
                0.3,
                0.9,
            );
        }
    }

    /// `streetLife`: signs at the way in, litter bins, a bus stop flag, cars parked round the square.
    fn street_life(&mut self, t: &mut Town) {
        let s = t.s.clone();
        let pr = t.pr;
        if s.size == Size::Hamlet {
            for k in 0..8 {
                let a = k as f64 * 0.785 + t.r.next_f64() * 0.3;
                let x = s.x + cos(a) * (pr + 1.5);
                let z = s.z + sin(a) * (pr + 1.5);
                if self.edge_dist0(x, z) > 0.4 && t.free(x, z, 0.8) {
                    t.occ.push([x, z, 0.8]);
                    let yaw = t.r.next_f64() * 6.0;
                    t.gi("psign", x, z, yaw, vec![("kind", P::S("finger"))]);
                    break;
                }
            }
            return;
        }
        for i in 0..t.lines.len() {
            let l = t.lines[i];
            let (kind, hw) = (self.roads[l.r].kind, self.roads[l.r].hw);
            if kind != RoadKind::Link {
                continue;
            }
            let p = self.pt(l, min(l.max - 6.0, s.r * 0.95));
            if p.br != 0 {
                continue;
            }
            let yaw = atan2(p.dx, p.dz);
            let nx = -p.dz;
            let nz = p.dx;
            for (side, k, back) in [(1.0, "limit", 0.0), (-1.0, "limit", 0.0), (1.0, "name", 4.0)] {
                let x = p.x + nx * side * (hw + 1.3) + p.dx * back;
                let z = p.z + nz * side * (hw + 1.3) + p.dz * back;
                if t.free(x, z, 0.8) && self.edge_dist0(x, z) > 0.5 {
                    t.gi("psign", x, z, yaw, vec![("kind", P::S(k))]);
                }
            }
            if i % 2 == 1 {
                let q = self.pt(l, min(l.max - 8.0, s.r * 0.6));
                let x = q.x - q.dz * (hw + 1.0);
                let z = q.z + q.dx * (hw + 1.0);
                if q.br == 0 && t.free(x, z, 1.0) && self.edge_dist0(x, z) > 0.4 {
                    t.gi("psign", x, z, atan2(q.dz, -q.dx), vec![("kind", P::S("bus"))]);
                }
            }
        }
        for _ in 0..2 {
            let a = t.r.next_f64() * 6.283;
            let x = s.x + cos(a) * (pr - 0.6);
            let z = s.z + sin(a) * (pr - 0.6);
            if self.clear_sq(t, x, z, 0.6) {
                t.gi("bin", x, z, 0.0, vec![]);
            }
        }
        if pr < 12.0 {
            return;
        }
        let benches: Vec<(f64, f64)> = t.items.iter().filter(|o| o.t == "bench").map(|o| (o.x, o.z)).collect();
        let want = if s.size == Size::Town { 7 } else { 3 };
        let ring = pr - 2.7;
        let a0 = t.r.next_f64() * 6.283;
        let (mut k, mut n) = (0, 0);
        while k < 22 && n < want {
            let a = a0 + k as f64 * 0.52;
            k += 1;
            let x = s.x + cos(a) * ring;
            let z = s.z + sin(a) * ring;
            if t.r.next_f64() < 0.25
                || !self.clear_sq(t, x, z, 2.6)
                || benches.iter().any(|b| hypot2(b.0 - x, b.1 - z) < 2.8)
            {
                continue;
            }
            let yaw = atan2(s.x - x, s.z - z) + (t.r.next_f64() - 0.5) * 0.15;
            let kind = CARK[t.r.pick_index(CARK.len())];
            let paint = pick(&mut t.r, &pal::CARS);
            t.gi("pcar", x, z, yaw, vec![("kind", P::S(kind)), ("paint", P::N(paint))]);
            n += 1;
        }
    }

    /// streetLife's `clear`: off the roads round the square.
    fn clear_sq(&self, t: &Town, x: f64, z: f64, m: f64) -> bool {
        for &l in &t.lines {
            let hw = self.roads[l.r].hw;
            let mut sd = 0.0;
            while sd < t.pr + 8.0 {
                let p = self.pt(l, sd);
                if hypot2(p.x - x, p.z - z) < hw + m {
                    return false;
                }
                sd += 2.0;
            }
        }
        true
    }

    /// `harbour`: slipway, crane, fish boxes, nets, fuel tank, the harbour office, boats on the hard, buoys.
    fn harbour(&mut self, t: &mut Town, qx: f64, qz: f64, qy: f64, yaw: f64, len: f64) {
        let at = |u: f64, v: f64| to_w(qx, qz, yaw, u, v);
        let sd = if t.r.next_f64() < 0.5 { 1.0 } else { -1.0 };
        let on = |t: &mut Town, ty: &'static str, u: f64, v: f64, yo: f64, extra: Vec<(&'static str, P)>| {
            let (x, z) = at(u, v);
            let s = seed(&mut t.r);
            let mut it = Item::new(ty, x, z).n("y", qy).n("yaw", yaw + yo).n("drop", 0.0).n("seed", s);
            for (k, v) in extra {
                it.set(k, v);
            }
            t.items.push(it);
        };
        on(t, "crane", sd * 3.6, 6.2, sd * -0.6, vec![]);
        on(t, "fishbox", -sd * 4.0, 2.6, 0.3, vec![]);
        let yo = t.r.next_f64();
        on(t, "nets", -sd * 5.0, -1.2, yo, vec![]);
        if t.s.size != Size::Hamlet {
            on(t, "fueltank", sd * 5.6, -2.4, PI / 2.0, vec![]);
        }
        // the slip: from the quay's edge straight down into the water until it is 2.5 m deep
        let mut sl = 8.0;
        while sl < 34.0 {
            let (x, z) = at(-sd * 7.5, 5.0 + sl);
            if raw_h(x, z) < -2.5 {
                break;
            }
            sl += 2.0;
        }
        {
            let (x, z) = at(-sd * 7.5, 5.0);
            if t.free(x, z, 2.0) && !t.blocked(x, z, 2.0) {
                t.items.push(
                    Item::new("slip", x, z)
                        .n("y", qy - 0.15)
                        .n("yaw", yaw)
                        .n("drop", 0.0)
                        .n("len", sl)
                        .n("depth", qy + 2.5)
                        .n("seed", 0.0),
                );
                on(t, "hboat", -sd * 7.5, 3.0, PI + 0.1, vec![("L", P::N(4.2))]);
            }
        }
        for u in [10.0, -10.0, 13.0, -13.0] {
            // the harbour office ashore
            let (x, z) = at(u, -5.0);
            let y0 = yaw + PI;
            if !t.free(x, z, 3.0) || t.blocked(x, z, 3.0) || !self.clear_of_roads(x, z, y0, 4.5, 4.0, 0.8) {
                continue;
            }
            if let Some(f) = self.footing(x, z, y0, 3.6, 3.0, &Hf::Ground0, 4.2, Some(t.steep)) {
                t.occ.push([x, z, 3.0]);
                let s = seed(&mut t.r);
                t.items.push(Item::new("office", x, z).n("yaw", y0).f(f).n("w", 3.6).n("d", 3.0).n("seed", s));
                break;
            }
        }
        let (mut k, mut n) = (0, 0);
        while k < 16 && n < 3 {
            // boats hauled up on the hard: where the beach is 0.3-2 m above the sea
            let u = (if k % 2 == 1 { 1.0 } else { -1.0 }) * (12.0 + (k / 2) as f64 * 3.2);
            k += 1;
            let v = 2.0 - t.r.next_f64() * 6.0;
            let (x, z) = at(u, v);
            let h = raw_h(x, z);
            if h < 0.3 || h > 2.0 || !t.free(x, z, 2.6) || t.blocked(x, z, 2.6) || self.edge_dist0(x, z) < 2.5 {
                continue;
            }
            t.occ.push([x, z, 2.6]);
            let byaw = yaw + PI + (t.r.next_f64() - 0.5) * 0.6;
            let s = seed(&mut t.r);
            let bl = 3.6 + t.r.next_f64() * 1.6;
            t.items.push(
                Item::new("hboat", x, z)
                    .n("y", 0.0)
                    .b("ground", true)
                    .n("yaw", byaw)
                    .n("drop", 0.0)
                    .n("seed", s)
                    .n("L", bl),
            );
            n += 1;
        }
        let (mut k, mut n) = (0, 0);
        while k < 10 && n < 4 {
            // mooring buoys out in the bay
            let u = (if k % 2 == 1 { 1.0 } else { -1.0 }) * (9.0 + t.r.next_f64() * 12.0);
            k += 1;
            let v = len * (0.35 + t.r.next_f64() * 0.7);
            let (x, z) = at(u, v);
            if raw_h(x, z) > -1.5 {
                continue;
            }
            let s = seed(&mut t.r);
            t.items.push(Item::new("buoy", x, z).n("y", 0.0).n("yaw", 0.0).n("drop", 0.0).n("seed", s));
            n += 1;
        }
    }

    /// `garden`: washing, a shed, a car on the drive, a tree, a woodpile, a garage.
    fn garden(&mut self, t: &mut Town, h: &Item) {
        let (hx, hz, hyaw, hw, hd) = (h.x, h.z, h.num("yaw"), h.num("w"), h.num("d"));
        let at = |u: f64, v: f64| to_w(hx, hz, hyaw, u, v);
        let put_it = |net: &mut Net,
                      t: &mut Town,
                      ty: &'static str,
                      u: f64,
                      v: f64,
                      yaw_off: f64,
                      rad: f64,
                      extra: Vec<(&'static str, P)>| {
            let (x, z) = at(u, v);
            if !t.free(x, z, rad) || t.blocked(x, z, rad) || net.edge_dist0(x, z) < rad {
                return;
            }
            if net.ground0(x, z) < 1.2 {
                return;
            }
            t.occ.push([x, z, rad]);
            let s = seed(&mut t.r);
            let mut it =
                Item::new(ty, x, z).n("y", 0.0).b("ground", true).n("yaw", hyaw + yaw_off).n("drop", 0.3).n("seed", s);
            for (k, v) in extra {
                it.set(k, v);
            }
            t.items.push(it);
        };
        if t.r.next_f64() < 0.35 {
            let u = (t.r.next_f64() - 0.5) * 2.0;
            put_it(self, t, "laundry", u, -hd / 2.0 - 5.0, 0.0, 3.0, vec![]);
        }
        if t.r.next_f64() < 0.25 {
            put_it(self, t, "shed", hw / 2.0 - 1.0, -hd / 2.0 - 4.5, 0.0, 1.8, vec![]);
        }
        if t.r.next_f64() < 0.4 {
            let paint = pick(&mut t.r, &pal::CARS);
            put_it(self, t, "car", hw / 2.0 + 2.2, hd / 2.0 - 0.5, 0.0, 2.4, vec![("paint", P::N(paint))]);
        }
        if t.r.next_f64() < 0.45 {
            let v = -hd / 2.0 - 2.0 - t.r.next_f64() * 4.0;
            let sc = 0.8 + t.r.next_f64() * 0.7;
            put_it(self, t, "tree", -hw / 2.0 - 3.0, v, 0.0, 2.5, vec![("s", P::N(sc))]);
        }
        if t.r.next_f64() < 0.15 {
            put_it(self, t, "woodpile", -hw / 2.0 - 1.0, -hd / 2.0 - 1.0, PI / 2.0, 1.3, vec![]);
        }
        if t.r.next_f64() < 0.12 {
            put_it(self, t, "garage", -hw / 2.0 - 2.6, 0.5, 0.0, 3.0, vec![]);
        }
    }

    // ------------------------------------------------------------------------------------- farms

    fn lay_farm(&mut self, fi: usize) -> Vec<Item> {
        let (fx, fz) = (self.farms[fi].x, self.farms[fi].z);
        self.prep_area(fx, fz, 60.0);
        let f = self.farms[fi].clone();
        let mut r = Mulberry32::world(f.seed);
        let mut items: Vec<Item> = Vec::new();
        let yaw = f.yaw + PI / 2.0;
        let at = |u: f64, v: f64| to_w(f.x, f.z, yaw, u, v);
        let put = |net: &mut Net,
                   r: &mut Mulberry32,
                   items: &mut Vec<Item>,
                   ty: &'static str,
                   u: f64,
                   v: f64,
                   w: f64,
                   d: f64,
                   extra: Vec<(&'static str, P)>,
                   y0: f64| {
            let (x, z) = at(u, v);
            let ft = net.footing(x, z, yaw + y0, w, d, &Hf::Ground0, 5.0, Some(6.0))?;
            let s = seed(r);
            let mut it = Item::new(ty, x, z).n("yaw", yaw + y0).f(ft).n("w", w).n("d", d).n("seed", s);
            for (k, v) in extra {
                it.set(k, v);
            }
            items.push(it);
            Some(())
        };
        {
            let wall = pick(&mut r, &FARM_WALLS);
            let roof = pick(&mut r, &pal::ROOFS);
            let door = pick(&mut r, &pal::DOORS);
            let extra = vec![
                ("floors", P::N(2.0)),
                ("wall", P::N(wall)),
                ("roof", P::N(roof)),
                ("door", P::N(door)),
                ("roofType", P::S("gable")),
                ("farm", P::B(true)),
            ];
            put(self, &mut r, &mut items, "house", -7.0, 4.0, 9.0, 7.0, extra, 0.0);
        }
        {
            let w = r.range(14.0, 20.0);
            let d = r.range(8.0, 10.0);
            put(self, &mut r, &mut items, "barn", 9.0, -6.0, w, d, vec![], PI / 2.0);
        }
        if r.next_f64() < 0.6 {
            put(self, &mut r, &mut items, "openshed", -8.0, -12.0, 12.0, 6.0, vec![], 0.0);
        }
        if r.next_f64() < 0.4 {
            put(self, &mut r, &mut items, "silo", 16.0, 6.0, 4.4, 4.4, vec![], 0.0);
        }
        if r.next_f64() < 0.6 {
            let (x, z) = at(2.0, -14.0);
            let ty = yaw + r.next_f64() * 6.0;
            let s = seed(&mut r);
            items.push(
                Item::new("tractor", x, z).n("y", 0.0).b("ground", true).n("yaw", ty).n("drop", 0.0).n("seed", s),
            );
        }
        if r.next_f64() < 0.5 {
            let (x, z) = at(-12.0, 10.0);
            let s = seed(&mut r);
            items.push(
                Item::new("laundry", x, z).n("y", 0.0).b("ground", true).n("yaw", yaw).n("drop", 0.3).n("seed", s),
            );
        }
        for fl in &f.fields {
            items.push(
                Item::new("field", fl.x, fl.z)
                    .n("y", 0.0)
                    .n("yaw", fl.yaw)
                    .n("w", fl.w)
                    .n("d", fl.d)
                    .s("crop", fl.crop)
                    .s("wall", f.style)
                    .n("seed", fl.seed as f64)
                    .n("drop", 0.0),
            );
        }
        // the farmyard: parlour, bales, muck heap, trough, trailer, Land Rover, the milk churn stand
        let gi = |r: &mut Mulberry32, items: &mut Vec<Item>, ty: &'static str, u: f64, v: f64, y0: f64| {
            let (x, z) = at(u, v);
            let s = seed(r);
            items
                .push(Item::new(ty, x, z).n("y", 0.0).b("ground", true).n("yaw", yaw + y0).n("drop", 0.0).n("seed", s));
        };
        if r.next_f64() < 0.65 {
            let w = r.range(13.0, 16.0);
            put(self, &mut r, &mut items, "parlour", -3.0, 15.0, w, 6.5, vec![], 0.0);
        }
        if r.next_f64() < 0.6 {
            let y0 = r.next_f64() * 0.5;
            gi(&mut r, &mut items, "balestack", 20.0, -10.0, y0);
        }
        if r.next_f64() < 0.55 {
            gi(&mut r, &mut items, "muck", -18.0, -3.0, 0.0);
        }
        if r.next_f64() < 0.6 {
            gi(&mut r, &mut items, "trough", 7.0, 11.0, PI / 2.0);
        }
        if r.next_f64() < 0.5 {
            let y0 = 1.2 + r.next_f64();
            gi(&mut r, &mut items, "trailer", 3.0, -5.0, y0);
        }
        if r.next_f64() < 0.55 {
            let y0 = 0.4 + r.next_f64() * 0.5;
            gi(&mut r, &mut items, "landrover", 2.0, 9.0, y0);
        }
        if let Some(tr) = f.track {
            let rr = &self.roads[tr];
            if rr.xs.len() > 4 && r.next_f64() < 0.7 {
                let n = rr.xs.len();
                let i = n - 3;
                let dx = rr.xs[i + 1] as f64 - rr.xs[i - 1] as f64;
                let dz = rr.zs[i + 1] as f64 - rr.zs[i - 1] as f64;
                let l = {
                    let v = hypot2(dx, dz);
                    if v == 0.0 { 1.0 } else { v }
                };
                let o = rr.hw + 1.5;
                items.push(
                    Item::new("churns", rr.xs[i] as f64 - dz / l * o, rr.zs[i] as f64 + dx / l * o)
                        .n("y", 0.0)
                        .b("ground", true)
                        .n("yaw", atan2(dz, -dx))
                        .n("drop", 0.0)
                        .n("seed", 0.0),
                );
            }
        }
        items
    }

    // ------------------------------------------------------------------------------------- the control zone

    /// `zoneItems(hf)`: the big islands' villages, and on every island a few cottages round the landing apron, a jetty,
    /// a lighthouse on the radar islands; then the link roads as pieces of their own. `hf` is main.js's terrainH.
    /// Like the JS, it tags the cached village items with `isl`.
    pub fn zone_items(&mut self, hf: &dyn Fn(&mut Net, f64, f64) -> f64) -> Vec<ZonePiece> {
        self.zone_net();
        let ext = Hf::Ext(hf);
        let mut out = Vec::new();
        for zi in 0..self.zone_sites.len() {
            let site = self.zone_sites[zi].clone();
            let i: &Site = &ISLANDS[site.i];
            let p = pad_of(i);
            let mut r = Mulberry32::world(to_int32(i.id as f64 * 977.0 + 13.0));
            let mut items: Vec<Item> = Vec::new();
            let a0 = struct_angle(i);
            let slots = site.slots;
            let blocked = |x: f64, z: f64, rad: f64| {
                zone_reserved(i, x, z, rad) || slots.iter().any(|&(sx, sz)| hypot2(x - sx, z - sz) < 16.0 + rad)
            };
            if let Some(v) = site.village {
                let id = self.settlements[v].id.clone();
                let tagged: Vec<Item> = self.town_items(v).to_vec();
                // it.isl = I.id on the cached objects themselves
                let c = self.cache_t.get_mut(&id).unwrap();
                for it in c.iter_mut() {
                    it.set("isl", P::N(i.id as f64));
                }
                items.extend(tagged);
            }
            // cottages round the rim of small islands, where the ground falls away from the apron
            if site.village.is_none() {
                let (mut k, mut n) = (0, 0);
                while k < 24 && n < 3 {
                    let a = a0 + PI * 0.5 + k as f64 * 0.785 + r.next_f64() * 0.2;
                    k += 1;
                    let d = p.r0 + 9.0 + r.next_f64() * 10.0;
                    let x = p.x + cos(a) * d;
                    let z = p.z + sin(a) * d;
                    let yaw = atan2(p.x - x, p.z - z);
                    if blocked(x, z, 6.0) && hypot2(x - p.x, z - p.z) < p.r0 + 6.0 {
                        continue;
                    }
                    if slots.iter().any(|&(sx, sz)| hypot2(x - sx, z - sz) < 18.0)
                        || items.iter().any(|o| hypot2(o.x - x, o.z - z) < 14.0)
                    {
                        continue;
                    }
                    let Some(f) = self.footing(x, z, yaw, 7.0, 5.5, &ext, 3.5, None) else { continue };
                    let wall = pick(&mut r, &pal::WALLS);
                    let roof = pick(&mut r, &pal::ROOFS);
                    let door = pick(&mut r, &pal::DOORS);
                    let s = seed(&mut r);
                    items.push(
                        Item::new("cottage", x, z)
                            .n("yaw", yaw)
                            .f(f)
                            .n("w", 7.0)
                            .n("d", 5.5)
                            .n("wall", wall)
                            .n("roof", roof)
                            .n("door", door)
                            .n("seed", s),
                    );
                    n += 1;
                    if r.next_f64() < 0.6 {
                        let (lx, lz) = to_w(x, z, yaw, 0.0, -6.0);
                        let s = seed(&mut r);
                        items.push(
                            Item::new("laundry", lx, lz)
                                .n("y", 0.0)
                                .b("ground", true)
                                .n("yaw", yaw)
                                .n("drop", 0.3)
                                .n("seed", s),
                        );
                    }
                }
            }
            // a jetty where there is none: the shore point facing away from the island centre past the apron
            if site.quay.is_none() {
                let a = a0 + PI * (0.7 + r.next_f64() * 0.6);
                let mut d = p.r0 + 6.0;
                while d < i.r + 40.0 {
                    let x = i.x + cos(a) * d;
                    let z = i.z + sin(a) * d;
                    let h = hf(self, x, z);
                    if h < 0.6 {
                        let yaw = atan2(cos(a), sin(a));
                        let s = seed(&mut r);
                        items.push(
                            Item::new("jetty", x, z)
                                .n("yaw", yaw)
                                .n("y", 1.2)
                                .n("drop", 1.2 - min(0.0, raw_h(x + cos(a) * 12.0, z + sin(a) * 12.0)))
                                .n("len", 16.0)
                                .n("seed", s)
                                .b("harbour", true),
                        );
                        break;
                    }
                    d += 2.0;
                }
            }
            if i.kind == SiteKind::Radar || i.name == "NORTH ROCK" || i.name == "SOUTH REEF" {
                // a lighthouse on the seaward rim
                let a = atan2(i.z, i.x) + (r.next_f64() - 0.5) * 0.6;
                let mut d = i.r * 0.9;
                while d > p.r0 + 8.0 {
                    let x = i.x + cos(a) * d;
                    let z = i.z + sin(a) * d;
                    if hf(self, x, z) < 2.0 || blocked(x, z, 6.0) {
                        d -= 3.0;
                        continue;
                    }
                    if let Some(f) = self.footing(x, z, 0.0, 6.0, 6.0, &ext, 6.0, None) {
                        let s = seed(&mut r);
                        items.push(Item::new("lighthouse", x, z).n("yaw", a).f(f).n("seed", s).n("h", 14.0));
                        break;
                    }
                    d -= 3.0;
                }
            }
            for it in items.iter_mut() {
                it.set("isl", P::N(i.id as f64));
            }
            out.push(ZonePiece {
                id: i.id as i64,
                name: i.name,
                x: i.x,
                z: i.z,
                r: i.r,
                items,
                roads: site.roads.clone(),
            });
        }
        // the link roads between the sites: each its own piece, centred on its middle, sized to reach its ends
        for &id in &self.zone_links {
            let rr = &self.roads[id];
            let m = rr.xs.len() >> 1;
            let mut rad = 0.0;
            let mut i = 0;
            while i < rr.xs.len() {
                rad = max(rad, hypot2(rr.xs[i] as f64 - rr.xs[m] as f64, rr.zs[i] as f64 - rr.zs[m] as f64));
                i += 4;
            }
            out.push(ZonePiece {
                id: -1 - id as i64,
                name: "ROAD",
                x: rr.xs[m] as f64,
                z: rr.zs[m] as f64,
                r: rad + 10.0,
                items: Vec::new(),
                roads: vec![id],
            });
        }
        out
    }
}

/// One piece of `zoneItems`: a site (or a link road: id < 0, name "ROAD") with its items and roads.
#[derive(Clone, Debug)]
pub struct ZonePiece {
    pub id: i64,
    pub name: &'static str,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub items: Vec<Item>,
    pub roads: Vec<usize>,
}

/// A wooden power-line pole (`polesOf`).
#[derive(Clone, Copy, Debug)]
pub struct Pole {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
}

/// `polesOf(R)`: 9 m poles along a tarmac / lane link road, one every ~45 m on the left verge.
/// (The JS caches by road key; the answer is a pure function of the road.)
pub fn poles_of(r: &crate::net::Road) -> Vec<Pole> {
    let mut out = Vec::new();
    if r.kind == RoadKind::Link && r.typ != crate::net::RoadType::Dirt {
        let mut next = 20.0;
        for i in 1..r.xs.len().saturating_sub(1) {
            if (r.s[i] as f64) < next {
                continue;
            }
            next = r.s[i] as f64 + 45.0;
            if r.br[i] != 0 || r.br[i - 1] != 0 {
                continue;
            }
            let dx = r.xs[i + 1] as f64 - r.xs[i - 1] as f64;
            let dz = r.zs[i + 1] as f64 - r.zs[i - 1] as f64;
            let l = {
                let v = hypot2(dx, dz);
                if v == 0.0 { 1.0 } else { v }
            };
            let off = r.hw + 3.5;
            out.push(Pole { x: r.xs[i] as f64 - dz / l * off, z: r.zs[i] as f64 + dx / l * off, yaw: atan2(dx, dz) });
        }
    }
    out
}

/// `mastOf(ci, cj)`: a radio / TV mast on the highest open ground of some cells.
pub fn mast_of(ci: i64, cj: i64) -> Option<Item> {
    let (cif, cjf) = (ci as f64, cj as f64);
    if hash2(cif, cjf, 31.0) > 0.22 {
        return None;
    }
    let mut r = Mulberry32::world(to_int32(cif * 3301.0 + cjf * 7919.0 + 77.0));
    let mut best: Option<(f64, f64, f64)> = None;
    for _ in 0..16 {
        let x = (cif + 0.1 + 0.8 * r.next_f64()) * CELL;
        let z = (cjf + 0.1 + 0.8 * r.next_f64()) * CELL;
        if max(x.abs(), z.abs()) < BOUND + 900.0 {
            continue;
        }
        let h = raw_h(x, z);
        if h > 50.0 && h < 420.0 && best.is_none_or(|b| h > b.2) {
            best = Some((x, z, h));
        }
    }
    let b = best?;
    let yaw = r.next_f64() * 6.0;
    let h = 55.0 + r.next_f64() * 30.0;
    let s = seed(&mut r);
    Some(Item::new("mast", b.0, b.1).n("yaw", yaw).n("h", h).n("seed", s))
}

/// A street a town's lots line (`lines`): the road, which end is at the square, how far along it to build.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    r: usize,
    end: u8,
    max: f64,
}

/// `pt()`'s answer.
#[derive(Clone, Copy, Debug)]
struct Pt {
    x: f64,
    z: f64,
    dx: f64,
    dz: f64,
    br: u8,
}

/// One townItems run: the settlement, its dice, its items and occupied circles.
pub(crate) struct Town {
    s: crate::net::Settlement,
    r: Mulberry32,
    items: Vec<Item>,
    occ: Vec<[f64; 3]>,
    pr: f64,
    lines: Vec<Line>,
    /// A zone village keeps clear of its site's reserved ground and building slots.
    block: Option<(usize, [(f64, f64); 2])>,
    steep: f64,
}

impl Town {
    /// `Occ.free`.
    fn free(&self, x: f64, z: f64, r: f64) -> bool {
        for o in &self.occ {
            let (a, b, c) = (o[0] - x, o[1] - z, o[2] + r);
            if a * a + b * b < c * c {
                return false;
            }
        }
        true
    }
    fn add(&mut self, it: Item, rad: f64) -> usize {
        self.occ.push([it.x, it.z, rad]);
        self.items.push(it);
        self.items.len() - 1
    }
    fn blocked(&self, x: f64, z: f64, rad: f64) -> bool {
        match self.block {
            None => false,
            Some((i, slots)) => {
                zone_reserved(&ISLANDS[i], x, z, rad)
                    || slots.iter().any(|&(sx, sz)| hypot2(x - sx, z - sz) < 16.0 + rad)
            }
        }
    }
    /// streetLife's `gi`: a ground item; `extra` was built (dice drawn) before the call, the seed is drawn inside.
    fn gi(&mut self, ty: &'static str, x: f64, z: f64, yaw: f64, extra: Vec<(&'static str, P)>) {
        let s = seed(&mut self.r);
        let mut it = Item::new(ty, x, z).n("y", 0.0).b("ground", true).n("yaw", yaw).n("drop", 0.0).n("seed", s);
        for (k, v) in extra {
            it.set(k, v);
        }
        self.items.push(it);
    }
}
