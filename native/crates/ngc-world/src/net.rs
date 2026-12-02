//! The lived-in world's skeleton: a port of `game/js/world/net.js` (settlements, the road network, farms and their
//! fields, the control zone's villages and link roads, road beds and building platforms) and so of `islandH`.
//!
//! Pure maths, seeded by position, generated lazily cell by cell and cached in a [`Net`] (the JS keeps the same state
//! per thread in module variables). The order in which cells are generated can change results: which roads a farm's
//! track can join, the bucket order of segments (ties in `nearestSeg`), the summation order of building platforms in
//! `bedPads`. The JS accepts that (worldbench: two processes generating in opposite orders agree to 2e-3 m); the port
//! keeps the same state and the same order, so the same sequence of queries gives the same bits.
//!
//! Float32Array stores (road polylines, the routing corridor's heights, arc lengths) are `f32` here too.

use std::collections::{HashMap, HashSet};

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin, to_int32};
use ngc_core::rng::{Mulberry32, hash2};

use crate::airbase::{airbase, raw_h};
use crate::jsutil::{at_or_nan, v8_sort};
use crate::layout::Item;
use crate::noise::forest_at;
use crate::sites::{BOUND, ISLANDS, Site};
use crate::sm;

pub const CELL: f64 = 1600.0;
pub const FARM_CELL: f64 = 420.0;
pub const BKT: f64 = 64.0;
/// Shoulder blend (max) and the flat strip past the paved edge.
const SH_MAX: f64 = 45.0;
const FLAT: f64 = 1.6;

/// A road type: half width (m), max grade, surface (`ROAD`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoadType {
    Tarmac,
    Lane,
    Street,
    Dirt,
}

impl RoadType {
    pub fn hw(self) -> f64 {
        match self {
            RoadType::Tarmac => 3.3,
            RoadType::Lane => 2.6,
            RoadType::Street => 2.9,
            RoadType::Dirt => 1.8,
        }
    }
    pub fn g(self) -> f64 {
        match self {
            RoadType::Tarmac => 0.085,
            RoadType::Lane => 0.10,
            RoadType::Street => 0.12,
            RoadType::Dirt => 0.14,
        }
    }
    pub fn surface(self) -> &'static str {
        match self {
            RoadType::Dirt => "dirt",
            _ => "tarmac",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            RoadType::Tarmac => "tarmac",
            RoadType::Lane => "lane",
            RoadType::Street => "street",
            RoadType::Dirt => "dirt",
        }
    }
}

/// What a road is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoadKind {
    Link,
    Street,
    Track,
    Zone,
}

impl RoadKind {
    pub fn name(self) -> &'static str {
        match self {
            RoadKind::Link => "link",
            RoadKind::Street => "street",
            RoadKind::Track => "track",
            RoadKind::Zone => "zone",
        }
    }
}

/// A side road or track joining a road at arc length `s`.
#[derive(Clone, Copy, Debug)]
pub struct Junction {
    pub s: f64,
    pub road: usize,
    pub end: u8,
}

/// A road: a polyline every few metres with its height profile and bridge flags (`Float32Array` / `Uint8Array`).
#[derive(Clone, Debug)]
pub struct Road {
    pub id: usize,
    pub xs: Vec<f32>,
    pub zs: Vec<f32>,
    pub ys: Vec<f32>,
    pub br: Vec<u8>,
    pub typ: RoadType,
    pub hw: f64,
    pub surface: &'static str,
    pub kind: RoadKind,
    pub a: Option<String>,
    pub b: Option<String>,
    pub key: Option<String>,
    pub town: Option<String>,
    pub farm: Option<String>,
    /// Segment ids (into [`Net::segs`]).
    pub segs: Vec<usize>,
    /// Arc length at each point (`Float32Array`).
    pub s: Vec<f32>,
    pub len: f64,
    pub junctions: Vec<Junction>,
}

/// A segment of a road, or a flat disc (town square, quay, farmyard) in the same index.
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub road: Option<usize>,
    pub i: usize,
    pub ax: f64,
    pub az: f64,
    pub ay: f64,
    pub bx: f64,
    pub bz: f64,
    pub by: f64,
    pub hw: f64,
    pub br: u8,
    /// `Some(kind)` for a disc: "plaza", "quay", "yard".
    pub disc: Option<&'static str>,
}

/// A building platform: an oriented rectangle flattened to y, blended out over its shoulder.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub c: f64,
    pub s: f64,
    pub hu: f64,
    pub hv: f64,
    pub sh: f64,
}

/// A crop field round a farm.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub x: f64,
    pub z: f64,
    pub w: f64,
    pub d: f64,
    pub yaw: f64,
    pub crop: &'static str,
    pub seed: i32,
}

/// What a clearing is (the forest keeps off it).
#[derive(Clone, Copy, Debug)]
pub enum ClearKind {
    Town,
    Field(Field),
    Yard,
    Plain,
}

#[derive(Clone, Copy, Debug)]
pub struct Clear {
    pub kind: ClearKind,
    pub cx: f64,
    pub cz: f64,
    pub r: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Hamlet,
    Village,
    Town,
}

impl Size {
    pub fn name(self) -> &'static str {
        match self {
            Size::Hamlet => "hamlet",
            Size::Village => "village",
            Size::Town => "town",
        }
    }
}

/// A harbour quay at the end of a lane.
#[derive(Clone, Copy, Debug)]
pub struct Quay {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub a: f64,
    pub road: usize,
}

/// A town's streets (`s.layout`).
#[derive(Clone, Debug, Default)]
pub struct TownLayout {
    pub streets: Vec<usize>,
    pub plaza: Option<(f64, f64, f64, f64)>,
    pub quay: Option<Quay>,
}

/// A settlement: a wild hamlet / village / town, or a control-zone village (`zone`).
#[derive(Clone, Debug)]
pub struct Settlement {
    pub id: String,
    pub ci: i64,
    pub cj: i64,
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub size: Size,
    pub r: f64,
    /// The sea within reach: (angle, distance).
    pub coast: Option<(f64, f64)>,
    pub seed: i32,
    pub zone: bool,
    /// The zone site (zone villages).
    pub site: Option<usize>,
    pub layout: Option<TownLayout>,
}

/// A farm with its yard, track and fields.
#[derive(Clone, Debug)]
pub struct Farm {
    pub id: String,
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub yaw: f64,
    pub seed: i32,
    pub fields: Vec<Field>,
    pub style: &'static str,
    pub track: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub roads: Vec<(usize, u8)>,
}

/// One control-zone site's village, quay and roads (`S.zoneSites`).
#[derive(Clone, Debug)]
pub struct ZoneSite {
    pub i: usize,
    pub village: Option<usize>,
    pub quay: Option<Quay>,
    pub roads: Vec<usize>,
    /// The HQ / production building slots the lots keep clear of.
    pub slots: [(f64, f64); 2],
}

/// A 64 m bucket index: the map, plus its keys in insertion order (`Map` iteration order, `bedBuckets`).
#[derive(Clone, Debug, Default)]
pub struct Buckets {
    pub map: HashMap<i64, Vec<usize>>,
    pub order: Vec<i64>,
}

impl Buckets {
    fn add(&mut self, x0: f64, z0: f64, x1: f64, z1: f64, item: usize) {
        let i0 = (x0 / BKT).floor() as i64;
        let i1 = (x1 / BKT).floor() as i64;
        let j0 = (z0 / BKT).floor() as i64;
        let j1 = (z1 / BKT).floor() as i64;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = ckey(i, j);
                self.map
                    .entry(k)
                    .or_insert_with(|| {
                        self.order.push(k);
                        Vec::new()
                    })
                    .push(item);
            }
        }
    }
    #[inline]
    pub fn get(&self, k: i64) -> Option<&Vec<usize>> {
        self.map.get(&k)
    }
}

#[inline]
fn cheb(x: f64, z: f64) -> f64 {
    max(x.abs(), z.abs())
}
#[inline]
pub fn ckey(i: i64, j: i64) -> i64 {
    (i + 32768) * 65536 + (j + 32768)
}
#[inline]
fn bkey(x: f64, z: f64) -> i64 {
    ckey((x / BKT).floor() as i64, (z / BKT).floor() as i64)
}

/// The routing options (`route(ax, az, bx, bz, o)`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct RouteOpt {
    pub ds: f64,
    pub step: f64,
    pub g: f64,
    pub water: f64,
    pub res: f64,
    pub wmax: f64,
    pub smooth: usize,
    /// The zone links' keep-off (bases, shaft strips, pad aprons).
    pub avoid: bool,
}

impl RouteOpt {
    const fn new(g: f64) -> Self {
        RouteOpt { ds: 40.0, step: 25.0, g, water: 10.0, res: 8.0, wmax: 500.0, smooth: 3, avoid: false }
    }
}

/// The height-profile options.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProfOpt {
    pub pin0: f64,
    pub pin1: f64,
    pub max_bridge: f64,
}

impl Default for ProfOpt {
    fn default() -> Self {
        ProfOpt { pin0: 0.0, pin1: 0.0, max_bridge: 420.0 }
    }
}

/// A road before it is added: `profile()`'s result.
pub(crate) struct Prof {
    xs: Vec<f32>,
    zs: Vec<f32>,
    ys: Vec<f32>,
    br: Vec<u8>,
    typ: RoadType,
}

/// `padOf(I)`: the landing pad (island centre, or 30 m south of a cave island's centre) and its apron radii.
#[derive(Clone, Copy, Debug)]
pub struct PadOf {
    pub x: f64,
    pub z: f64,
    pub r0: f64,
    pub r1: f64,
}

pub fn pad_of(i: &Site) -> PadOf {
    if i.cave() {
        PadOf { x: i.x, z: i.z + 30.0, r0: 12.0, r1: 34.0 }
    } else {
        PadOf { x: i.x, z: i.z, r0: 30.0, r1: 52.0 }
    }
}

/// `structAngle(I)`: on a cardinal direction (+-0.15 rad) from the pad.
pub fn struct_angle(i: &Site) -> f64 {
    (hash2(i.id as f64, 77.0, 1.0) * 4.0).floor() * std::f64::consts::PI / 2.0
        + (hash2(i.id as f64, 78.0, 1.0) - 0.5) * 0.3
}

/// `zoneReserved(I, x, z, pad)`: the pad apron, the cave's ground, IRONHOLD's landing hard.
pub fn zone_reserved(i: &Site, x: f64, z: f64, pad: f64) -> bool {
    let p = pad_of(i);
    if hypot2(x - p.x, z - p.z) < p.r0 + 6.0 + pad {
        return true;
    }
    if i.cave() {
        if hypot2(x - i.x, z - i.z) < 62.0 + pad {
            return true;
        }
        if (x - i.x).abs() < 90.0 + pad && (z - i.z).abs() < 24.0 + pad {
            return true;
        }
    }
    if i.name == "IRONHOLD" {
        let a = atan2(-i.z, -i.x);
        let mut d = 20.0;
        while d < i.r + 40.0 {
            let x1 = i.x + cos(a) * d;
            let z1 = i.z + sin(a) * d;
            if raw_h(x1, z1) < 2.5 {
                if hypot2(x - x1, z - z1) < 34.0 + pad {
                    return true;
                }
                break;
            }
            d += 4.0;
        }
    }
    false
}

/// `plazaR(s)`.
pub fn plaza_r(s: &Settlement) -> f64 {
    match s.size {
        Size::Hamlet => 7.0,
        Size::Village => 12.0,
        Size::Town => 16.0,
    }
}

fn road_type(a: &Settlement, b: &Settlement) -> RoadType {
    if a.size == Size::Hamlet && b.size == Size::Hamlet {
        RoadType::Dirt
    } else if a.size == Size::Hamlet || b.size == Size::Hamlet {
        RoadType::Lane
    } else {
        RoadType::Tarmac
    }
}

/// The zone links' keep-off: every base, shaft strip and pad apron.
fn zone_avoid(x: f64, z: f64) -> bool {
    ISLANDS.iter().any(|j| {
        if (x - j.x).abs() > j.r + 120.0 || (z - j.z).abs() > j.r + 120.0 {
            return false;
        }
        let p = pad_of(j);
        hypot2(x - p.x, z - p.z) < p.r1 + 6.0
            || (j.cave() && (hypot2(x - j.x, z - j.z) < 70.0 || ((x - j.x).abs() < 100.0 && (z - j.z).abs() < 26.0)))
    })
}

/// A settlement site candidate: x, z, y, the sea (angle, distance), score.
type Candidate = (f64, f64, f64, Option<(f64, f64)>, f64);

const CROPS: [&str; 8] = ["wheat", "barley", "pasture", "pasture", "plough", "hay", "potato", "pasture"];

/// `nearestRoadPoint`'s answer.
#[derive(Clone, Copy, Debug)]
pub struct RoadPoint {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub seg: usize,
    pub t: f64,
}

/// `roadAt(x, z)`.
#[derive(Clone, Debug)]
pub struct RoadHere {
    pub surface: &'static str,
    /// The road type's name, or the disc's kind.
    pub typ: &'static str,
    pub kind: Option<&'static str>,
    pub bridge: bool,
    pub y: f64,
    /// -1 on a disc.
    pub road: i64,
    pub s: f64,
    pub heading: f64,
    pub dist: f64,
    pub hw: f64,
}

/// `nearestRoad(x, z, maxD)`.
#[derive(Clone, Copy, Debug)]
pub struct NearRoad {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub road: usize,
    pub s: f64,
}

/// `roadPoint(R, s, lat)`.
#[derive(Clone, Copy, Debug)]
pub struct RoadPos {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub dx: f64,
    pub dz: f64,
    pub grade: f64,
    pub bridge: bool,
}

/// The lived-in world's state (net.js's `S`, plus layout.js's caches): one per thread in the JS.
#[derive(Default)]
pub struct Net {
    sett: HashMap<i64, Option<usize>>,
    pub settlements: Vec<Settlement>,
    owned: HashSet<i64>,
    roads_ok: HashSet<i64>,
    towns: HashSet<String>,
    farm_map: HashMap<i64, Option<usize>>,
    pub farms: Vec<Farm>,
    ready: HashSet<i64>,
    edges: HashMap<String, Option<usize>>,
    pub buckets: Buckets,
    pub fbk: Buckets,
    pub pad_b: Buckets,
    pub segs: Vec<Seg>,
    pub clears: Vec<Clear>,
    pub pads: Vec<Pad>,
    pub roads: Vec<Road>,
    pub nodes: HashMap<String, Node>,
    zone: bool,
    pub generation: u64,
    pub zone_sites: Vec<ZoneSite>,
    pub zone_links: Vec<usize>,
    last_cell: Option<i64>,
    /// No cell is generated on first touch any more ([`Net::freeze`]; not in the JS).
    frozen: bool,
    /// Which natural ground [`Net::island_h`] stands on (not in the JS: a native departure, Source by default). The
    /// network itself (settlements, roads, farms, platforms) is always laid out on the source ground, so it is the
    /// same whichever profile is chosen.
    profile: crate::profile::TerrainProfile,
    // layout.js
    pub(crate) cache_t: HashMap<String, Vec<Item>>,
    pub(crate) cache_f: HashMap<String, Vec<Item>>,
}

impl Net {
    pub fn new() -> Net {
        Net::default()
    }

    /// A lived-in world whose [`Net::island_h`] stands on the given natural ground (native; `Net::new` is the
    /// source profile, the JS ground).
    pub fn with_profile(profile: crate::profile::TerrainProfile) -> Net {
        Net { profile, ..Net::default() }
    }

    /// The natural ground this world stands on.
    pub fn terrain_profile(&self) -> crate::profile::TerrainProfile {
        self.profile
    }

    // ------------------------------------------------------------------------------------- spatial index

    fn add_road(&mut self, p: Prof, kind: RoadKind) -> usize {
        let id = self.roads.len();
        self.generation += 1;
        let n = p.xs.len();
        let hw = p.typ.hw();
        let mut segs = Vec::with_capacity(n.saturating_sub(1));
        for i in 0..n.saturating_sub(1) {
            let s = Seg {
                road: Some(id),
                i,
                ax: p.xs[i] as f64,
                az: p.zs[i] as f64,
                ay: p.ys[i] as f64,
                bx: p.xs[i + 1] as f64,
                bz: p.zs[i + 1] as f64,
                by: p.ys[i + 1] as f64,
                hw,
                br: p.br[i],
                disc: None,
            };
            let pad = hw + FLAT + SH_MAX;
            let sid = self.segs.len();
            self.segs.push(s);
            self.buckets.add(
                min(s.ax, s.bx) - pad,
                min(s.az, s.bz) - pad,
                max(s.ax, s.bx) + pad,
                max(s.az, s.bz) + pad,
                sid,
            );
            segs.push(sid);
        }
        // arc length
        let mut s = vec![0f32; n];
        for i in 1..n {
            s[i] = (s[i - 1] as f64 + hypot2(p.xs[i] as f64 - p.xs[i - 1] as f64, p.zs[i] as f64 - p.zs[i - 1] as f64))
                as f32;
        }
        let len = s[n - 1] as f64;
        self.roads.push(Road {
            id,
            xs: p.xs,
            zs: p.zs,
            ys: p.ys,
            br: p.br,
            typ: p.typ,
            hw,
            surface: p.typ.surface(),
            kind,
            a: None,
            b: None,
            key: None,
            town: None,
            farm: None,
            segs,
            s,
            len,
            junctions: Vec::new(),
        });
        id
    }

    /// A flat disc (town square, quay, farmyard) flattened into the terrain at height y.
    fn add_disc(&mut self, x: f64, z: f64, y: f64, rad: f64, kind: &'static str) -> usize {
        let s = Seg { road: None, i: 0, ax: x, az: z, ay: y, bx: x, bz: z, by: y, hw: rad, br: 0, disc: Some(kind) };
        let pad = rad + FLAT + SH_MAX;
        let sid = self.segs.len();
        self.segs.push(s);
        self.buckets.add(x - pad, z - pad, x + pad, z + pad, sid);
        sid
    }

    fn add_clear(&mut self, x0: f64, z0: f64, x1: f64, z1: f64, c: Clear) {
        let id = self.clears.len();
        self.clears.push(c);
        self.fbk.add(x0, z0, x1, z1, id);
    }

    fn node(&mut self, id: &str, x: f64, z: f64, y: f64) -> &mut Node {
        self.nodes.entry(id.to_string()).or_insert_with(|| Node { id: id.to_string(), x, z, y, roads: Vec::new() })
    }

    // ------------------------------------------------------------------------------------- routing

    /// `route`: DP down a corridor from a to b (stations every ds m, lateral offsets in `step` m steps, cost = length
    /// with grade and water penalties); a smoothed polyline resampled every `res` m.
    pub(crate) fn route(ax: f64, az: f64, bx: f64, bz: f64, o: RouteOpt) -> Option<Vec<(f64, f64)>> {
        let l = hypot2(bx - ax, bz - az);
        if l < 1.0 {
            return None;
        }
        let (ds0, step, gmax, water_cost, res) = (o.ds, o.step, o.g, o.water, o.res);
        let n = max(2.0, (l / ds0).ceil());
        let ds = l / n;
        let dx = (bx - ax) / l;
        let dz = (bz - az) / l;
        let nx = -dz;
        let nz = dx;
        let mm = max(1.0, min((o.wmax / step).floor(), (0.3 * l / step).floor()));
        let m = (2.0 * mm + 1.0) as usize;
        let (nu, mu) = (n as usize, mm as usize);
        let mut hh = vec![0f32; (nu + 1) * m];
        let mut cc = vec![f64::INFINITY; (nu + 1) * m];
        let mut pp = vec![0i16; (nu + 1) * m];
        let lim = |k: usize| -> usize { min(mm, (min(k as f64, n - k as f64) * ds * 0.9 / step).ceil()) as usize };
        let px = |k: usize, q: usize| ax + dx * ds * k as f64 + nx * (q as f64 - mm) * step;
        let pz = |k: usize, q: usize| az + dz * ds * k as f64 + nz * (q as f64 - mm) * step;
        for k in 0..=nu {
            let lk = lim(k);
            for q in mu - lk..=mu + lk {
                hh[k * m + q] = raw_h(px(k, q), pz(k, q)) as f32;
            }
        }
        cc[mu] = 0.0;
        let ab = airbase();
        for k in 1..=nu {
            let lk = lim(k);
            let lp = lim(k - 1);
            for q in mu - lk..=mu + lk {
                let h1 = hh[k * m + q] as f64;
                let mut best = f64::INFINITY;
                let mut bp = 0usize;
                for d in -2i64..=2 {
                    let p = q as i64 + d;
                    if p < mu as i64 - lp as i64 || p > (mu + lp) as i64 {
                        continue;
                    }
                    let p = p as usize;
                    let c0 = cc[(k - 1) * m + p];
                    if c0 == f64::INFINITY {
                        continue;
                    }
                    let h0 = hh[(k - 1) * m + p] as f64;
                    let df = d as f64;
                    let sl = hypot2(ds, df * step);
                    let g = (h1 - h0).abs() / sl;
                    let over = max(0.0, g - gmax);
                    let mut c = sl * (1.0 + 3.0 * g + 500.0 * (over * over))
                        + df.abs() * 3.0
                        + (q as f64 - mm).abs() * step * 0.004 * sl;
                    if h0 < 0.6 || h1 < 0.6 {
                        c += sl * water_cost * (1.0 + max(0.0, -min(h0, h1)) * 0.12);
                    }
                    if o.avoid && zone_avoid(px(k, q), pz(k, q)) {
                        c += sl * 400.0; // (keep off bases and pads)
                    }
                    if ab.keep(px(k, q), pz(k, q), 40.0) {
                        c += sl * 60.0; // roads go round the air base
                    }
                    if c0 + c < best {
                        best = c0 + c;
                        bp = p;
                    }
                }
                cc[k * m + q] = best;
                pp[k * m + q] = bp as i16;
            }
        }
        if cc[nu * m + mu] == f64::INFINITY {
            return None;
        }
        let mut pts: Vec<(f64, f64)> = Vec::with_capacity(nu + 1);
        let mut q = mu;
        for k in (0..=nu).rev() {
            pts.push((px(k, q), pz(k, q)));
            q = pp[k * m + q] as usize;
        }
        pts.reverse();
        for _ in 0..o.smooth {
            // Chaikin, ends kept
            let mut out = vec![pts[0]];
            for i in 0..pts.len() - 1 {
                let (x0, z0) = pts[i];
                let (x1, z1) = pts[i + 1];
                if i > 0 {
                    out.push((x0 * 0.75 + x1 * 0.25, z0 * 0.75 + z1 * 0.25));
                }
                if i + 2 < pts.len() {
                    out.push((x0 * 0.25 + x1 * 0.75, z0 * 0.25 + z1 * 0.75));
                }
            }
            out.push(pts[pts.len() - 1]);
            pts = out;
        }
        Some(resample(&pts, res))
    }

    /// `profile`: smoothed terrain, grade-limited, ends pinned; bridges over water and deep valleys, causeways over short
    /// shallow water. None if the road would need a bridge longer than `max_bridge`.
    pub(crate) fn profile(
        pts: &[(f64, f64)],
        typ: RoadType,
        y0: Option<f64>,
        y1: Option<f64>,
        o: ProfOpt,
    ) -> Option<Prof> {
        let n = pts.len();
        let mut xs = vec![0f32; n];
        let mut zs = vec![0f32; n];
        let mut ys = vec![0f32; n];
        let mut raw = vec![0f32; n];
        let mut br = vec![0u8; n];
        for i in 0..n {
            xs[i] = pts[i].0 as f32;
            zs[i] = pts[i].1 as f32;
            raw[i] = raw_h(xs[i] as f64, zs[i] as f64) as f32;
        }
        const W: usize = 3;
        let mut tmp = vec![0f32; n];
        for i in 0..n {
            let mut s = 0.0;
            let mut c = 0.0;
            for k in i.saturating_sub(W)..=min((n - 1) as f64, (i + W) as f64) as usize {
                s += max(raw[k] as f64, 1.4);
                c += 1.0;
            }
            tmp[i] = (s / c) as f32;
        }
        // short shallow water (< 44 m, > -3.5 m) is crossed on a causeway; longer water needs a bridge, 4.5 m clearance
        let mut i = 0;
        while i < n {
            if raw[i] as f64 >= 0.4 {
                i += 1;
                continue;
            }
            let mut j = i;
            let mut deep = 0.0;
            while j < n - 1 && (raw[j + 1] as f64) < 0.4 {
                j += 1;
            }
            for k in i..=j {
                deep = min(deep, raw[k] as f64);
            }
            let causeway = ((j - i + 2) * 8) as f64 <= 44.0 && deep > -3.5;
            for k in i..=j {
                tmp[k] = max(tmp[k] as f64, if causeway { 1.6 } else { 4.5 }) as f32;
            }
            i = j + 1;
        }
        ys.copy_from_slice(&tmp);
        let seg =
            |xs: &[f32], zs: &[f32], i: usize| hypot2(xs[i] as f64 - xs[i - 1] as f64, zs[i] as f64 - zs[i - 1] as f64);
        let d0 = |i: usize| hypot2(xs[i] as f64 - xs[0] as f64, zs[i] as f64 - zs[0] as f64);
        let d1 = |i: usize| hypot2(xs[i] as f64 - xs[n - 1] as f64, zs[i] as f64 - zs[n - 1] as f64);
        // pinned ends: town squares, quays and farmyards are flat, the road is level with them inside their radius
        if let Some(y0) = y0 {
            let mut i = 0;
            while i < n && d0(i) <= o.pin0 + 0.01 {
                ys[i] = y0 as f32;
                i += 1;
            }
        }
        if let Some(y1) = y1 {
            let mut i = n as isize - 1;
            while i >= 0 && d1(i as usize) <= o.pin1 + 0.01 {
                ys[i as usize] = y1 as f32;
                i -= 1;
            }
        }
        let fixed: Vec<bool> = (0..n)
            .map(|i| (y0.is_some() && d0(i) <= o.pin0 + 0.01) || (y1.is_some() && d1(i) <= o.pin1 + 0.01))
            .collect();
        let g = typ.g();
        for _pass in 0..4 {
            // grade limit (pinned samples stay put, the rest give way)
            for i in 1..n {
                if !fixed[i] {
                    let d = g * seg(&xs, &zs, i);
                    ys[i] = min(ys[i - 1] as f64 + d, max(ys[i - 1] as f64 - d, ys[i] as f64)) as f32;
                }
            }
            for i in (0..n.saturating_sub(1)).rev() {
                if !fixed[i] {
                    let d = g * seg(&xs, &zs, i + 1);
                    ys[i] = min(ys[i + 1] as f64 + d, max(ys[i + 1] as f64 - d, ys[i] as f64)) as f32;
                }
            }
        }
        // spans: water deeper / longer than a causeway, or fill higher than 5 m for more than 60 m, become bridges
        let bad = |k: usize| ((raw[k] as f64) < 0.4 && ys[k] as f64 > 3.0) || ys[k] as f64 - raw[k] as f64 > 5.0;
        let mut i = 0;
        while i < n {
            if !bad(i) {
                i += 1;
                continue;
            }
            let mut j = i;
            while j < n - 1 && bad(j + 1) {
                j += 1;
            }
            let a = i.saturating_sub(1);
            let b = min((n - 1) as f64, (j + 1) as f64) as usize;
            let mut len = 0.0;
            let mut water = false;
            for k in a + 1..=b {
                len += seg(&xs, &zs, k);
            }
            for k in i..=j {
                if (raw[k] as f64) < 0.4 {
                    water = true;
                }
            }
            if water || len > 60.0 {
                if len > o.max_bridge {
                    return None;
                }
                for k in a..b {
                    br[k] = 1;
                }
            }
            i = j + 1;
        }
        Some(Prof { xs, zs, ys, br, typ })
    }

    // ------------------------------------------------------------------------------------- settlements (wild)

    /// `settlementOf(ci, cj)`: the settlement of a 1.6 km cell, if any (cached).
    pub fn settlement_of(&mut self, ci: i64, cj: i64) -> Option<usize> {
        let k = ckey(ci, cj);
        if let Some(&s) = self.sett.get(&k) {
            return s;
        }
        let mut out = None;
        let (cif, cjf) = (ci as f64, cj as f64);
        let cx = (cif + 0.5) * CELL;
        let cz = (cjf + 0.5) * CELL;
        if cheb(cx, cz) > BOUND + 900.0 && hash2(cif, cjf, 5.0) < 0.78 {
            let mut r = Mulberry32::world(to_int32(cif * 7919.0 + cjf * 104729.0 + 11.0));
            // (x, z, y, sea, score)
            let mut best: Option<Candidate> = None;
            let ab = airbase();
            for _t in 0..7 {
                let x = (cif + 0.12 + 0.76 * r.next_f64()) * CELL;
                let z = (cjf + 0.12 + 0.76 * r.next_f64()) * CELL;
                if cheb(x, z) < BOUND + 520.0 || ab.keep(x, z, 320.0) {
                    continue;
                }
                let h = raw_h(x, z);
                if h < 3.5 || h > 170.0 {
                    continue;
                }
                let mut rough = 0.0;
                let mut land = 0;
                let mut sea: Option<(f64, f64)> = None;
                for a in 0..8 {
                    let af = a as f64;
                    let ca = cos(af * std::f64::consts::PI / 4.0);
                    let sa = sin(af * std::f64::consts::PI / 4.0);
                    let h1 = raw_h(x + ca * 60.0, z + sa * 60.0);
                    let h2 = raw_h(x + ca * 140.0, z + sa * 140.0);
                    rough = max(max(rough, (h1 - h).abs()), (h2 - h).abs() * 0.5);
                    if h2 > 1.0 {
                        land += 1;
                    }
                    if sea.is_none() {
                        for d in [180.0, 260.0, 340.0] {
                            if raw_h(x + ca * d, z + sa * d) < -1.5 {
                                sea = Some((af * std::f64::consts::PI / 4.0, d));
                                break;
                            }
                        }
                    }
                }
                if rough > 13.0 || land < 5 {
                    continue;
                }
                let score = rough + (if sea.is_some() { -6.0 } else { 0.0 }) + h * 0.02 + r.next_f64() * 3.0;
                if best.is_none_or(|b| score < b.4) {
                    best = Some((x, z, h, sea, score));
                }
            }
            if let Some(b) = best {
                let u = r.next_f64();
                let size = if u < 0.34 {
                    Size::Hamlet
                } else if u < 0.34 + 0.44 {
                    Size::Village
                } else {
                    Size::Town
                };
                let rr = match size {
                    Size::Hamlet => 70.0,
                    Size::Village => 135.0,
                    Size::Town => 210.0,
                };
                let id = self.settlements.len();
                self.settlements.push(Settlement {
                    id: format!("s{ci}_{cj}"),
                    ci,
                    cj,
                    x: b.0,
                    z: b.1,
                    y: b.2,
                    size,
                    r: rr,
                    coast: b.3,
                    seed: to_int32(cif * 92821.0 + cjf * 68917.0),
                    zone: false,
                    site: None,
                    layout: None,
                });
                out = Some(id);
            }
        }
        self.sett.insert(k, out);
        out
    }

    fn sett_near(&mut self, ci: i64, cj: i64, rad: i64) -> Vec<usize> {
        let mut a = Vec::new();
        for j in cj - rad..=cj + rad {
            for i in ci - rad..=ci + rad {
                if let Some(s) = self.settlement_of(i, j) {
                    a.push(s);
                }
            }
        }
        a
    }

    /// L1: route the edges of this cell's settlement.
    fn own_edges(&mut self, ci: i64, cj: i64) {
        let k = ckey(ci, cj);
        if !self.owned.insert(k) {
            return;
        }
        let Some(a) = self.settlement_of(ci, cj) else { return };
        let near = self.sett_near(ci, cj, 3);
        for &b in &near {
            if b == a {
                continue;
            }
            let (sa, sb) = (&self.settlements[a], &self.settlements[b]);
            let d_ab = hypot2(sb.x - sa.x, sb.z - sa.z);
            if d_ab > 4300.0 {
                continue;
            }
            let ek = if sa.id < sb.id { format!("{}|{}", sa.id, sb.id) } else { format!("{}|{}", sb.id, sa.id) };
            if self.edges.contains_key(&ek) {
                continue;
            }
            // relaxed relative-neighbourhood test (the witnesses come from both neighbourhoods)
            let (bci, bcj) = (sb.ci, sb.cj);
            let mut wit = near.clone();
            wit.extend(self.sett_near(bci, bcj, 3));
            let (sa, sb) = (&self.settlements[a], &self.settlements[b]);
            let mut blocked = false;
            for &c in &wit {
                if c == a || c == b {
                    continue;
                }
                let sc = &self.settlements[c];
                let d_ac = hypot2(sc.x - sa.x, sc.z - sa.z);
                let d_bc = hypot2(sc.x - sb.x, sc.z - sb.z);
                if d_ac < d_ab && d_bc < d_ab && d_ac + d_bc < d_ab * 1.22 {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                self.edges.insert(ek, None);
                continue;
            }
            {
                // no road through the air base
                let abase = airbase();
                let mut hit = false;
                let mut t = 0.0;
                while t <= 1.0 && !hit {
                    hit = abase.keep(sa.x + (sb.x - sa.x) * t, sa.z + (sb.z - sa.z) * t, 150.0);
                    t += 60.0 / d_ab;
                }
                if hit {
                    self.edges.insert(ek, None);
                    continue;
                }
            }
            let (p, q) = if sa.id < sb.id { (a, b) } else { (b, a) };
            let (sp, sq) = (&self.settlements[p], &self.settlements[q]);
            let typ = road_type(sp, sq);
            let pts = Net::route(sp.x, sp.z, sq.x, sq.z, RouteOpt::new(typ.g()));
            let prof = pts.and_then(|pts| {
                Net::profile(
                    &pts,
                    typ,
                    Some(sp.y),
                    Some(sq.y),
                    ProfOpt { pin0: plaza_r(sp), pin1: plaza_r(sq), ..Default::default() },
                )
            });
            let Some(prof) = prof else {
                self.edges.insert(ek, None);
                continue;
            };
            let (pid, px, pz, py) = (sp.id.clone(), sp.x, sp.z, sp.y);
            let (qid, qx, qz, qy) = (sq.id.clone(), sq.x, sq.z, sq.y);
            let r = self.add_road(prof, RoadKind::Link);
            self.roads[r].a = Some(pid.clone());
            self.roads[r].b = Some(qid.clone());
            self.roads[r].key = Some(ek.clone());
            self.edges.insert(ek, Some(r));
            self.node(&pid, px, pz, py).roads.push((r, 0));
            self.node(&qid, qx, qz, qy).roads.push((r, 1));
        }
    }

    fn roads_ok(&mut self, ci: i64, cj: i64) {
        let k = ckey(ci, cj);
        if !self.roads_ok.insert(k) {
            return;
        }
        for j in cj - 3..=cj + 3 {
            for i in ci - 3..=ci + 3 {
                self.own_edges(i, j);
            }
        }
    }

    /// One street of a town (`street` in townOf): from (x0, z0, y0) at angle `ang` for `len` m, or to `end`
    /// = (x, z, y, pin radius) when it must arrive somewhere at a set height (the quay).
    fn street(
        &mut self,
        si: usize,
        x0: f64,
        z0: f64,
        y0: f64,
        ang: f64,
        len: f64,
        typ: RoadType,
        end: Option<[f64; 4]>,
        pin0: f64,
    ) -> Option<usize> {
        let mut x1 = x0 + cos(ang) * len;
        let mut z1 = z0 + sin(ang) * len;
        if let Some(e) = end {
            x1 = e[0];
            z1 = e[1];
        }
        let o =
            RouteOpt { ds: 16.0, step: 8.0, wmax: 40.0, g: typ.g(), water: 40.0, res: 6.0, smooth: 2, avoid: false };
        let pts = Net::route(x0, z0, x1, z1, o)?;
        let prof = Net::profile(
            &pts,
            typ,
            Some(y0),
            end.map(|e| e[2]),
            ProfOpt { max_bridge: 0.0, pin0, pin1: end.map_or(0.0, |e| e[3]) },
        )?;
        let rd = self.add_road(prof, RoadKind::Street);
        self.roads[rd].town = Some(self.settlements[si].id.clone());
        self.settlements[si].layout.as_mut().unwrap().streets.push(rd);
        Some(rd)
    }

    /// `townOf(s)`: the streets of a town: the through-roads near the centre are its main streets; side streets and a
    /// harbour lane are added.
    pub fn town_of(&mut self, si: usize) {
        if !self.towns.insert(self.settlements[si].id.clone()) {
            return;
        }
        let (ci, cj) = (self.settlements[si].ci, self.settlements[si].cj);
        self.roads_ok(ci, cj);
        let s = self.settlements[si].clone();
        let mut r = Mulberry32::world(s.seed ^ 0x5bd1e995);
        self.node(&s.id, s.x, s.z, s.y);
        let pr = plaza_r(&s);
        self.settlements[si].layout = Some(TownLayout::default());
        self.add_disc(s.x, s.z, s.y, pr, "plaza");
        self.settlements[si].layout.as_mut().unwrap().plaza = Some((s.x, s.z, s.y, pr));
        {
            // generation order differs per thread
            let roads = &self.roads;
            let n = self.nodes.get_mut(&s.id).unwrap();
            v8_sort(&mut n.roads, |p, q| if roads[p.0].key < roads[q.0].key { -1.0 } else { 1.0 });
        }
        let nroads = self.nodes[&s.id].roads.clone();
        let dirs: Vec<f64> = nroads
            .iter()
            .map(|&(road, end)| {
                let rr = &self.roads[road];
                let i = if end == 1 { rr.xs.len() as f64 - 4.0 } else { 3.0 };
                let ii = max(0.0, min(rr.xs.len() as f64 - 1.0, i)) as usize;
                atan2(rr.zs[ii] as f64 - s.z, rr.xs[ii] as f64 - s.x)
            })
            .collect();
        let mut used = dirs.clone();
        let free_dir = |used: &mut Vec<f64>| {
            let mut best = 0.0;
            let mut bs = -1.0;
            for t in 0..16 {
                let a = t as f64 / 16.0 * std::f64::consts::PI * 2.0;
                let mut m = 9.0;
                for &d in used.iter() {
                    m = min(m, atan2(sin(a - d), cos(a - d)).abs());
                }
                if m > bs {
                    bs = m;
                    best = a;
                }
            }
            used.push(best);
            best
        };
        // a harbour lane down to the shore, with a quay
        if let Some((a, _)) = s.coast {
            let (mut sx, mut sz) = (s.x, s.z);
            let mut d = 20.0;
            while d < 420.0 {
                let x = s.x + cos(a) * d;
                let z = s.z + sin(a) * d;
                if raw_h(x, z) < 0.8 {
                    sx = x - cos(a) * 6.0;
                    sz = z - sin(a) * 6.0;
                    break;
                }
                d += 6.0;
            }
            if hypot2(sx - s.x, sz - s.z) > 30.0 {
                let rd = self.street(si, s.x, s.z, s.y, a, 0.0, RoadType::Street, Some([sx, sz, 1.6, 9.0]), pr);
                if let Some(rd) = rd {
                    self.add_disc(sx, sz, 1.6, 9.0, "quay");
                    self.settlements[si].layout.as_mut().unwrap().quay =
                        Some(Quay { x: sx, z: sz, y: 1.6, a, road: rd });
                    used.push(a);
                }
            }
        }
        // a dead-end village gets a street out the other side
        if s.size != Size::Hamlet && nroads.len() < 2 {
            let a = free_dir(&mut used);
            self.street(si, s.x, s.z, s.y, a, s.r * 0.9, RoadType::Street, None, pr);
        }
        // side streets off the main streets
        let n_side = match s.size {
            Size::Town => r.int(3.0, 5.0),
            Size::Village => r.int(1.0, 2.0),
            Size::Hamlet => 0.0,
        } as usize;
        let mut mains: Vec<(usize, u8)> = nroads.clone();
        mains.extend(self.settlements[si].layout.as_ref().unwrap().streets.iter().map(|&id| (id, 0u8)));
        let mut t = 0;
        while t < n_side && !mains.is_empty() {
            let (ri, end) = mains[t % mains.len()];
            let d = s.r * r.range(0.25, 0.7);
            t += 1;
            let rr = &self.roads[ri];
            let nn = rr.xs.len();
            let mut i = 0;
            while i < nn - 1 && (rr.s[i] as f64) < d {
                i += 1;
            }
            if end == 1 {
                i = nn - 1 - i;
            }
            if i == 0 || i >= nn - 1 {
                continue;
            }
            let tx = rr.xs[i + 1] as f64 - rr.xs[i - 1] as f64;
            let tz = rr.zs[i + 1] as f64 - rr.zs[i - 1] as f64;
            let side = if r.next_f64() < 0.5 { 1.0 } else { -1.0 };
            let ang = atan2(tz, tx) + side * std::f64::consts::PI / 2.0 + r.range(-0.3, 0.3);
            let x0 = rr.xs[i] as f64 + cos(ang) * (rr.hw - 0.5);
            let z0 = rr.zs[i] as f64 + sin(ang) * (rr.hw - 0.5);
            let y0 = rr.ys[i] as f64;
            let si_s = rr.s[i] as f64;
            let len = r.range(70.0, 140.0) * (if s.size == Size::Town { 1.2 } else { 1.0 });
            let rd = self.street(si, x0, z0, y0, ang, len, RoadType::Street, None, 0.0);
            if let Some(rd) = rd {
                self.roads[ri].junctions.push(Junction { s: si_s, road: rd, end: 0 });
            }
        }
        self.add_clear(
            s.x - s.r,
            s.z - s.r,
            s.x + s.r,
            s.z + s.r,
            Clear { kind: ClearKind::Town, cx: s.x, cz: s.z, r: s.r * 0.85 },
        );
    }

    // ------------------------------------------------------------------------------------- farms (wild)

    /// `nearestRoadPoint(x, z, maxD, filter)`: `joinable` = link roads and town streets only.
    pub fn nearest_road_point(&self, x: f64, z: f64, max_d: f64, joinable: bool) -> Option<RoadPoint> {
        let mut best = None;
        let mut bd = max_d * max_d;
        let i0 = ((x - max_d) / BKT).floor() as i64;
        let i1 = ((x + max_d) / BKT).floor() as i64;
        let j0 = ((z - max_d) / BKT).floor() as i64;
        let j1 = ((z + max_d) / BKT).floor() as i64;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let Some(a) = self.buckets.get(ckey(i, j)) else { continue };
                for &sid in a {
                    let s = &self.segs[sid];
                    if s.disc.is_some() || s.br != 0 {
                        continue;
                    }
                    if joinable
                        && !s.road.is_some_and(|r| matches!(self.roads[r].kind, RoadKind::Link | RoadKind::Street))
                    {
                        continue;
                    }
                    let ex = s.bx - s.ax;
                    let ez = s.bz - s.az;
                    let l2 = {
                        let v = ex * ex + ez * ez;
                        if v == 0.0 { 1.0 } else { v }
                    };
                    let mut t = ((x - s.ax) * ex + (z - s.az) * ez) / l2;
                    t = if t < 0.0 {
                        0.0
                    } else if t > 1.0 {
                        1.0
                    } else {
                        t
                    };
                    let px = s.ax + ex * t;
                    let pz = s.az + ez * t;
                    let d = (px - x) * (px - x) + (pz - z) * (pz - z);
                    if d < bd {
                        bd = d;
                        best = Some(RoadPoint { x: px, z: pz, y: s.ay + (s.by - s.ay) * t, seg: sid, t });
                    }
                }
            }
        }
        best
    }

    /// `inTown(x, z, pad)`: settlement centres only, so every thread agrees.
    fn in_town(&mut self, x: f64, z: f64, pad: f64) -> bool {
        let ci = (x / CELL).floor() as i64;
        let cj = (z / CELL).floor() as i64;
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                if let Some(s) = self.settlement_of(i, j) {
                    let s = &self.settlements[s];
                    if hypot2(x - s.x, z - s.z) < s.r + pad {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `farmOf(fi, fj)`: the farm of a 420 m cell, if any (cached; generates the roads round it first).
    pub fn farm_of(&mut self, fi: i64, fj: i64) -> Option<usize> {
        let k = ckey(fi, fj);
        if let Some(&f) = self.farm_map.get(&k) {
            return f;
        }
        self.farm_map.insert(k, None);
        let (fif, fjf) = (fi as f64, fj as f64);
        let cx = (fif + 0.5) * FARM_CELL;
        let cz = (fjf + 0.5) * FARM_CELL;
        if cheb(cx, cz) < BOUND + 700.0 || hash2(fif, fjf, 9.0) > 0.55 {
            return None;
        }
        let ci = (cx / CELL).floor() as i64;
        let cj = (cz / CELL).floor() as i64;
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                self.roads_ok(i, j);
                if let Some(s) = self.settlement_of(i, j) {
                    self.town_of(s);
                }
            }
        }
        let mut r = Mulberry32::world(to_int32(fif * 48271.0 + fjf * 69621.0 + 3.0));
        let x = (fif + 0.2 + 0.6 * r.next_f64()) * FARM_CELL;
        let z = (fjf + 0.2 + 0.6 * r.next_f64()) * FARM_CELL;
        let y = raw_h(x, z);
        if y < 3.0 || y > 190.0 {
            return None;
        }
        let mut rough = 0.0;
        for a in 0..6 {
            let af = a as f64;
            rough = max(rough, (raw_h(x + cos(af) * 35.0, z + sin(af) * 35.0) - y).abs());
        }
        if rough > 10.0 {
            return None;
        }
        if forest_at(x, z, y, 0.95) && r.next_f64() < 0.6 {
            return None;
        }
        if self.in_town(x, z, 90.0) || airbase().keep(x, z, 200.0) {
            return None;
        }
        let rp = self.nearest_road_point(x, z, 900.0, true)?;
        let d_road = hypot2(rp.x - x, rp.z - z);
        if d_road < 45.0 {
            return None;
        }
        let yaw = atan2(rp.z - z, rp.x - x) + (if r.next_f64() < 0.5 { 0.0 } else { std::f64::consts::PI / 2.0 });
        let seed = to_int32(r.next_f64() * 1e9);
        let style = if r.next_f64() < 0.55 { "wall" } else { "hedge" };
        let mut farm = Farm { id: format!("f{fi}_{fj}"), x, z, y, yaw, seed, fields: Vec::new(), style, track: None };
        // the track: from the yard to the nearest road
        let o = RouteOpt {
            ds: 24.0,
            step: 10.0,
            wmax: 120.0,
            g: RoadType::Dirt.g(),
            water: 60.0,
            res: 7.0,
            smooth: 2,
            avoid: false,
        };
        let pts = Net::route(x, z, rp.x, rp.z, o)?;
        let prof = Net::profile(
            &pts,
            RoadType::Dirt,
            Some(y),
            Some(rp.y),
            ProfOpt { max_bridge: 0.0, pin0: 14.0, pin1: 0.0 },
        )?;
        // (bugsweep-2) a yard on a shelf under its road: a track steeper than the dirt limit is not driven: no farm
        for i in 1..prof.xs.len() {
            let d = hypot2(prof.xs[i] as f64 - prof.xs[i - 1] as f64, prof.zs[i] as f64 - prof.zs[i - 1] as f64);
            if d > 0.5 && (prof.ys[i] as f64 - prof.ys[i - 1] as f64).abs() / d > RoadType::Dirt.g() * 1.15 {
                return None;
            }
        }
        let rd = self.add_road(prof, RoadKind::Track);
        self.roads[rd].farm = Some(farm.id.clone());
        farm.track = Some(rd);
        {
            let sg = self.segs[rp.seg];
            let jr = sg.road.unwrap();
            let js = self.roads[jr].s[sg.i] as f64 + rp.t * hypot2(sg.bx - sg.ax, sg.bz - sg.az);
            self.roads[jr].junctions.push(Junction { s: js, road: rd, end: 1 });
        }
        self.add_disc(x, z, farm.y, 14.0, "yard");
        // fields round the yard on a grid aligned with the farm
        let ca = cos(yaw);
        let sa = sin(yaw);
        let grid: [[f64; 2]; 12] = [
            [1.0, 0.0],
            [-1.0, 0.0],
            [0.0, 1.0],
            [0.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
            [1.0, -1.0],
            [-1.0, -1.0],
            [2.0, 0.0],
            [0.0, 2.0],
            [-2.0, 0.0],
            [0.0, -2.0],
        ];
        let ww = r.range(70.0, 110.0);
        let dd = r.range(55.0, 90.0);
        for [gu, gv] in grid {
            if farm.fields.len() >= 7 {
                break;
            }
            if r.next_f64() < 0.22 {
                continue;
            }
            let u = gu * (ww + 6.0);
            let v = gv * (dd + 6.0);
            let fx = x + ca * u - sa * v;
            let fz = z + sa * u + ca * v;
            let w = ww * r.range(0.8, 1.0);
            let d = dd * r.range(0.8, 1.0);
            let mut lo = 1e9;
            let mut hi = -1e9;
            let mut ok = true;
            for [pu, pv] in [
                [-0.5, -0.5],
                [0.5, -0.5],
                [-0.5, 0.5],
                [0.5, 0.5],
                [0.0, 0.0],
                [0.0, 0.5],
                [0.5, 0.0],
                [-0.5, 0.0],
                [0.0, -0.5],
            ] {
                let px = fx + ca * pu * w - sa * pv * d;
                let pz = fz + sa * pu * w + ca * pv * d;
                let h = raw_h(px, pz);
                lo = min(lo, h);
                hi = max(hi, h);
                if h < 1.8 || self.in_town(px, pz, 10.0) {
                    ok = false;
                    break;
                }
                if px < fif * FARM_CELL
                    || px > (fif + 1.0) * FARM_CELL
                    || pz < fjf * FARM_CELL
                    || pz > (fjf + 1.0) * FARM_CELL
                {
                    ok = false;
                    break;
                }
                if self.nearest_road_point(px, pz, 9.0, true).is_some() {
                    ok = false;
                    break;
                }
            }
            if !ok || hi - lo > 16.0 {
                continue;
            }
            let crop = CROPS[r.pick_index(CROPS.len())];
            let seed = to_int32(r.next_f64() * 1e9);
            let f = Field { x: fx, z: fz, w, d, yaw, crop, seed };
            farm.fields.push(f);
            let rr = hypot2(w, d) / 2.0;
            self.add_clear(
                fx - rr,
                fz - rr,
                fx + rr,
                fz + rr,
                Clear { kind: ClearKind::Field(f), cx: fx, cz: fz, r: 0.0 },
            );
        }
        self.add_clear(x - 40.0, z - 40.0, x + 40.0, z + 40.0, Clear { kind: ClearKind::Yard, cx: x, cz: z, r: 34.0 });
        let id = self.farms.len();
        self.farms.push(farm);
        self.farm_map.insert(k, Some(id));
        Some(id)
    }

    /// L3: everything that can touch this cell is generated.
    pub fn cell_ready(&mut self, ci: i64, cj: i64) {
        let k = ckey(ci, cj);
        if !self.ready.insert(k) {
            return;
        }
        self.roads_ok(ci, cj);
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                self.roads_ok(i, j);
                if let Some(s) = self.settlement_of(i, j) {
                    self.town_of(s);
                }
            }
        }
        let f = CELL / FARM_CELL;
        let fi0 = ((ci - 1) as f64 * f).floor() as i64;
        let fi1 = ((ci + 2) as f64 * f).ceil() as i64;
        let fj0 = ((cj - 1) as f64 * f).floor() as i64;
        let fj1 = ((cj + 2) as f64 * f).ceil() as i64;
        for j in fj0..=fj1 {
            for i in fi0..=fi1 {
                if let Some(fm) = self.farm_of(i, j) {
                    self.farm_items(fm);
                }
            }
        }
        // building platforms: the lots of every town that can reach this cell (their pads go into the terrain)
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                if let Some(s) = self.settlement_of(i, j) {
                    self.town_items(s);
                }
            }
        }
    }

    /// Has [`Net::cell_ready`] run for cell (ci, cj)? (A host's accessor: not in the JS.)
    pub fn is_cell_ready(&self, ci: i64, cj: i64) -> bool {
        self.ready.contains(&ckey(ci, cj))
    }

    /// How many cells [`Net::cell_ready`] has run for. (A host's accessor: not in the JS.)
    pub fn cells_ready(&self) -> usize {
        self.ready.len()
    }

    /// `ensure(x, z)`: the zone's network, and outside the zone everything that can touch (x, z).
    pub fn ensure(&mut self, x: f64, z: f64) {
        if !self.zone {
            self.zone_net();
        }
        if cheb(x, z) < BOUND + 300.0 {
            return;
        }
        let ci = (x / CELL).floor() as i64;
        let cj = (z / CELL).floor() as i64;
        let k = ckey(ci, cj);
        if self.last_cell == Some(k) {
            return;
        }
        if !self.ready.contains(&k) {
            if self.frozen {
                // (a host's departure: the cell is not generated; the query reads what is there)
                return;
            }
            self.cell_ready(ci, cj);
        }
        self.last_cell = Some(k);
    }

    /// A host's departure from the JS (not in net.js): generate ahead of need, in a fixed order, every cell a query
    /// within `radius` metres (Chebyshev) of the centre can touch: the zone's network, then the cells ring by ring
    /// outward from the zone's four (ring r: the cells r away from them), each ring row by row (z, then x). Lazily,
    /// the order cells are generated in follows the queries and changes results by millimetres (the module's
    /// header); here it is the same for every war. Cells already generated are skipped. Returns the cells built.
    pub fn build_ahead(&mut self, radius: f64) -> usize {
        if !self.zone {
            self.zone_net();
        }
        let n0 = self.ready.len();
        // the cells within the radius: i (and j) in [floor(-R / CELL), ceil(R / CELL) - 1]
        let lo = (-radius / CELL).floor() as i64;
        let hi = (radius / CELL).ceil() as i64 - 1;
        let ring = |c: i64| c.max(-1 - c);
        for r in 1..=ring(lo).max(ring(hi)) {
            for j in lo..=hi {
                for i in lo..=hi {
                    if ring(i).max(ring(j)) == r {
                        self.cell_ready(i, j);
                    }
                }
            }
        }
        self.ready.len() - n0
    }

    /// A host's departure from the JS (not in net.js): from now on [`Net::ensure`] generates no new cell; a query
    /// where no cell was generated reads what is there (the bare ground, with whatever beds and pads of the cells
    /// already generated reach it). With [`Net::build_ahead`] first, no query stalls on a cell's generation.
    pub fn freeze(&mut self, on: bool) {
        self.frozen = on;
    }

    /// Is [`Net::freeze`] on?
    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    // ------------------------------------------------------------------------------------- the control zone

    /// `zoneNet()`: on every big site a village, a lane from the pad apron, a harbour lane and quay, a back street,
    /// the lots; then the link roads between the sites.
    pub fn zone_net(&mut self) {
        if self.zone {
            return;
        }
        self.zone = true;
        for site in ISLANDS.iter() {
            let p = pad_of(site);
            let mut r = Mulberry32::world(to_int32(site.id as f64 * 7717.0 + 5.0));
            let a0 = struct_angle(site);
            let slots = if site.cave() {
                [(p.x - 17.0, p.z + 9.0), (p.x + 19.0, p.z + 6.0)]
            } else {
                [(p.x + cos(a0) * 17.0, p.z + sin(a0) * 17.0), (p.x - cos(a0) * 18.0, p.z - sin(a0) * 18.0)]
            };
            let zsi = self.zone_sites.len();
            self.zone_sites.push(ZoneSite { i: site.id, village: None, quay: None, roads: Vec::new(), slots });
            if site.r < 100.0 {
                continue;
            }
            // the village: the flattest stretch of low land well away from the base
            let mut best: Option<(f64, f64, f64, f64)> = None;
            for a in 0..32 {
                let mut d = 40.0;
                while d < site.r - 22.0 {
                    let ang = a as f64 / 32.0 * std::f64::consts::PI * 2.0;
                    let x = site.x + cos(ang) * d;
                    let z = site.z + sin(ang) * d;
                    let h = raw_h(x, z);
                    if h < 3.0 || h > max(22.0, raw_h(p.x, p.z) + 18.0) || zone_reserved(site, x, z, 22.0) {
                        d += 8.0;
                        continue;
                    }
                    let mut n = 0;
                    let mut rough = 0.0;
                    for k in 0..12 {
                        let kf = k as f64;
                        let hh = raw_h(x + cos(kf * 0.52) * 30.0, z + sin(kf * 0.52) * 30.0);
                        if hh > 2.0 && !zone_reserved(site, x + cos(kf * 0.52) * 30.0, z + sin(kf * 0.52) * 30.0, 6.0) {
                            n += 1;
                        }
                        rough = max(rough, (hh - h).abs());
                    }
                    let sc = n as f64 * 2.0 - rough * 0.5 - h * 0.08 + r.next_f64() * 0.5;
                    if best.is_none_or(|b| sc > b.3) {
                        best = Some((x, z, h, sc));
                    }
                    d += 8.0;
                }
            }
            let Some(best) = best else { continue };
            let vid = format!("z{}", site.id);
            let vi = self.settlements.len();
            self.settlements.push(Settlement {
                id: vid.clone(),
                ci: 0,
                cj: 0,
                x: best.0,
                z: best.1,
                y: best.2,
                size: Size::Village,
                r: 55.0,
                coast: None,
                seed: (site.id * 131 + 7) as i32,
                zone: true,
                site: Some(site.id),
                layout: None,
            });
            self.zone_sites[zsi].village = Some(vi);
            let (vx, vz, vy) = (best.0, best.1, best.2);
            // road from the pad apron to the village
            let a = atan2(vz - p.z, vx - p.x);
            let sx = p.x + cos(a) * (p.r0 - 2.0);
            let sz = p.z + sin(a) * (p.r0 - 2.0);
            let o = RouteOpt {
                ds: 12.0,
                step: 6.0,
                wmax: 40.0,
                g: RoadType::Lane.g(),
                water: 80.0,
                res: 5.0,
                smooth: 2,
                avoid: false,
            };
            let prof = Net::route(sx, sz, vx, vz, o).and_then(|pts| {
                Net::profile(&pts, RoadType::Lane, None, Some(vy), ProfOpt { max_bridge: 0.0, pin1: 9.0, pin0: 0.0 })
            });
            if let Some(prof) = prof {
                let a_id = format!("zp{}", site.id);
                let y0 = prof.ys[0] as f64;
                let rd = self.add_road(prof, RoadKind::Zone);
                self.roads[rd].a = Some(a_id.clone());
                self.roads[rd].b = Some(vid.clone());
                self.zone_sites[zsi].roads.push(rd);
                self.node(&a_id, sx, sz, y0).roads.push((rd, 0));
                self.node(&vid, vx, vz, vy).roads.push((rd, 1));
            }
            self.add_disc(vx, vz, vy, 9.0, "plaza");
            self.add_clear(
                vx - 60.0,
                vz - 60.0,
                vx + 60.0,
                vz + 60.0,
                Clear { kind: ClearKind::Plain, cx: vx, cz: vz, r: 52.0 },
            );
            // a harbour lane on to the shore facing away from the island; the quay 1.6-4.5 m above the sea
            let ha = atan2(vz - site.z, vx - site.x);
            for off in [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6] {
                let aa = ha + off;
                let mut q: Option<[f64; 3]> = None;
                let mut d = 10.0;
                while d < 170.0 {
                    let x = vx + cos(aa) * d;
                    let z = vz + sin(aa) * d;
                    if raw_h(x, z) < 0.8 {
                        let qy = max(1.6, vy - RoadType::Street.g() * 0.9 * (d - 5.0 - 17.0));
                        if qy <= 4.5 {
                            q = Some([x - cos(aa) * 5.0, z - sin(aa) * 5.0, qy]);
                        }
                        break;
                    }
                    if hypot2(x - p.x, z - p.z) < p.r0 + 8.0 || (site.cave() && hypot2(x - site.x, z - site.z) < 45.0) {
                        break; // not across the pad or the shaft
                    }
                    d += 3.0;
                }
                let Some(q) = q else { continue };
                let o = RouteOpt {
                    ds: 10.0,
                    step: 5.0,
                    wmax: 25.0,
                    g: RoadType::Street.g(),
                    water: 80.0,
                    res: 5.0,
                    smooth: 2,
                    avoid: false,
                };
                let pr2 = Net::route(vx, vz, q[0], q[1], o).and_then(|pts| {
                    Net::profile(
                        &pts,
                        RoadType::Street,
                        Some(vy),
                        Some(q[2]),
                        ProfOpt { max_bridge: 0.0, pin0: 9.0, pin1: 8.0 },
                    )
                });
                let Some(pr2) = pr2 else { continue };
                let b_id = format!("zq{}", site.id);
                let rd = self.add_road(pr2, RoadKind::Zone);
                self.roads[rd].a = Some(vid.clone());
                self.roads[rd].b = Some(b_id.clone());
                self.zone_sites[zsi].roads.push(rd);
                self.node(&vid, vx, vz, vy).roads.push((rd, 0));
                self.node(&b_id, q[0], q[1], q[2]).roads.push((rd, 1));
                self.add_disc(q[0], q[1], q[2], 8.0, "quay");
                self.zone_sites[zsi].quay = Some(Quay { x: q[0], z: q[1], y: q[2], a: aa, road: rd });
                break;
            }
            // a back street, the way that's freest of roads and the base
            self.settlements[vi].layout =
                Some(TownLayout { streets: Vec::new(), plaza: None, quay: self.zone_sites[zsi].quay });
            let used: Vec<f64> = self.nodes[&vid]
                .roads
                .iter()
                .map(|&(road, end)| {
                    let rr = &self.roads[road];
                    let i = if end == 1 { rr.xs.len() as isize - 3 } else { 2 };
                    atan2(at_or_nan(&rr.zs, i) - vz, at_or_nan(&rr.xs, i) - vx)
                })
                .collect();
            let mut best_a: Option<f64> = None;
            let mut bs = -1.0;
            for t in 0..16 {
                let a = t as f64 / 16.0 * std::f64::consts::PI * 2.0;
                let mut m = 9.0;
                for &d in &used {
                    m = min(m, atan2(sin(a - d), cos(a - d)).abs());
                }
                let mut ok = 0;
                let mut d = 15.0;
                while d <= 60.0 {
                    let x = vx + cos(a) * d;
                    let z = vz + sin(a) * d;
                    if raw_h(x, z) > 2.5 && !zone_reserved(site, x, z, 10.0) {
                        ok += 1;
                    }
                    d += 15.0;
                }
                if ok == 4 && m > bs {
                    bs = m;
                    best_a = Some(a);
                }
            }
            if let Some(ba) = best_a
                && bs > 0.7
            {
                let ex = vx + cos(ba) * 60.0;
                let ez = vz + sin(ba) * 60.0;
                let o = RouteOpt {
                    ds: 10.0,
                    step: 5.0,
                    wmax: 20.0,
                    g: RoadType::Street.g(),
                    water: 80.0,
                    res: 5.0,
                    smooth: 2,
                    avoid: false,
                };
                let pr = Net::route(vx, vz, ex, ez, o).and_then(|pts| {
                    Net::profile(
                        &pts,
                        RoadType::Street,
                        Some(vy),
                        None,
                        ProfOpt { max_bridge: 0.0, pin0: 9.0, pin1: 0.0 },
                    )
                });
                if let Some(pr) = pr {
                    let rd = self.add_road(pr, RoadKind::Zone);
                    self.roads[rd].town = Some(vid.clone());
                    self.zone_sites[zsi].roads.push(rd);
                    self.settlements[vi].layout.as_mut().unwrap().streets.push(rd);
                }
            }
            // the lots, levelled into the ground like the wild villages
            self.town_items(vi);
        }
        self.zone_links();
    }

    /// The roads between the sites on the same land: a relaxed relative-neighbourhood graph, never across a strait.
    fn zone_links(&mut self) {
        self.zone_links.clear();
        // (site, x, z, y, id, pin, pad)
        struct End {
            i: usize,
            x: f64,
            z: f64,
            y: Option<f64>,
            id: String,
            pin: f64,
            pad: Option<PadOf>,
        }
        let ends: Vec<End> = self
            .zone_sites
            .iter()
            .map(|st| {
                let i = &ISLANDS[st.i];
                let p = pad_of(i);
                match st.village {
                    Some(v) => {
                        let v = &self.settlements[v];
                        End { i: st.i, x: v.x, z: v.z, y: Some(v.y), id: v.id.clone(), pin: 9.0, pad: None }
                    }
                    None => End { i: st.i, x: p.x, z: p.z, y: None, id: format!("zl{}", i.id), pin: 0.0, pad: Some(p) },
                }
            })
            .collect();
        for a in 0..ends.len() {
            for b in a + 1..ends.len() {
                let (ea, eb) = (&ends[a], &ends[b]);
                let d_ab = hypot2(eb.x - ea.x, eb.z - ea.z);
                if d_ab > 2300.0 {
                    continue;
                }
                let mut blocked = false;
                for (ci, ec) in ends.iter().enumerate() {
                    if ci == a || ci == b {
                        continue;
                    }
                    let d_ac = hypot2(ec.x - ea.x, ec.z - ea.z);
                    let d_bc = hypot2(ec.x - eb.x, ec.z - eb.z);
                    if d_ac < d_ab && d_bc < d_ab && d_ac + d_bc < d_ab * 1.25 {
                        blocked = true;
                        break;
                    }
                }
                if blocked {
                    continue;
                }
                let big = |i: usize| ISLANDS[i].r >= 100.0;
                let typ = if big(ea.i) && big(eb.i) { RoadType::Tarmac } else { RoadType::Lane };
                let start = |e: &End, other: &End| -> (f64, f64) {
                    match e.pad {
                        None => (e.x, e.z),
                        Some(p) => {
                            let ang = atan2(other.z - e.z, other.x - e.x);
                            (e.x + cos(ang) * (p.r1 + 10.0), e.z + sin(ang) * (p.r1 + 10.0))
                        }
                    }
                };
                let (ax, az) = start(ea, eb);
                let (bx, bz) = start(eb, ea);
                let o = RouteOpt { g: typ.g(), water: 60.0, avoid: true, wmax: 600.0, ..RouteOpt::new(typ.g()) };
                let Some(pts) = Net::route(ax, az, bx, bz, o) else { continue };
                // never across the sea: a link whose path is wet for more than a river's width is dropped
                let mut wet = 0.0;
                let mut max_wet = 0.0;
                for &(x, z) in &pts {
                    if raw_h(x, z) < 0.4 {
                        wet += 8.0;
                        max_wet = max(max_wet, wet);
                    } else {
                        wet = 0.0;
                    }
                }
                if max_wet > 130.0 {
                    continue;
                }
                let prof = Net::profile(
                    &pts,
                    typ,
                    if ea.pad.is_some() { None } else { ea.y },
                    if eb.pad.is_some() { None } else { eb.y },
                    ProfOpt { pin0: ea.pin, pin1: eb.pin, max_bridge: 160.0 },
                );
                let Some(prof) = prof else { continue };
                let (y0, y1) = (prof.ys[0] as f64, prof.ys[prof.ys.len() - 1] as f64);
                let r = self.add_road(prof, RoadKind::Link);
                self.roads[r].a = Some(ea.id.clone());
                self.roads[r].b = Some(eb.id.clone());
                self.roads[r].key = Some(format!("{}|{}", ea.id, eb.id));
                self.zone_links.push(r);
                self.node(&ea.id, ax, az, y0).roads.push((r, 0));
                self.node(&eb.id, bx, bz, y1).roads.push((r, 1));
            }
        }
    }

    // ------------------------------------------------------------------------------------- queries

    /// `prepArea(x, z, rad)`: before lots are laid out round (x, z), everything that can run past them exists.
    pub fn prep_area(&mut self, x: f64, z: f64, rad: f64) {
        let j0 = ((z - rad) / CELL).floor() as i64 - 1;
        let j1 = ((z + rad) / CELL).floor() as i64 + 1;
        let i0 = ((x - rad) / CELL).floor() as i64 - 1;
        let i1 = ((x + rad) / CELL).floor() as i64 + 1;
        for j in j0..=j1 {
            for i in i0..=i1 {
                self.roads_ok(i, j);
                if let Some(s) = self.settlement_of(i, j) {
                    self.town_of(s);
                }
            }
        }
        let fr = rad + 950.0;
        let j0 = ((z - fr) / FARM_CELL).floor() as i64;
        let j1 = ((z + fr) / FARM_CELL).floor() as i64;
        let i0 = ((x - fr) / FARM_CELL).floor() as i64;
        let i1 = ((x + fr) / FARM_CELL).floor() as i64;
        for j in j0..=j1 {
            for i in i0..=i1 {
                self.farm_of(i, j);
            }
        }
    }

    /// `nearestSeg`: the nearest segment or disc in (x, z)'s bucket: (seg, t, distance past the paved edge).
    fn nearest_seg(&self, x: f64, z: f64, skip_bridges: bool) -> Option<(usize, f64, f64)> {
        let a = self.buckets.get(bkey(x, z))?;
        let mut best = None;
        let mut bd = f64::INFINITY;
        let mut bt = 0.0;
        for &sid in a {
            let s = &self.segs[sid];
            if skip_bridges && s.br != 0 {
                continue;
            }
            let ex = s.bx - s.ax;
            let ez = s.bz - s.az;
            let l2 = ex * ex + ez * ez;
            let mut t = if l2 != 0.0 { ((x - s.ax) * ex + (z - s.az) * ez) / l2 } else { 0.0 };
            t = if t < 0.0 {
                0.0
            } else if t > 1.0 {
                1.0
            } else {
                t
            };
            let dx = s.ax + ex * t - x;
            let dz = s.az + ez * t - z;
            let e = (dx * dx + dz * dz).sqrt() - s.hw; // distance past the paved edge (negative = on it)
            if e < bd {
                bd = e;
                best = Some(sid);
                bt = t;
            }
        }
        best.map(|s| (s, bt, bd))
    }

    /// `edgeDist(x, z)`: how far past the nearest paved edge (negative = on a road / square), or infinity.
    pub fn edge_dist(&mut self, x: f64, z: f64) -> f64 {
        self.ensure(x, z);
        self.edge_dist0(x, z)
    }

    /// `edgeDist0`: the same without generation (the lots' view mid-generation).
    pub fn edge_dist0(&self, x: f64, z: f64) -> f64 {
        self.nearest_seg(x, z, false).map_or(f64::INFINITY, |q| q.2)
    }

    fn bed_roads(&self, x: f64, z: f64, h: f64) -> f64 {
        let Some((sid, t, e)) = self.nearest_seg(x, z, true) else { return h };
        let s = &self.segs[sid];
        if e > FLAT + SH_MAX {
            return h;
        }
        let ry = s.ay + (s.by - s.ay) * t;
        if e <= FLAT {
            return ry;
        }
        let sh = min(SH_MAX, 3.0 + 1.1 * (h - ry).abs());
        if e >= FLAT + sh {
            return h;
        }
        let k = sm(FLAT, FLAT + sh, e);
        ry + (h - ry) * k
    }

    /// `addPad`: a building platform (cut and fill), an oriented rectangle flattened to y.
    pub(crate) fn add_pad(&mut self, x: f64, z: f64, y: f64, yaw: f64, hu: f64, hv: f64, sh: f64) {
        let p = Pad { x, z, y, c: cos(yaw), s: sin(yaw), hu, hv, sh };
        let r = hypot2(hu, hv) + sh;
        let id = self.pads.len();
        self.pads.push(p);
        self.pad_b.add(x - r, z - r, x + r, z + r, id);
    }

    /// Several pads blend by weights that go to infinity inside a pad (the result hardly depends on their order; the
    /// floating-point sum does, at the 1e-5 m level).
    fn bed_pads(&self, x: f64, z: f64, h: f64) -> f64 {
        let Some(a) = self.pad_b.get(bkey(x, z)) else { return h };
        let mut sw = 0.0;
        let mut sy = 0.0;
        for &pid in a {
            let p = &self.pads[pid];
            let dx = x - p.x;
            let dz = z - p.z;
            let u = (dx * p.c - dz * p.s).abs() - p.hu;
            let v = (dx * p.s + dz * p.c).abs() - p.hv;
            let e = hypot2(max(u, 0.0), max(v, 0.0));
            if e >= p.sh {
                continue;
            }
            let k = if e <= 0.0 { 0.0 } else { sm(0.0, p.sh, e) };
            let w = (1.0 - k) / (k + 1e-4);
            sw += w;
            sy += w * p.y;
        }
        if sw != 0.0 { (h + sy) / (1.0 + sw) } else { h }
    }

    /// `bedBuckets()`: the 64 m buckets where roadBed can change the ground: (x0, z0, size).
    pub fn bed_buckets(&self) -> Vec<[f64; 3]> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for m in [&self.buckets, &self.pad_b] {
            for &k in &m.order {
                if seen.insert(k) {
                    out.push([
                        ((k as f64 / 65536.0).floor() - 32768.0) * BKT,
                        ((k % 65536) as f64 - 32768.0) * BKT,
                        BKT,
                    ]);
                }
            }
        }
        out
    }

    /// `ground0`: the ground under construction (roads and squares only): what lots are levelled from.
    pub fn ground0(&self, x: f64, z: f64) -> f64 {
        self.bed_roads(x, z, raw_h(x, z))
    }

    /// `roadBed(x, z, h)`: the terrain with road beds, squares, quays, farmyards and building platforms.
    pub fn road_bed(&mut self, x: f64, z: f64, h: f64) -> f64 {
        self.ensure(x, z);
        let h = self.bed_roads(x, z, h);
        self.bed_pads(x, z, h)
    }

    /// `islandH(x, z)`: the ground people built on: `rawH` with the lived-in world flattened in.
    pub fn island_h(&mut self, x: f64, z: f64) -> f64 {
        // (the native profile: its own natural ground under the same beds and platforms)
        let h = if self.profile.is_source() { raw_h(x, z) } else { self.profile.raw_h(x, z) };
        self.road_bed(x, z, h)
    }

    /// `clearedAt(x, z)`: is this spot kept clear of trees (roads, towns, fields, yards, the air base)?
    pub fn cleared_at(&mut self, x: f64, z: f64) -> bool {
        if airbase().keep(x, z, 25.0) {
            return true;
        }
        self.ensure(x, z);
        if let Some(q) = self.nearest_seg(x, z, false)
            && q.2 < 7.0
        {
            return true;
        }
        let Some(a) = self.fbk.get(bkey(x, z)) else { return false };
        for &cid in a {
            let c = &self.clears[cid];
            match c.kind {
                ClearKind::Field(f) => {
                    let dx = x - f.x;
                    let dz = z - f.z;
                    let ca = cos(f.yaw);
                    let sa = sin(f.yaw);
                    let u = dx * ca + dz * sa;
                    let v = -dx * sa + dz * ca;
                    if u.abs() < f.w / 2.0 + 3.0 && v.abs() < f.d / 2.0 + 3.0 {
                        return true;
                    }
                }
                _ => {
                    if hypot2(x - c.cx, z - c.cz) < c.r {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `clearingAt(x, z)`: "road", "field" (a crop, not pasture), "yard", or None.
    pub fn clearing_at(&mut self, x: f64, z: f64) -> Option<&'static str> {
        self.ensure(x, z);
        if let Some(q) = self.nearest_seg(x, z, false)
            && q.2 < 1.2
        {
            return Some("road");
        }
        let a = self.fbk.get(bkey(x, z))?;
        for &cid in a {
            let c = &self.clears[cid];
            match c.kind {
                ClearKind::Field(f) => {
                    if f.crop == "pasture" {
                        continue;
                    }
                    let dx = x - f.x;
                    let dz = z - f.z;
                    let ca = cos(f.yaw);
                    let sa = sin(f.yaw);
                    let u = dx * ca + dz * sa;
                    let v = -dx * sa + dz * ca;
                    if u.abs() < f.w / 2.0 + 1.5 && v.abs() < f.d / 2.0 + 1.5 {
                        return Some("field");
                    }
                }
                ClearKind::Yard if hypot2(x - c.cx, z - c.cz) < c.r => return Some("yard"),
                _ => {}
            }
        }
        None
    }

    /// `roadAt(x, z)`: what road is here.
    pub fn road_at(&mut self, x: f64, z: f64) -> Option<RoadHere> {
        self.ensure(x, z);
        let q = self.nearest_seg(x, z, false);
        let (sid, t, e) = q?;
        let s = self.segs[sid];
        if e > 0.0 || s.disc.is_some() {
            if let Some(kind) = s.disc
                && e <= 0.0
            {
                return Some(RoadHere {
                    surface: "tarmac",
                    typ: kind,
                    kind: None,
                    bridge: false,
                    y: s.ay,
                    road: -1,
                    s: 0.0,
                    heading: 0.0,
                    dist: e + s.hw,
                    hw: s.hw,
                });
            }
            return None;
        }
        let r = &self.roads[s.road.unwrap()];
        Some(RoadHere {
            surface: r.surface,
            typ: r.typ.name(),
            kind: Some(r.kind.name()),
            bridge: s.br != 0,
            y: s.ay + (s.by - s.ay) * t,
            road: r.id as i64,
            s: r.s[s.i] as f64 + t * hypot2(s.bx - s.ax, s.bz - s.az),
            heading: atan2(s.bz - s.az, s.bx - s.ax),
            dist: e + s.hw,
            hw: s.hw,
        })
    }

    /// `nearestRoad(x, z, maxD)`: the nearest point on any road within maxD (no filter).
    pub fn nearest_road(&mut self, x: f64, z: f64, max_d: f64) -> Option<NearRoad> {
        self.ensure(x, z);
        let p = self.nearest_road_point(x, z, max_d, false)?;
        let s = &self.segs[p.seg];
        let r = &self.roads[s.road.unwrap()];
        Some(NearRoad {
            x: p.x,
            z: p.z,
            y: p.y,
            road: r.id,
            s: r.s[s.i] as f64 + p.t * hypot2(s.bx - s.ax, s.bz - s.az),
        })
    }

    /// `roadGraph(x, z, rad)`: the roads near a point (generated first) and their end nodes' ids.
    pub fn road_graph(&mut self, x: f64, z: f64, rad: f64) -> (Vec<usize>, Vec<String>) {
        let c0 = ((x - rad) / CELL).floor() as i64;
        let c1 = ((x + rad) / CELL).floor() as i64;
        let d0 = ((z - rad) / CELL).floor() as i64;
        let d1 = ((z + rad) / CELL).floor() as i64;
        self.ensure(x, z);
        for j in d0..=d1 {
            for i in c0..=c1 {
                // only cells the circle reaches that hold some wild land
                let (fi, fj) = (i as f64, j as f64);
                let nx = max(fi * CELL, min(x, (fi + 1.0) * CELL));
                let nz = max(fj * CELL, min(z, (fj + 1.0) * CELL));
                let far = max(
                    max(max((fi * CELL).abs(), ((fi + 1.0) * CELL).abs()), (fj * CELL).abs()),
                    ((fj + 1.0) * CELL).abs(),
                );
                if hypot2(nx - x, nz - z) < rad && far > BOUND + 300.0 && cheb(x, z) + rad > BOUND + 300.0 {
                    self.cell_ready(i, j);
                }
            }
        }
        let mut roads = Vec::new();
        let mut nodes: Vec<String> = Vec::new();
        for r in &self.roads {
            let mut near = false;
            let mut i = 0;
            while i < r.xs.len() {
                if (r.xs[i] as f64 - x).abs() < rad && (r.zs[i] as f64 - z).abs() < rad {
                    near = true;
                    break;
                }
                i += 4;
            }
            if !near {
                continue;
            }
            roads.push(r.id);
            for id in [&r.a, &r.b].into_iter().flatten() {
                if !id.is_empty() && self.nodes.contains_key(id) && !nodes.contains(id) {
                    nodes.push(id.clone());
                }
            }
        }
        (roads, nodes)
    }

    /// `settlementsNear(x, z, rad)`.
    pub fn settlements_near(&mut self, x: f64, z: f64, rad: f64) -> Vec<usize> {
        let c0 = ((x - rad) / CELL).floor() as i64;
        let c1 = ((x + rad) / CELL).floor() as i64;
        let d0 = ((z - rad) / CELL).floor() as i64;
        let d1 = ((z + rad) / CELL).floor() as i64;
        let mut out = Vec::new();
        for j in d0..=d1 {
            for i in c0..=c1 {
                if let Some(s) = self.settlement_of(i, j) {
                    let st = &self.settlements[s];
                    if hypot2(st.x - x, st.z - z) < rad + st.r {
                        out.push(s);
                    }
                }
            }
        }
        out
    }

    /// `farmsIn(x0, z0, x1, z1)`: the farms generated so far round a box.
    pub fn farms_in(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<usize> {
        let mut out = Vec::new();
        for j in (z0 / FARM_CELL).floor() as i64 - 1..=(z1 / FARM_CELL).floor() as i64 + 1 {
            for i in (x0 / FARM_CELL).floor() as i64 - 1..=(x1 / FARM_CELL).floor() as i64 + 1 {
                if let Some(&Some(f)) = self.farm_map.get(&ckey(i, j)) {
                    out.push(f);
                }
            }
        }
        out
    }
}

/// `roadPoint(R, s, lat)`: position on a road at arc length s, offset sideways by `lat` (+ = right of travel).
pub fn road_point(r: &Road, s: f64, lat: f64) -> RoadPos {
    let s = max(0.0, min(r.len, s));
    let (mut lo, mut hi) = (0usize, r.s.len() - 1);
    while hi - lo > 1 {
        let m = (lo + hi) >> 1;
        if r.s[m] as f64 <= s {
            lo = m;
        } else {
            hi = m;
        }
    }
    let l = {
        let v = r.s[hi] as f64 - r.s[lo] as f64;
        if v == 0.0 { 1.0 } else { v }
    };
    let t = (s - r.s[lo] as f64) / l;
    let dx = (r.xs[hi] as f64 - r.xs[lo] as f64) / l;
    let dz = (r.zs[hi] as f64 - r.zs[lo] as f64) / l;
    RoadPos {
        x: r.xs[lo] as f64 + (r.xs[hi] as f64 - r.xs[lo] as f64) * t - dz * lat,
        z: r.zs[lo] as f64 + (r.zs[hi] as f64 - r.zs[lo] as f64) * t + dx * lat,
        y: r.ys[lo] as f64 + (r.ys[hi] as f64 - r.ys[lo] as f64) * t,
        dx,
        dz,
        grade: (r.ys[hi] as f64 - r.ys[lo] as f64) / l,
        bridge: r.br[lo] != 0,
    }
}

fn resample(pts: &[(f64, f64)], res: f64) -> Vec<(f64, f64)> {
    let mut out = vec![pts[0]];
    let mut acc = 0.0;
    for i in 1..pts.len() {
        let (mut x0, mut z0) = pts[i - 1];
        let (x1, z1) = pts[i];
        let mut d = hypot2(x1 - x0, z1 - z0);
        while acc + d >= res {
            let t = (res - acc) / d;
            x0 += (x1 - x0) * t;
            z0 += (z1 - z0) * t;
            out.push((x0, z0));
            d = hypot2(x1 - x0, z1 - z0);
            acc = 0.0;
        }
        acc += d;
    }
    let last = pts[pts.len() - 1];
    let pl = out[out.len() - 1];
    if hypot2(last.0 - pl.0, last.1 - pl.1) < res * 0.4 && out.len() > 1 {
        let n = out.len();
        out[n - 1] = last;
    } else {
        out.push(last);
    }
    out
}
