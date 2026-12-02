//! The pure parts of `game/js/world/chunkgen.js` (what a 400 m chunk of the wild lands holds: `chunkContent`,
//! `CHUNK`, `BUILDINGS`, `bldKey`), of `world/townkit.js` (`bldDims`, the building box the damage model and the ruins
//! use) and of `world/parked.js` (which garden cars are drivable). The geometry (`buildGeo`, every model recipe) is
//! renderer work.

use ngc_core::jsmath::{max, round};
use ngc_core::rng::hash2;

use crate::forest::forest_tile;
use crate::layout::{Item, P, mast_of};
use crate::net::{BKT, CELL, FARM_CELL, Net, ckey};
use crate::rooms::plan_key;
use crate::sites::BOUND;

pub const CHUNK: f64 = 400.0;

/// `BUILDINGS`: what a building is in the damage model.
pub const BUILDINGS: [&str; 13] = [
    "house", "cottage", "terrace", "church", "petrol", "barn", "boatshed", "school", "chapel", "vhall", "parlour",
    "office", "garage",
];
pub fn is_building(t: &str) -> bool {
    BUILDINGS.contains(&t)
}

/// `bldKey(it)`: type:seed:x10:z10 (rooms.js planOf's key).
pub fn bld_key(it: &Item) -> String {
    plan_key(it)
}

/// `bldDims(it)`: the building's box: footprint, eaves height, roof rise, depth offset.
#[derive(Clone, Copy, Debug)]
pub struct Dims {
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub rh: f64,
    pub dz: f64,
}

pub fn bld_dims(it: &Item) -> Dims {
    let (w, d) = (it.num("w"), it.num("d"));
    let dm = |w: f64, d: f64, h: f64, rh: f64| Dims { w, d, h, rh, dz: 0.0 };
    match it.t {
        "house" => dm(w, d, it.num("floors") * 2.8, d * 0.48),
        "cottage" => dm(w, d, 2.6, d * 0.72),
        "terrace" => dm(w, d, it.num("floors") * 3.0, d * 0.42),
        "church" => dm(28.0, 9.0, 7.0, 5.0),
        "school" => Dims { dz: -d / 2.0 + 4.0, ..dm(w, 8.0, 4.2, 5.0) },
        "chapel" => Dims { dz: -1.0, ..dm(w, d - 2.0, 6.2, 3.5) },
        "vhall" => dm(w, d, 3.6, d * 0.4),
        "barn" => dm(
            w,
            d,
            {
                let h = it.num("h");
                if h.is_nan() || h == 0.0 { 5.5 } else { h }
            },
            d * 0.32,
        ),
        "parlour" => dm(w, d, 3.0, 1.1),
        "boatshed" => dm(6.0, 10.0, 3.6, 1.6),
        "petrol" => Dims { dz: -3.5, ..dm(7.0, 5.0, 3.0, 0.5) },
        "office" => dm(3.6, 3.0, 2.6, 0.9),
        "garage" => dm(3.2, 5.5, 2.5, 0.2),
        _ => {
            let o = |v: f64| if v.is_nan() || v == 0.0 { 6.0 } else { v };
            dm(o(w), o(d), 3.0, 1.5)
        }
    }
}

/// `isDrivableCar(it)` (world/parked.js): a garden car that is a real drivable car (by a position hash).
pub fn is_drivable_car(it: &Item) -> bool {
    it.t == "car" && hash2(round(it.x * 2.0), round(it.z * 2.0), 4417.0) < 0.5
}

/// What a chunk holds (`chunkContent`): its items, the road segments starting in it (road -> segment indices, in
/// first-seen order), its discs (segment ids), its box, its trees.
#[derive(Clone, Debug)]
pub struct Content {
    pub items: Vec<Item>,
    pub roads: Vec<(usize, Vec<usize>)>,
    pub discs: Vec<usize>,
    pub x0: f64,
    pub z0: f64,
    pub x1: f64,
    pub z1: f64,
    pub forest: Vec<f64>,
}

/// `chunkContent(ci, cj, hf)`: generates what can reach the chunk (cells, towns, farms) in the JS order.
pub fn chunk_content(net: &mut Net, ci: i64, cj: i64, hf: &mut dyn FnMut(&mut Net, f64, f64) -> f64) -> Content {
    let x0 = ci as f64 * CHUNK;
    let z0 = cj as f64 * CHUNK;
    let x1 = x0 + CHUNK;
    let z1 = z0 + CHUNK;
    let in_c = |x: f64, z: f64| x >= x0 && x < x1 && z >= z0 && z < z1;
    // a chunk inside the control zone: its roads, villages and site dressing are built at start; only its woods here
    if max((x0 + CHUNK / 2.0).abs(), (z0 + CHUNK / 2.0).abs()) < BOUND + 300.0 - CHUNK * 0.5 {
        let forest = forest_tile(net, x0, z0, CHUNK, hf);
        return Content { items: Vec::new(), roads: Vec::new(), discs: Vec::new(), x0, z0, x1, z1, forest };
    }
    for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
        net.cell_ready((x / CELL).floor() as i64, (z / CELL).floor() as i64);
    }
    let mut items = Vec::new();
    let c0 = (x0 / CELL).floor() as i64 - 1;
    let c1 = (x1 / CELL).floor() as i64 + 1;
    let d0 = (z0 / CELL).floor() as i64 - 1;
    let d1 = (z1 / CELL).floor() as i64 + 1;
    for j in d0..=d1 {
        for i in c0..=c1 {
            if let Some(s) = net.settlement_of(i, j) {
                let st = &net.settlements[s];
                if st.x > x0 - 500.0 && st.x < x1 + 500.0 && st.z > z0 - 500.0 && st.z < z1 + 500.0 {
                    for it in net.town_items(s) {
                        if in_c(it.x, it.z) {
                            items.push(it.clone());
                        }
                    }
                }
            }
            if let Some(mut m) = mast_of(i, j)
                && in_c(m.x, m.z)
            {
                let y = hf(net, m.x, m.z);
                m.set("y", P::N(y));
                m.set("drop", P::N(0.5));
                items.push(m);
            }
        }
    }
    for j in (z0 / FARM_CELL).floor() as i64 - 1..=(z1 / FARM_CELL).floor() as i64 + 1 {
        for i in (x0 / FARM_CELL).floor() as i64 - 1..=(x1 / FARM_CELL).floor() as i64 + 1 {
            if let Some(f) = net.farm_of(i, j) {
                for it in net.farm_items(f) {
                    if in_c(it.x, it.z) {
                        items.push(it.clone());
                    }
                }
            }
        }
    }
    // roads with a sample in the chunk (by bucket), and the discs
    let mut roads: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut discs = Vec::new();
    for bj in (z0 / BKT).floor() as i64..(z1 / BKT).ceil() as i64 {
        for bi in (x0 / BKT).floor() as i64..(x1 / BKT).ceil() as i64 {
            let Some(a) = net.buckets.get(ckey(bi, bj)) else { continue };
            for &sid in a {
                let s = &net.segs[sid];
                if s.disc.is_some() {
                    if in_c(s.ax, s.az) && !discs.contains(&sid) {
                        discs.push(sid);
                    }
                    continue;
                }
                if in_c(s.ax, s.az) {
                    let r = s.road.unwrap();
                    match roads.iter_mut().find(|e| e.0 == r) {
                        Some(e) => {
                            if !e.1.contains(&s.i) {
                                e.1.push(s.i);
                            }
                        }
                        None => roads.push((r, vec![s.i])),
                    }
                }
            }
        }
    }
    let forest = forest_tile(net, x0, z0, CHUNK, hf);
    Content { items, roads, discs, x0, z0, x1, z1, forest }
}
