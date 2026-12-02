//! game/js/units/armor/armorworld.js: the trackfm environment on the real island world (the M60A3 / M113A2 in the
//! game): the terrain on a 2 m lattice (direct-mapped cache, `Float32Array` heights) with a Catmull-Rom bicubic, roads
//! and bridge decks, war ships' decks and the host's own platforms (the LCM-8), surfaces, water, obstacles (trees that
//! give way, village houses, island structures, the shafts, other crafts), the laser's raycast, and platform-relative
//! motion for a trackfm hull. Expression by expression.
//!
//! Shape: `createArmorWorld(o)` is an [`ArmorWorld`] (its caches, trees, platforms, houses); everything `o` hands it
//! as functions is an [`ArmorHost`]; `AW.env(self)` is an [`ArmorEnvState`] (the per-vehicle state: `nearShip`,
//! `nearPlat`, `nearBridge`, `src`) that becomes a trackfm env as an [`ArmorEnvView`] borrowing the world and the host.
//! Ships and platforms are ids; a host platform's id has [`PLAT_BIT`] set.

use super::armorenv::vnoise;
use super::trackfm::{Obstacle, TrackEnv, TrackSim, soil_of_name};
use crate::root::ground::GBox;
use crate::root::platform::{self, PlatHost, Rider, ShipFrame};
use ngc_core::jsmath;
use ngc_world::layout::{Item, P};
use std::collections::{HashMap, HashSet};

/// A host platform's id carries this bit (the war's ships do not).
pub const PLAT_BIT: u64 = 1 << 62;

/// Catmull-Rom weights for t in [0, 1): the 4 nodes at -1, 0, 1, 2.
fn crw(t: f64) -> [f64; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [0.5 * (-t3 + 2.0 * t2 - t), 0.5 * (3.0 * t3 - 5.0 * t2 + 2.0), 0.5 * (-3.0 * t3 + 4.0 * t2 + t), 0.5 * (t3 - t2)]
}

/// A war ship as armorworld.js reads it (`o.ships()`): `u.dims.L` (none = no dims), its pose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmShip {
    pub id: u64,
    pub l: Option<f64>,
    pub frame: ShipFrame,
}
/// `o.roadAt(x, z)`: `{ surface, bridge, y }`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmRoad {
    pub surface: &'static str,
    pub bridge: bool,
    pub y: f64,
}
/// An island structure (`o.structs()`), `key` = its identity (the JS keeps one obstacle object per structure).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmStruct {
    pub key: u64,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// NaN / 0 = undefined (`s.r || 4`, `s.h || 2`)
    pub r: f64,
    pub h: f64,
    pub dead: bool,
}
/// A tree as the host gives it (`o.trees[i]`: x, z, y, r = 0.9 x scale).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmTree {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
}

/// What `createArmorWorld(o)` is handed. Defaults = the piece is absent.
pub trait ArmorHost {
    /// `o.terrainH(x, z)` (required).
    fn terrain_h(&mut self, x: f64, z: f64) -> f64;
    /// `o.ships()`.
    fn ships(&mut self) -> Vec<ArmShip> {
        Vec::new()
    }
    /// `!!o.deckY`.
    fn has_deck_y(&self) -> bool {
        false
    }
    /// `o.deckY(x, z)`.
    fn deck_y(&mut self, _x: f64, _z: f64) -> f64 {
        -1e9
    }
    /// `!!o.shipAt`.
    fn has_ship_at(&self) -> bool {
        false
    }
    /// `o.shipAt(x, z)`.
    fn ship_at(&mut self, _x: f64, _z: f64) -> Option<u64> {
        None
    }
    /// `o.shipAlive ? o.shipAlive(u) : true`.
    fn ship_alive(&mut self, _id: u64) -> bool {
        true
    }
    /// A war ship's pose.
    fn ship_frame(&self, id: u64) -> ShipFrame;
    /// `!!o.roadAt`.
    fn has_road_at(&self) -> bool {
        false
    }
    /// `o.roadAt(x, z)`.
    fn road_at(&mut self, _x: f64, _z: f64) -> Option<ArmRoad> {
        None
    }
    /// `o.paved && o.paved(x, z)`.
    fn paved(&mut self, _x: f64, _z: f64) -> bool {
        false
    }
    /// `o.structs()` (none = no `o.structs`).
    fn structs(&mut self) -> Option<Vec<ArmStruct>> {
        None
    }
    /// `o.items()`: the zone's village items (read once, the first time the houses are needed).
    fn items(&mut self) -> Vec<Item> {
        Vec::new()
    }
    /// `o.bounds(self)` (none = no `o.bounds`): craft footprints; `id` = the craft's def id.
    fn bounds(&mut self, _skip: Option<u64>) -> Option<Vec<GBox>> {
        None
    }
    /// `!!o.hitTest`.
    fn has_hit_test(&self) -> bool {
        false
    }
    /// `o.hitTest(x, y, z)`.
    fn hit_test(&mut self, _x: f64, _y: f64, _z: f64) -> bool {
        false
    }
    /// `o.onFell(tree, dirX, dirZ, idx)` (`src` none) or `onFellStream(src, idx, dirX, dirZ)`.
    fn on_fell(&mut self, _src: Option<u64>, _idx: usize, _dir_x: f64, _dir_z: f64) {}
}

/// A host platform (`AW.addPlatform(P)`: the LCM-8): its pose, deck and dry hull in its own plan frame.
pub trait ArmPlatform {
    fn frame(&self) -> ShipFrame;
    /// `P.deck(lx, lz)` (above `P.p.y`; -1e9 = none)
    fn deck(&self, lx: f64, lz: f64) -> f64;
    /// `P.dry && P.dry(lx, lz)`
    fn dry(&self, _lx: f64, _lz: f64) -> bool {
        false
    }
    /// `P.gone`
    fn gone(&self) -> bool {
        false
    }
}

/// A tree obstacle (`{ kind: 'cyl', x, z, r, top, id, breakN, tree, idx, src, felled }`).
#[derive(Clone, Debug, PartialEq)]
pub struct TreeObs {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub top: f64,
    pub id: String,
    pub break_n: f64,
    pub idx: usize,
    pub src: Option<u64>,
    pub felled: bool,
}
impl TreeObs {
    fn obstacle(&self) -> Obstacle {
        Obstacle {
            cyl: true,
            x: self.x,
            z: self.z,
            r: self.r,
            hx: 0.0,
            hz: 0.0,
            yaw: 0.0,
            top: self.top,
            id: self.id.clone(),
            break_n: Some(self.break_n),
        }
    }
}
/// A village house box (`{ kind: 'box', x, z, hx, hz, yaw, top, id, house }`).
#[derive(Clone, Debug, PartialEq)]
pub struct HouseObs {
    pub x: f64,
    pub z: f64,
    pub hx: f64,
    pub hz: f64,
    pub yaw: f64,
    pub top: f64,
    pub id: String,
}

const C: f64 = 2.0;
const N: usize = 256;
const CELL: f64 = 8.0;
#[inline]
fn gk(i: f64, j: f64) -> i64 {
    (i * 100003.0 + j) as i64
}
fn in_box(x0: f64, z0: f64, yaw: f64, hx: f64, hz: f64, x: f64, z: f64) -> bool {
    let c = jsmath::cos(yaw);
    let s = jsmath::sin(yaw);
    let dx = x - x0;
    let dz = z - z0;
    (dx * c - dz * s).abs() < hx && (dx * s + dz * c).abs() < hz
}

/// `createArmorWorld(o)`.
pub struct ArmorWorld {
    pub sea: f64,
    pub rock: f64,
    /// `AW.stats`
    pub stat_nodes: u64,
    pub stat_road_q: u64,
    ki: Vec<i32>,
    kj: Vec<i32>,
    hv: Vec<f32>,
    rcache: HashMap<i64, Option<ArmRoad>>,
    /// `AW.platforms` (id without PLAT_BIT, platform)
    pub plats: Vec<(u64, Box<dyn ArmPlatform>)>,
    next_plat: u64,
    last_plat: Option<u64>,
    /// `AW.trees` then the streamed ones (`treeById`): index into this
    pub trees: Vec<TreeObs>,
    tgrid: HashMap<i64, Vec<usize>>,
    tree_by_id: HashMap<String, usize>,
    streamed: HashMap<u64, Vec<usize>>,
    hgrid: Option<HashMap<i64, Vec<usize>>>,
    pub houses: Vec<HouseObs>,
    s_obs: Vec<u64>,
    holes: Vec<Obstacle>,
    pads: Vec<[f64; 3]>,
}

impl ArmorWorld {
    /// `createArmorWorld({ ..., pads, holes, trees, seaLevel, rockAbove })`.
    pub fn new(
        pads: &[[f64; 3]],
        holes: &[[f64; 3]],
        trees: &[ArmTree],
        sea: Option<f64>,
        rock: Option<f64>,
    ) -> ArmorWorld {
        let mut aw = ArmorWorld {
            sea: sea.unwrap_or(0.0),
            rock: rock.unwrap_or(30.0),
            stat_nodes: 0,
            stat_road_q: 0,
            ki: vec![i32::MIN; N * N],
            kj: vec![0; N * N],
            hv: vec![0.0; N * N],
            rcache: HashMap::new(),
            plats: Vec::new(),
            next_plat: 0,
            last_plat: None,
            trees: Vec::new(),
            tgrid: HashMap::new(),
            tree_by_id: HashMap::new(),
            streamed: HashMap::new(),
            hgrid: None,
            houses: Vec::new(),
            s_obs: Vec::new(),
            holes: holes
                .iter()
                .enumerate()
                .map(|(i, h)| Obstacle {
                    cyl: true,
                    x: h[0],
                    z: h[1],
                    r: h[2] + 0.5,
                    hx: 0.0,
                    hz: 0.0,
                    yaw: 0.0,
                    top: 1e4,
                    id: format!("shaft{i}"),
                    break_n: None,
                })
                .collect(),
            pads: pads.to_vec(),
        };
        for (i, t) in trees.iter().enumerate() {
            let k = jsmath::max(0.5, t.r / 0.9);
            let o = TreeObs {
                x: t.x,
                z: t.z,
                r: 0.45 * k,
                top: t.y + 4.5 * k,
                id: format!("tree{i}"),
                break_n: 1.1e5 * k * k,
                idx: i,
                src: None,
                felled: false,
            };
            aw.push_tree(o);
        }
        aw
    }
    fn push_tree(&mut self, o: TreeObs) {
        let n = self.trees.len();
        self.tgrid.entry(gk((o.x / CELL).floor(), (o.z / CELL).floor())).or_default().push(n);
        self.tree_by_id.insert(o.id.clone(), n);
        self.trees.push(o);
    }

    // ------------------------------------------------------------ terrain: a 2 m lattice, direct-mapped, bicubic
    fn node(&mut self, h: &mut dyn ArmorHost, i: f64, j: f64) -> f64 {
        let ii = jsmath::to_int32(i);
        let jj = jsmath::to_int32(j);
        let k = (((ii & 255) << 8) | (jj & 255)) as usize;
        if self.ki[k] != ii || self.kj[k] != jj {
            self.ki[k] = ii;
            self.kj[k] = jj;
            self.hv[k] = h.terrain_h(i * C, j * C) as f32;
            self.stat_nodes += 1;
        }
        self.hv[k] as f64
    }
    /// `AW.terrain(x, z)`.
    pub fn terrain(&mut self, h: &mut dyn ArmorHost, x: f64, z: f64) -> f64 {
        let fx = x / C;
        let fz = z / C;
        let i = fx.floor();
        let j = fz.floor();
        let wu = crw(fx - i);
        let wv = crw(fz - j);
        let mut s = 0.0;
        for b in 0..4 {
            let jj = j + b as f64 - 1.0;
            s += wv[b]
                * (wu[0] * self.node(h, i - 1.0, jj)
                    + wu[1] * self.node(h, i, jj)
                    + wu[2] * self.node(h, i + 1.0, jj)
                    + wu[3] * self.node(h, i + 2.0, jj));
        }
        s
    }
    /// `AW.flush()`: the ground changed.
    pub fn flush(&mut self) {
        self.ki.fill(i32::MIN);
        self.rcache.clear();
    }
    /// `AW.roadCell(x, z)`: one roadAt per 2 m cell, cached.
    pub fn road_cell(&mut self, h: &mut dyn ArmorHost, x: f64, z: f64) -> Option<ArmRoad> {
        if !h.has_road_at() {
            return None;
        }
        let i = (x / 2.0).floor();
        let j = (z / 2.0).floor();
        let k = (i * 1000003.0 + j) as i64;
        if let Some(r) = self.rcache.get(&k) {
            return *r;
        }
        let q = h.road_at(i * 2.0 + 1.0, j * 2.0 + 1.0);
        self.stat_road_q += 1;
        if self.rcache.len() > 60000 {
            self.rcache.clear();
        }
        self.rcache.insert(k, q);
        q
    }

    // ------------------------------------------------------------ platforms
    /// `AW.addPlatform(P)`: its id (with [`PLAT_BIT`]).
    pub fn add_platform(&mut self, p: Box<dyn ArmPlatform>) -> u64 {
        let id = self.next_plat;
        self.next_plat += 1;
        self.plats.push((id, p));
        id | PLAT_BIT
    }
    /// `AW.removePlatform(P)`.
    pub fn remove_platform(&mut self, id: u64) {
        if let Some(i) = self.plats.iter().position(|p| p.0 | PLAT_BIT == id) {
            self.plats.remove(i);
        }
    }
    fn plat(&self, id: u64) -> Option<&dyn ArmPlatform> {
        self.plats.iter().find(|p| p.0 | PLAT_BIT == id).map(|p| p.1.as_ref())
    }
    /// `platDeck(x, z)`: the highest host platform deck under (x, z), or -1e9 (sets `lastPlat`).
    fn plat_deck(&mut self, x: f64, z: f64) -> f64 {
        let mut best = -1e9;
        self.last_plat = None;
        for (id, p) in &self.plats {
            let f = p.frame();
            if (x - f.p.x).abs() > 40.0 || (z - f.p.z).abs() > 40.0 {
                continue;
            }
            let [lx, lz] = platform::to_local(&f, x, z);
            let h = p.deck(lx, lz);
            if h > -1e8 && f.p.y + h > best {
                best = f.p.y + h;
                self.last_plat = Some(id | PLAT_BIT);
            }
        }
        best
    }
    fn plat_dry(&self, x: f64, z: f64) -> bool {
        for (_, p) in &self.plats {
            let f = p.frame();
            if (x - f.p.x).abs() > 40.0 || (z - f.p.z).abs() > 40.0 {
                continue;
            }
            let [lx, lz] = platform::to_local(&f, x, z);
            if p.dry(lx, lz) {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------ trees
    /// `AW.fell(id, dirX, dirZ)`: a pushed tree falls (once); the host lays it down. The tree's index, or none.
    pub fn fell(&mut self, h: &mut dyn ArmorHost, id: &str, dir_x: f64, dir_z: f64) -> Option<usize> {
        let &n = self.tree_by_id.get(id)?;
        let t = &mut self.trees[n];
        if t.felled {
            return None;
        }
        t.felled = true;
        h.on_fell(t.src, t.idx, dir_x, dir_z);
        Some(n)
    }
    /// `AW.addTrees(src, d)`: a streamed chunk's trunks (x y z scale per tree).
    pub fn add_trees(&mut self, src: u64, d: &[f64]) {
        if self.streamed.contains_key(&src) {
            self.remove_trees(src);
        }
        let mut list = Vec::new();
        let n = d.len() as f64 / 4.0;
        let mut i = 0usize;
        while (i as f64) < n {
            let (x, y, z) = (d[i * 4], d[i * 4 + 1], d[i * 4 + 2]);
            let k = jsmath::max(0.5, jsmath::min(1.8, d[i * 4 + 3] * 0.55));
            let o = TreeObs {
                x,
                z,
                r: 0.45 * k,
                top: y + 4.5 * d[i * 4 + 3] * 0.55,
                id: format!("st{src}:{i}"),
                break_n: 1.1e5 * k * k,
                idx: i,
                src: Some(src),
                felled: false,
            };
            list.push(self.trees.len());
            self.push_tree(o);
            i += 1;
        }
        self.streamed.insert(src, list);
    }
    /// `AW.removeTrees(src)`.
    pub fn remove_trees(&mut self, src: u64) {
        let Some(list) = self.streamed.remove(&src) else { return };
        let mut keys = Vec::new();
        for &n in &list {
            let t = &self.trees[n];
            keys.push(gk((t.x / CELL).floor(), (t.z / CELL).floor()));
            self.tree_by_id.remove(&t.id);
        }
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            let Some(a) = self.tgrid.get(&key) else { continue };
            let b: Vec<usize> = a.iter().copied().filter(|&n| self.trees[n].src != Some(src)).collect();
            if !b.is_empty() {
                self.tgrid.insert(key, b);
            } else {
                self.tgrid.remove(&key);
            }
        }
    }

    // ------------------------------------------------------------ village houses (grid-indexed once)
    fn house_grid(&mut self, h: &mut dyn ArmorHost) {
        if self.hgrid.is_some() {
            return;
        }
        let mut g: HashMap<i64, Vec<usize>> = HashMap::new();
        const SKIP: [&str; 10] =
            ["field", "jetty", "quay", "laundry", "pots", "lamp", "sign", "bench", "memorial", "shelter"];
        for it in h.items() {
            let truthy = |k: &str| match it.get(k) {
                Some(P::N(v)) => *v != 0.0 && !v.is_nan(),
                Some(P::S(s)) => !s.is_empty(),
                Some(P::B(b)) => *b,
                None => false,
            };
            if SKIP.contains(&it.t) || truthy("ground") || !(it.num("w") >= 2.0) || !(it.num("d") >= 2.0) {
                continue;
            }
            let y = if it.get("y").is_some() { it.num("y") } else { h.terrain_h(it.x, it.z) };
            let or = |v: f64, d: f64| if v == 0.0 || v.is_nan() { d } else { v };
            let b = HouseObs {
                x: it.x,
                z: it.z,
                hx: it.num("w") / 2.0,
                hz: it.num("d") / 2.0,
                yaw: or(it.num("yaw"), 0.0),
                top: y + or(it.num("h"), 6.0),
                id: format!("house{}", g.len()),
            };
            let r = jsmath::hypot2(b.hx, b.hz);
            let n = self.houses.len();
            let (bx, bz) = (b.x, b.z);
            self.houses.push(b);
            let mut i = ((bx - r) / CELL).floor();
            while i <= ((bx + r) / CELL).floor() {
                let mut j = ((bz - r) / CELL).floor();
                while j <= ((bz + r) / CELL).floor() {
                    g.entry(gk(i, j)).or_default().push(n);
                    j += 1.0;
                }
                i += 1.0;
            }
        }
        self.hgrid = Some(g);
    }
    /// armorcraft.js's gunnery `solid(x, y, z)`: inside one of the village houses of `AW.houses()` (grid cell
    /// `floor(x / 8) * 100003 + floor(z / 8)`).
    pub fn house_solid(&mut self, h: &mut dyn ArmorHost, x: f64, y: f64, z: f64) -> bool {
        self.house_grid(h);
        let hg = self.hgrid.as_ref().unwrap();
        if let Some(hb) = hg.get(&gk((x / 8.0).floor(), (z / 8.0).floor())) {
            for &n in hb {
                let b = &self.houses[n];
                let c = jsmath::cos(b.yaw);
                let s = jsmath::sin(b.yaw);
                let dx = x - b.x;
                let dz = z - b.z;
                if y < b.top && (dx * c - dz * s).abs() < b.hx && (dx * s + dz * c).abs() < b.hz {
                    return true;
                }
            }
        }
        false
    }
    fn house_obstacle(&self, n: usize) -> Obstacle {
        let b = &self.houses[n];
        Obstacle {
            cyl: false,
            x: b.x,
            z: b.z,
            r: 0.0,
            hx: b.hx,
            hz: b.hz,
            yaw: b.yaw,
            top: b.top,
            id: b.id.clone(),
            break_n: None,
        }
    }

    // ------------------------------------------------------------ platform-relative motion for a trackfm sim
    /// `AW.carry(fm, st)`: before `V.step`, the deck's motion since the last settle moves the hull exactly.
    pub fn carry(&mut self, h: &mut dyn ArmorHost, fm: &mut TrackSim, st: &mut Rider) -> Option<platform::Carried> {
        let o = fm.origin();
        st.x = o[0];
        st.y = o[1];
        st.z = o[2];
        platform::carry(&mut AwPlat { aw: self, h }, st);
        let c = st.carried?;
        if c.dyaw != 0.0 && !c.dyaw.is_nan() {
            yaw_about(fm, c.dyaw, &o);
        }
        fm.pos[0] += c.dx;
        fm.pos[1] += c.dy;
        fm.pos[2] += c.dz;
        refresh_r(fm);
        Some(c)
    }
    /// `AW.settle(fm, st)`: after the step, re-attach to the deck below.
    pub fn settle(&mut self, h: &mut dyn ArmorHost, fm: &TrackSim, st: &mut Rider) -> Option<u64> {
        let o = fm.origin();
        st.x = o[0];
        st.y = o[1];
        st.z = o[2];
        let on_ground = fm.load[0] + fm.load[1] > 0.15 * fm.mass * 9.81;
        platform::settle(&mut AwPlat { aw: self, h }, st, on_ground);
        st.plat
    }
}

/// `createPlatforms` as armorworld.js builds it: decks = the war's and the host platforms', ships = the platform
/// whose deck is the higher one, else the war's.
struct AwPlat<'a> {
    aw: &'a mut ArmorWorld,
    h: &'a mut dyn ArmorHost,
}
impl PlatHost for AwPlat<'_> {
    fn plat_deck_y(&mut self, x: f64, z: f64, _y: f64) -> f64 {
        let d = if self.h.has_deck_y() { self.h.deck_y(x, z) } else { -1e9 };
        jsmath::max(d, self.aw.plat_deck(x, z))
    }
    fn plat_ship_at(&mut self, x: f64, z: f64) -> Option<u64> {
        let d = self.aw.plat_deck(x, z);
        if let Some(lp) = self.aw.last_plat {
            if d >= (if self.h.has_deck_y() { self.h.deck_y(x, z) } else { -1e9 }) {
                return Some(lp);
            }
        }
        if self.h.has_ship_at() { self.h.ship_at(x, z) } else { None }
    }
    fn plat_alive(&mut self, id: u64) -> bool {
        if id & PLAT_BIT != 0 {
            return match self.aw.plat(id) {
                Some(p) => !p.gone(),
                None => self.h.ship_alive(id),
            };
        }
        self.h.ship_alive(id)
    }
    fn plat_frame(&self, id: u64) -> ShipFrame {
        if id & PLAT_BIT != 0 {
            if let Some(p) = self.aw.plat(id) {
                return p.frame();
            }
        }
        self.h.ship_frame(id)
    }
}

/// `yawAbout(fm, a, c)`: rotate a trackfm hull by a about the world vertical through c.
pub fn yaw_about(fm: &mut TrackSim, a: f64, c: &[f64; 3]) {
    let ca = jsmath::cos(a);
    let sa = jsmath::sin(a);
    let rx = fm.pos[0] - c[0];
    let rz = fm.pos[2] - c[2];
    fm.pos[0] = c[0] + rx * ca + rz * sa;
    fm.pos[2] = c[2] - rx * sa + rz * ca;
    let vx = fm.vel[0];
    let vz = fm.vel[2];
    fm.vel[0] = vx * ca + vz * sa;
    fm.vel[2] = -vx * sa + vz * ca;
    let q = &mut fm.q;
    let cw = jsmath::cos(a / 2.0);
    let sy = jsmath::sin(a / 2.0);
    let (bx, by, bz, bw) = (q.x, q.y, q.z, q.w);
    q.w = cw * bw - sy * by;
    q.x = cw * bx + sy * bz;
    q.y = cw * by + sy * bw;
    q.z = cw * bz - sy * bx;
    let l = jsmath::hypot4(q.x, q.y, q.z, q.w);
    q.x /= l;
    q.y /= l;
    q.z /= l;
    q.w /= l;
}
/// `refreshR(fm)`: fm.R from fm.q.
pub fn refresh_r(fm: &mut TrackSim) {
    let (x, y, z, w) = (fm.q.x, fm.q.y, fm.q.z, fm.q.w);
    let m = &mut fm.r;
    let x2 = x + x;
    let y2 = y + y;
    let z2 = z + z;
    let xx = x * x2;
    let xy = x * y2;
    let xz = x * z2;
    let yy = y * y2;
    let yz = y * z2;
    let zz = z * z2;
    let wx = w * x2;
    let wy = w * y2;
    let wz = w * z2;
    m[0] = 1.0 - (yy + zz);
    m[1] = xy - wz;
    m[2] = xz + wy;
    m[3] = xy + wz;
    m[4] = 1.0 - (xx + zz);
    m[5] = yz - wx;
    m[6] = xz - wy;
    m[7] = yz + wx;
    m[8] = 1.0 - (xx + yy);
}

/// Where the last height query found its ground (`src`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Src {
    #[default]
    Ground,
    Bridge,
    Deck,
    Plat,
}

/// `AW.env(self)`: one vehicle's environment state.
#[derive(Clone, Debug, Default)]
pub struct ArmorEnvState {
    /// `E.self`: the craft (its own footprint is skipped)
    pub self_id: Option<u64>,
    pub near_ship: bool,
    pub near_plat: bool,
    pub near_bridge: bool,
    pub src: Src,
}
impl ArmorEnvState {
    pub fn new(self_id: Option<u64>) -> ArmorEnvState {
        ArmorEnvState { self_id, ..Default::default() }
    }
}

/// The trackfm env of one vehicle: its state, the world and the host.
pub struct ArmorEnvView<'a> {
    pub aw: &'a mut ArmorWorld,
    pub h: &'a mut dyn ArmorHost,
    pub e: &'a mut ArmorEnvState,
}

impl ArmorEnvView<'_> {
    /// `E.prep(x, z)`: once a frame before V.step, which decks, platforms and bridges are close enough to matter.
    pub fn prep(&mut self, x: f64, z: f64) {
        self.e.near_ship = false;
        self.e.near_plat = false;
        self.e.near_bridge = false;
        for u in self.h.ships() {
            if let Some(l) = u.l {
                if (x - u.frame.p.x).abs() < l / 2.0 + 30.0 && (z - u.frame.p.z).abs() < l / 2.0 + 30.0 {
                    self.e.near_ship = true;
                    break;
                }
            }
        }
        for (_, p) in &self.aw.plats {
            let f = p.frame();
            if (x - f.p.x).abs() < 45.0 && (z - f.p.z).abs() < 45.0 {
                self.e.near_plat = true;
                break;
            }
        }
        if self.h.has_road_at() {
            let mut a = -1.0;
            while a <= 1.0 && !self.e.near_bridge {
                let mut b = -1.0;
                while b <= 1.0 {
                    if let Some(r) = self.aw.road_cell(self.h, x + a * 8.0, z + b * 8.0) {
                        if r.bridge {
                            self.e.near_bridge = true;
                            break;
                        }
                    }
                    b += 1.0;
                }
                a += 1.0;
            }
        }
    }
    /// `E.height(x, z)`.
    pub fn height_at(&mut self, x: f64, z: f64) -> f64 {
        let mut h = self.aw.terrain(self.h, x, z);
        self.e.src = Src::Ground;
        if self.e.near_bridge {
            if let Some(r) = self.h.road_at(x, z) {
                if r.bridge && r.y > h {
                    h = r.y;
                    self.e.src = Src::Bridge;
                }
            }
        }
        if self.e.near_ship {
            let d = self.h.deck_y(x, z);
            if d > -1e8 && d >= jsmath::max(h, self.aw.sea) - 0.05 {
                h = d;
                self.e.src = Src::Deck;
            }
        }
        if self.e.near_plat {
            let d = self.aw.plat_deck(x, z);
            if d > -1e8 && d >= jsmath::max(h, self.aw.sea - 3.0) {
                h = d;
                self.e.src = Src::Plat;
            }
        }
        h
    }
    /// `E.surface(x, z)`: the soil's name.
    pub fn surface_name(&mut self, x: f64, z: f64) -> &'static str {
        let h = self.height_at(x, z);
        if self.e.src != Src::Ground {
            return "paved";
        }
        if self.h.paved(x, z) {
            return "paved";
        }
        for p in &self.aw.pads {
            if (x - p[0]).abs() < p[2] && (z - p[1]).abs() < p[2] && jsmath::hypot2(x - p[0], z - p[1]) < p[2] {
                return "paved";
            }
        }
        if let Some(r) = self.aw.road_cell(self.h, x, z) {
            return if r.surface == "tarmac" { "paved" } else { "dirt" };
        }
        if h < 2.2 {
            return "sand";
        }
        let e = 1.0;
        let sl = jsmath::hypot2(
            self.aw.terrain(self.h, x + e, z) - self.aw.terrain(self.h, x - e, z),
            self.aw.terrain(self.h, x, z + e) - self.aw.terrain(self.h, x, z - e),
        ) / (2.0 * e);
        if sl > 0.75 || h > self.aw.rock {
            return "rock";
        }
        let n = vnoise(x * 0.045, z * 0.045);
        if h < 6.0 && n > 0.74 {
            return "mud";
        }
        if n > 0.42 { "grass" } else { "dirt" }
    }
    /// `E.water(x, z)`.
    pub fn water_at(&mut self, x: f64, z: f64) -> f64 {
        let h = self.height_at(x, z);
        if self.e.src != Src::Ground {
            return f64::NEG_INFINITY;
        }
        if self.e.near_plat && self.aw.plat_dry(x, z) {
            return f64::NEG_INFINITY;
        }
        if h < self.aw.sea { self.aw.sea } else { f64::NEG_INFINITY }
    }
    /// `E.obstacles(x, z, r)`.
    pub fn obstacles_at(&mut self, x: f64, z: f64, r: f64) -> Vec<Obstacle> {
        let mut obs = Vec::new();
        let mut seen = HashSet::new();
        let mut nb = 0usize;
        let i0 = ((x - r - 2.0) / CELL).floor();
        let i1 = ((x + r + 2.0) / CELL).floor();
        let j0 = ((z - r - 2.0) / CELL).floor();
        let j1 = ((z + r + 2.0) / CELL).floor();
        self.aw.house_grid(self.h);
        let aw = &*self.aw;
        let hg = aw.hgrid.as_ref().unwrap();
        let mut i = i0;
        while i <= i1 {
            let mut j = j0;
            while j <= j1 {
                let k = gk(i, j);
                if let Some(a) = aw.tgrid.get(&k) {
                    for &n in a {
                        let t = &aw.trees[n];
                        if !t.felled && (t.x - x).abs() < r + 1.0 && (t.z - z).abs() < r + 1.0 {
                            obs.push(t.obstacle());
                        }
                    }
                }
                if let Some(hb) = hg.get(&k) {
                    for &n in hb {
                        if seen.insert(n) {
                            obs.push(aw.house_obstacle(n));
                        }
                    }
                }
                j += 1.0;
            }
            i += 1.0;
        }
        if let Some(structs) = self.h.structs() {
            for s in structs {
                if s.dead || (s.x - x).abs() > r + 12.0 || (s.z - z).abs() > r + 12.0 {
                    continue;
                }
                let n = match self.aw.s_obs.iter().position(|&k| k == s.key) {
                    Some(n) => n,
                    None => {
                        self.aw.s_obs.push(s.key);
                        self.aw.s_obs.len() - 1
                    }
                };
                let or = |v: f64, d: f64| if v == 0.0 || v.is_nan() { d } else { v };
                obs.push(Obstacle {
                    cyl: true,
                    x: s.x,
                    z: s.z,
                    r: if s.kind == "aa" { 2.2 } else { or(s.r, 4.0) * 0.8 },
                    hx: 0.0,
                    hz: 0.0,
                    yaw: 0.0,
                    top: s.y + jsmath::max(2.5, or(s.h, 2.0) * 2.0),
                    id: format!("struct{n}"),
                    break_n: None,
                });
            }
        }
        for h in &self.aw.holes {
            if (h.x - x).abs() < r + h.r && (h.z - z).abs() < r + h.r {
                obs.push(h.clone());
            }
        }
        if let Some(bounds) = self.h.bounds(self.e.self_id) {
            for b in bounds {
                if (b.x - x).abs() > r + b.hl + b.hw || (b.z - z).abs() > r + b.hl + b.hw {
                    continue;
                }
                nb += 1;
                obs.push(Obstacle {
                    cyl: false,
                    x: b.x,
                    z: b.z,
                    r: 0.0,
                    hx: b.hw,
                    hz: b.hl,
                    yaw: b.yaw,
                    top: b.y1,
                    id: format!("craft:{}", b.id.unwrap_or(nb as u64)),
                    break_n: None,
                });
            }
        }
        obs
    }
    /// `E.raycast(p, d, max = 5000, terrainOnly = false)`: distance to the first thing along the ray, or none.
    pub fn raycast_full(&mut self, p: &[f64; 3], d: &[f64; 3], max: f64, terrain_only: bool) -> Option<f64> {
        let mut s = 0.0;
        let mut step = 0.75;
        let prev_above = true;
        self.aw.house_grid(self.h);
        while s < max {
            s += step;
            step = jsmath::min(6.0, step * 1.04);
            let x = p[0] + d[0] * s;
            let y = p[1] + d[1] * s;
            let z = p[2] + d[2] * s;
            let g = if s < 120.0 {
                self.height_at(x, z)
            } else {
                let h0 = self.h.terrain_h(x, z);
                jsmath::max(h0, if self.h.has_deck_y() { self.h.deck_y(x, z) } else { -1e9 })
            };
            if y < jsmath::max(g, self.aw.sea) && prev_above {
                return Some(s);
            }
            if terrain_only {
                continue;
            }
            if self.h.has_hit_test() && self.h.hit_test(x, y, z) {
                return Some(s);
            }
            let hg = self.aw.hgrid.as_ref().unwrap();
            if let Some(hb) = hg.get(&gk((x / CELL).floor(), (z / CELL).floor())) {
                for &n in hb {
                    let b = &self.aw.houses[n];
                    if y < b.top && in_box(b.x, b.z, b.yaw, b.hx, b.hz, x, z) {
                        return Some(s);
                    }
                }
            }
            if let Some(bounds) = self.h.bounds(self.e.self_id) {
                for b in bounds {
                    if y > b.y0
                        && y < b.y1
                        && (x - b.x).abs() < b.hl + b.hw
                        && in_box(b.x, b.z, b.yaw, b.hw, b.hl, x, z)
                    {
                        return Some(s);
                    }
                }
            }
        }
        None
    }
}

impl TrackEnv for ArmorEnvView<'_> {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        self.height_at(x, z)
    }
    fn surface(&mut self, x: f64, z: f64) -> usize {
        soil_of_name(self.surface_name(x, z))
    }
    fn has_water(&self) -> bool {
        true
    }
    fn water(&mut self, x: f64, z: f64) -> Option<f64> {
        Some(self.water_at(x, z))
    }
    fn has_obstacles(&self) -> bool {
        true
    }
    fn obstacles(&mut self, x: f64, z: f64, r: f64) -> Vec<Obstacle> {
        self.obstacles_at(x, z, r)
    }
    fn has_raycast(&self) -> bool {
        true
    }
    fn raycast(&mut self, o: &[f64; 3], d: &[f64; 3], max: f64) -> Option<f64> {
        self.raycast_full(o, d, max, false)
    }
}
