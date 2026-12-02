//! game/js/units/wheeled/wheeledworld.js: what of the WORLD (world/layout.js items) a vehicle can run into, and where
//! real parked cars stand (kerbside in the towns, the drivable garden cars of world/parked.js). Expression by
//! expression, on `ngc_world`'s road net and layout (`Net`).
//!
//! The JS reads the net module's state (`settlementsNear`, `farmsIn`, `roadGraph`, `roadPoint`, `netState.zoneSites`,
//! `townItems`, `farmItems`); here every call takes the [`Net`] and `terrainH` as `hf(net, x, z)`.

use super::wheeledenv::{WBox, WCircle};
use crate::root::ground::GBox;
use ngc_core::jsmath;
use ngc_core::jsutil::js_num_str;
use ngc_core::rng::hash2;
use ngc_world::layout::{Item, P};
use ngc_world::net::{Net, RoadType, Size, road_point};
use std::collections::{HashMap, HashSet};

const CELL: f64 = 32.0;
#[inline]
fn ck(i: f64, j: f64) -> i64 {
    (i * 1048576.0 + j) as i64
}
const CIV: [&str; 4] = ["landrover", "hilux", "beetle", "lada"];
/// `FIXED[t]`: (hw, hl, h, dz).
fn fixed(t: &str) -> Option<(f64, f64, f64, f64)> {
    Some(match t {
        "church" => (14.5, 5.6, 18.0, 0.0),
        "petrol" => (3.6, 2.6, 4.0, -3.5),
        "shed" => (1.2, 1.0, 2.4, 0.0),
        "garage" => (1.6, 2.9, 2.6, 0.0),
        "woodpile" => (1.2, 0.5, 1.2, 0.0),
        "shelter" => (1.6, 0.8, 2.4, 0.0),
        "tractor" => (0.95, 1.8, 2.6, 0.0),
        "car" => (0.85, 2.15, 1.5, 0.0),
        _ => return None,
    })
}
/// `ROUND[t]`.
fn round_r(t: &str) -> Option<f64> {
    Some(match t {
        "silo" => 2.25,
        "lighthouse" => 2.3,
        "memorial" => 0.8,
        "phone" => 0.55,
        "post" => 0.3,
        "lamp" => 0.13,
        "sign" => 0.1,
        "mast" => 1.0,
        _ => return None,
    })
}
const BOXED: [&str; 6] = ["house", "cottage", "terrace", "barn", "openshed", "boatshed"];

/// JS truthiness of an item property.
fn truthy(it: &Item, k: &str) -> bool {
    match it.get(k) {
        Some(P::N(v)) => *v != 0.0 && !v.is_nan(),
        Some(P::S(s)) => !s.is_empty(),
        Some(P::B(b)) => *b,
        None => false,
    }
}
/// `it.k || d` on a number.
fn num_or(it: &Item, k: &str, d: f64) -> f64 {
    let v = it.num(k);
    if v == 0.0 || v.is_nan() { d } else { v }
}

/// `isDrivableCar`, `drivableCarKind`, `drivableCarPaint` (world/parked.js).
pub fn drivable_car_kind(it: &Item) -> usize {
    (hash2(jsmath::round(it.x * 2.0), jsmath::round(it.z * 2.0), 4421.0) * 4.0).floor() as usize
}
pub fn drivable_car_paint(it: &Item) -> f64 {
    (hash2(jsmath::round(it.x * 2.0), jsmath::round(it.z * 2.0), 4423.0) * 6.0).floor()
}

/// An obstacle in the grid: a circle (`c: true`) or a box.
#[derive(Clone, Debug, PartialEq)]
pub enum Obs {
    Circle(WCircle),
    Box(WBox),
}
impl Obs {
    fn xz(&self) -> (f64, f64) {
        match self {
            Obs::Circle(c) => (c.x, c.z),
            Obs::Box(b) => (b.b.x, b.b.z),
        }
    }
}
/// A parked car: `{ key, x, z, y, yaw, kind, paint }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ParkedCar {
    pub key: String,
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub yaw: f64,
    pub kind: &'static str,
    pub paint: f64,
}

/// `createWorldObstacles({ terrainH, zoneItems })`.
#[derive(Clone, Debug)]
pub struct WorldObstacles {
    grid: HashMap<i64, Vec<usize>>,
    objs: Vec<Obs>,
    done: HashSet<String>,
    pub cars: Vec<ParkedCar>,
    car_keys: HashSet<String>,
    zone_done: bool,
    last_wild: (f64, f64),
    /// `zoneItems()`: the control zone's village and cottage items (main.js's `world.zone`).
    pub zone_items: Vec<Item>,
}

pub type Hf<'a> = &'a mut dyn FnMut(&mut Net, f64, f64) -> f64;

impl WorldObstacles {
    pub fn new(zone_items: Vec<Item>) -> WorldObstacles {
        WorldObstacles {
            grid: HashMap::new(),
            objs: Vec::new(),
            done: HashSet::new(),
            cars: Vec::new(),
            car_keys: HashSet::new(),
            zone_done: false,
            last_wild: (1e12, 1e12),
            zone_items,
        }
    }
    /// `WO.count`: grid cells in use.
    pub fn count(&self) -> usize {
        self.grid.len()
    }
    fn put(&mut self, x: f64, z: f64, rad: f64, o: Obs) {
        let id = self.objs.len();
        self.objs.push(o);
        let mut i = ((x - rad) / CELL).floor();
        while i <= ((x + rad) / CELL).floor() {
            let mut j = ((z - rad) / CELL).floor();
            while j <= ((z + rad) / CELL).floor() {
                self.grid.entry(ck(i, j)).or_default().push(id);
                j += 1.0;
            }
            i += 1.0;
        }
    }
    fn add_item(&mut self, hf: Hf, net: &mut Net, it: &Item) {
        let y = if truthy(it, "ground") || !truthy(it, "y") { hf(net, it.x, it.z) } else { it.num("y") };
        let y0 = y - num_or(it, "drop", 0.0) - 0.6;
        if it.t == "car" && ngc_world::chunkgen::is_drivable_car(it) {
            let key = format!("{},{}", js_num_str(jsmath::round(it.x * 2.0)), js_num_str(jsmath::round(it.z * 2.0)));
            if !self.car_keys.contains(&key) {
                self.car_keys.insert(key.clone());
                self.cars.push(ParkedCar {
                    key,
                    x: it.x,
                    z: it.z,
                    y,
                    yaw: it.num("yaw"),
                    kind: CIV[drivable_car_kind(it)],
                    paint: drivable_car_paint(it),
                });
            }
            return;
        }
        if it.t == "tree" {
            let r = 0.3 * num_or(it, "s", 1.0);
            self.put(
                it.x,
                it.z,
                1.0,
                Obs::Circle(WCircle { x: it.x, z: it.z, r, y0, y1: y + 6.0, id: Some("tree".into()) }),
            );
            return;
        }
        if let Some(rr) = round_r(it.t) {
            self.put(
                it.x,
                it.z,
                rr + 1.0,
                Obs::Circle(WCircle { x: it.x, z: it.z, r: rr, y0, y1: y + 12.0, id: Some(it.t.into()) }),
            );
            return;
        }
        let (hw, hl, h, dz);
        if BOXED.contains(&it.t) && truthy(it, "w") && truthy(it, "d") {
            hw = it.num("w") / 2.0;
            hl = it.num("d") / 2.0;
            h = if it.t == "barn" { 9.0 } else { num_or(it, "floors", 1.0) * 3.0 + 3.0 };
            dz = 0.0;
        } else if let Some(f) = fixed(it.t) {
            (hw, hl, h, dz) = f;
        } else {
            return;
        }
        let yaw = it.num("yaw");
        let c = jsmath::cos(yaw);
        let s = jsmath::sin(yaw);
        let x = it.x + s * dz;
        let z = it.z + c * dz;
        let b = GBox { x, z, yaw, hl, hw, y0, y1: y + h, id: None };
        self.put(x, z, jsmath::hypot2(hw, hl) + 1.0, Obs::Box(WBox { b, id: Some(it.t.into()) }));
    }
    fn ensure_zone(&mut self, hf: Hf, net: &mut Net) {
        if self.zone_done {
            return;
        }
        self.zone_done = true;
        let items = std::mem::take(&mut self.zone_items);
        for it in &items {
            self.add_item(hf, net, it);
        }
        self.zone_items = items;
        let villages: Vec<usize> = net.zone_sites.iter().filter_map(|s| s.village).collect();
        for v in villages {
            self.kerbside(hf, net, v);
        }
    }
    /// `kerbside(S)`: cars on the verge along a town's streets.
    fn kerbside(&mut self, hf: Hf, net: &mut Net, si: usize) {
        let (sx, sz, sr, size) = {
            let s = &net.settlements[si];
            (s.x, s.z, s.r, s.size)
        };
        let (roads, _) = net.road_graph(sx, sz, sr + 20.0);
        let pr = match size {
            Size::Hamlet => 7.0,
            Size::Village => 12.0,
            Size::Town => 16.0,
        };
        for rid in roads {
            let road = net.roads[rid].clone();
            if road.typ == RoadType::Dirt {
                continue;
            }
            let mut sd = 8.0;
            while sd < road.len - 8.0 {
                let mut q = road_point(&road, sd, 0.0);
                let dc = jsmath::hypot2(q.x - sx, q.z - sz);
                if dc > sr * 0.95 || dc < pr + 5.0 || q.bridge {
                    sd += 16.0;
                    continue;
                }
                for side in [-1.0, 1.0] {
                    let hs = hash2(jsmath::round(q.x), jsmath::round(q.z), if side > 0.0 { 4431.0 } else { 4433.0 });
                    if hs > 0.3 {
                        continue;
                    }
                    q = road_point(&road, sd, side * (road.hw + 1.0));
                    let (x, z) = (q.x, q.z);
                    let key = format!("k{},{}", js_num_str(jsmath::round(x * 2.0)), js_num_str(jsmath::round(z * 2.0)));
                    if self.car_keys.contains(&key) {
                        continue;
                    }
                    let yaw = jsmath::atan2(-q.dx, -q.dz) + (if hs < 0.15 { std::f64::consts::PI } else { 0.0 });
                    if self.blocked(x, z, 2.6)
                        || (hf(net, x + 1.5, z) - hf(net, x - 1.5, z)).abs() > 0.25
                        || (hf(net, x, z + 1.5) - hf(net, x, z - 1.5)).abs() > 0.25
                    {
                        continue;
                    }
                    self.car_keys.insert(key.clone());
                    let y = hf(net, x, z);
                    self.cars.push(ParkedCar {
                        key,
                        x,
                        z,
                        y,
                        yaw,
                        kind: CIV[(hash2(jsmath::round(x), jsmath::round(z), 4437.0) * 4.0).floor() as usize],
                        paint: (hash2(jsmath::round(x), jsmath::round(z), 4439.0) * 6.0).floor(),
                    });
                }
                sd += 16.0;
            }
        }
    }
    /// `blocked(x, z, r)`: a building / tree / post within r (in the point's own cell).
    fn blocked(&self, x: f64, z: f64, r: f64) -> bool {
        let Some(a) = self.grid.get(&ck((x / CELL).floor(), (z / CELL).floor())) else { return false };
        for &id in a {
            match &self.objs[id] {
                Obs::Circle(o) => {
                    if jsmath::hypot2(o.x - x, o.z - z) < o.r + r {
                        return true;
                    }
                }
                Obs::Box(o) => {
                    let c = jsmath::cos(o.b.yaw);
                    let s = jsmath::sin(o.b.yaw);
                    let dx = x - o.b.x;
                    let dz = z - o.b.z;
                    let u = dx * c - dz * s;
                    let v = dx * s + dz * c;
                    if u.abs() < o.b.hw + r && v.abs() < o.b.hl + r {
                        return true;
                    }
                }
            }
        }
        false
    }
    fn ensure_wild(&mut self, hf: Hf, net: &mut Net, x: f64, z: f64, r: f64) {
        for si in net.settlements_near(x, z, r + 50.0) {
            let k = format!("s{}", net.settlements[si].id);
            if self.done.contains(&k) || net.settlements[si].zone {
                continue;
            }
            self.done.insert(k);
            let items = net.town_items(si).to_vec();
            for it in &items {
                self.add_item(hf, net, it);
            }
            self.kerbside(hf, net, si);
        }
        for fi in net.farms_in(x - r, z - r, x + r, z + r) {
            let k = format!("f{}", net.farms[fi].id);
            if self.done.contains(&k) {
                continue;
            }
            self.done.insert(k);
            let items = net.farm_items(fi).to_vec();
            for it in &items {
                self.add_item(hf, net, it);
            }
        }
    }
    /// `WO.near(x, z, r)`: the boxes and circles within reach (ground host style).
    pub fn near(&mut self, hf: Hf, net: &mut Net, x: f64, z: f64, r: f64) -> (Vec<WBox>, Vec<WCircle>) {
        self.ensure_zone(hf, net);
        if jsmath::hypot2(x - self.last_wild.0, z - self.last_wild.1) > 60.0 {
            self.last_wild = (x, z);
            self.ensure_wild(hf, net, x, z, 300.0);
        }
        let mut boxes = Vec::new();
        let mut circles = Vec::new();
        let mut seen = HashSet::new();
        let mut i = ((x - r) / CELL).floor();
        while i <= ((x + r) / CELL).floor() {
            let mut j = ((z - r) / CELL).floor();
            while j <= ((z + r) / CELL).floor() {
                if let Some(a) = self.grid.get(&ck(i, j)) {
                    for &id in a {
                        if !seen.insert(id) {
                            continue;
                        }
                        let o = &self.objs[id];
                        let (ox, oz) = o.xz();
                        if (ox - x).abs() > r + 16.0 || (oz - z).abs() > r + 16.0 {
                            continue;
                        }
                        match o {
                            Obs::Circle(c) => circles.push(c.clone()),
                            Obs::Box(b) => boxes.push(b.clone()),
                        }
                    }
                }
                j += 1.0;
            }
            i += 1.0;
        }
        (boxes, circles)
    }
    /// `WO.parkedCars(x, z, r)`: the drivable garden and kerbside cars within r (indexes the towns there first).
    pub fn parked_cars(&mut self, hf: Hf, net: &mut Net, x: f64, z: f64, r: f64) -> Vec<ParkedCar> {
        self.ensure_zone(hf, net);
        self.ensure_wild(hf, net, x, z, r);
        self.cars.iter().filter(|c| (c.x - x).abs() < r && (c.z - z).abs() < r).cloned().collect()
    }
}
