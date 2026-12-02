//! The rooms inside the lived-in world's buildings: a port of `game/js/interiors/rooms.js` (`planOf` and the plan
//! builders, `hash01`, `doorU`, `shopUnit`, `shopKind`, `floorY`, the item frame).
//!
//! One plan per world item, in the item's local frame (u along its width, v along its depth, the street front at +v,
//! y up from its floor level). world/solid.js reads the walls (with door gaps), floors, stairs and furniture
//! colliders; the renderer reads the furniture pieces, ceilings, colours and lights (kept here as data). Every seeded
//! pick is drawn in the JS order, so the colliders after a pick land where the JS puts them.

use std::collections::HashMap;
use std::f64::consts::PI;

use ngc_core::jsmath::{atan2, cos, imul, max, min, sin, to_int32};
use ngc_core::rng::Mulberry32;

use crate::jsutil::v8_sort;
use crate::layout::{Item, P};

pub const LIFT: f64 = 0.27;
pub const STAIR_TAN: f64 = 0.68;
const T: f64 = 0.18;

/// `hash01(seed, salt)`: a 0..1 hash of the item's seed and a salt (what the shell and the rooms agree on).
pub fn hash01(seed: f64, salt: f64) -> f64 {
    let mut h = to_int32(seed) ^ imul(to_int32(salt + 2654435769.0), 0x85ebca6bu32 as i32);
    h = imul(h ^ ((h as u32) >> 16) as i32, 0x7feb352d);
    h = imul(h ^ ((h as u32) >> 15) as i32, 0x846ca68bu32 as i32);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4294967296.0
}

#[inline]
fn seed_of(it: &Item) -> f64 {
    to_int32(it.num("seed")) as f64
}
/// `it.yaw || 0`.
#[inline]
pub fn yaw_of(it: &Item) -> f64 {
    let y = it.num("yaw");
    if y.is_nan() || y == 0.0 { 0.0 } else { y }
}
/// `x || d` for a numeric property.
#[inline]
fn or(v: f64, d: f64) -> f64 {
    if v.is_nan() || v == 0.0 { d } else { v }
}

/// `doorU(it)`: the front door's centre (u) on a house / cottage front.
pub fn door_u(it: &Item) -> f64 {
    (hash01(it.num("seed"), 1.0) - 0.5) * (it.num("w") - 2.4)
}
/// `shopUnit(it, i)`: is terrace unit i a shop.
pub fn shop_unit(it: &Item, i: usize) -> bool {
    if it.get("pub") == Some(&P::B(true)) {
        i == 0
    } else {
        it.get("shops") == Some(&P::B(true)) && hash01(it.num("seed"), 10.0 + i as f64) < 0.85
    }
}
pub const SHOP_KINDS: [&str; 4] = ["grocer", "newsagent", "hardware", "cafe"];
/// `shopKind(it, i)`.
pub fn shop_kind(it: &Item, i: usize) -> &'static str {
    if it.get("pub") == Some(&P::B(true)) && i == 0 {
        "pub"
    } else {
        SHOP_KINDS[(hash01(it.num("seed"), 20.0 + i as f64) * 4.0).floor() as usize]
    }
}
/// `ENTERABLE`.
pub const ENTERABLE: [&str; 10] =
    ["house", "cottage", "terrace", "church", "petrol", "barn", "boatshed", "garage", "hall", "barracks"];
pub fn enterable(t: &str) -> bool {
    ENTERABLE.contains(&t)
}

const WALLPAPER: [u32; 9] = [0xe8dcc0, 0xd8c890, 0xb8c08a, 0xe0c8a0, 0xc8b8a0, 0xe6d8b8, 0xd0b48a, 0xc0c8b0, 0xe8d0b0];
const CARPET: [u32; 7] = [0x7a4a2a, 0x8a5a2a, 0x5a6a3a, 0x8a3a2a, 0x6a5a4a, 0x4a5a6a, 0xa0703a];
const LINO: [u32; 3] = [0xc8b890, 0xa89870, 0xd0c8b0];
const CEIL: f64 = 15262936.0; // 0xe8e4d8

#[inline]
fn pick(r: &mut Mulberry32, a: &[u32]) -> f64 {
    a[r.pick_index(a.len())] as f64
}

/// An opening in a wall: along the wall a..b, sill / floor lo to head hi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub a: f64,
    pub b: f64,
    pub lo: f64,
    pub hi: f64,
}

/// A wall box (`{ u0, u1, v0, v1, y0, y1, c, skip, win, inside }`, or a rail / the closed floors above a terrace).
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
    pub y0: f64,
    pub y1: f64,
    pub c: f64,
    pub skip: u32,
    pub win: Option<Open>,
    pub inside: i32,
    pub rail: bool,
    pub hide: bool,
}

/// A floor (a stair when `ry` is set: the y at the axis' low end and high end).
#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
    pub y: f64,
    pub c: f64,
    pub kind: &'static str,
    pub ry: Option<[f64; 2]>,
    pub ax: Option<char>,
    pub up: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Ceil {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
    pub y: f64,
    pub c: f64,
}

/// A door in the plan (doors.js registers it).
#[derive(Clone, Copy, Debug)]
pub struct DoorSpec {
    pub id: usize,
    pub u: f64,
    pub v: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub ax: char,
    pub hinge: f64,
    pub swing: f64,
    pub kind: &'static str,
    pub c: f64,
    pub out: Option<f64>,
    pub horizontal: bool,
    pub locked: bool,
    pub gate: bool,
}

/// A piece of furniture (furniture.js recipe k) with its options.
#[derive(Clone, Debug)]
pub struct Piece {
    pub k: &'static str,
    pub u: f64,
    pub v: f64,
    pub y: f64,
    pub yaw: f64,
    pub o: Vec<(&'static str, P)>,
}

/// A furniture or stair-underside collider.
#[derive(Clone, Copy, Debug)]
pub struct SolidBox {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
    pub y0: f64,
    pub y1: f64,
}

/// A building's plan.
#[derive(Clone, Debug)]
pub struct Plan {
    pub t: &'static str,
    pub h: f64,
    pub walls: Vec<Wall>,
    pub floors: Vec<Floor>,
    pub ceils: Vec<Ceil>,
    pub doors: Vec<DoorSpec>,
    pub furn: Vec<Piece>,
    pub solid: Vec<SolidBox>,
    pub lights: Vec<[f64; 3]>,
    pub key: String,
}

fn door(
    u: f64,
    v: f64,
    y: f64,
    w: f64,
    h: f64,
    hinge: f64,
    swing: f64,
    kind: &'static str,
    c: f64,
    out: Option<f64>,
) -> DoorSpec {
    DoorSpec {
        id: 0,
        u,
        v,
        y,
        w,
        h,
        ax: 'u',
        hinge,
        swing,
        kind,
        c,
        out,
        horizontal: false,
        locked: false,
        gate: false,
    }
}
const fn op(a: f64, b: f64, lo: f64, hi: f64) -> Open {
    Open { a, b, lo, hi }
}

impl Plan {
    fn new(t: &'static str) -> Plan {
        Plan {
            t,
            h: 3.0,
            walls: Vec::new(),
            floors: Vec::new(),
            ceils: Vec::new(),
            doors: Vec::new(),
            furn: Vec::new(),
            solid: Vec::new(),
            lights: Vec::new(),
            key: String::new(),
        }
    }

    /// `wall(ax, c0, t, a0, a1, y0, y1, c, open, skip)`: a wall along u or v with its openings cut out.
    fn wall(
        &mut self,
        ax: char,
        c0: f64,
        t: f64,
        a0: f64,
        a1: f64,
        y0: f64,
        y1: f64,
        c: f64,
        open: &[Open],
        skip: u32,
    ) {
        let mut ops: Vec<Open> = open.iter().copied().filter(|o| o.b > a0 && o.a < a1).collect();
        v8_sort(&mut ops, |p, q| p.a - q.a);
        let inside = if skip & 8 != 0 || skip & 32 != 0 {
            -1
        } else if skip & 4 != 0 || skip & 16 != 0 {
            1
        } else {
            0
        };
        let mut put = |a: f64, b: f64, lo: f64, hi: f64, win: Option<Open>| {
            if b - a < 0.005 || hi - lo < 0.005 {
                return;
            }
            let (u0, u1, v0, v1) = if ax == 'u' { (a, b, c0, c0 + t) } else { (c0, c0 + t, a, b) };
            self.walls.push(Wall { u0, u1, v0, v1, y0: lo, y1: hi, c, skip, win, inside, rail: false, hide: false });
        };
        let mut cur = a0;
        for o in &ops {
            let a = max(a0, o.a);
            let b = min(a1, o.b);
            put(cur, a, y0, y1, None);
            put(a, b, y0, o.lo, if o.lo > y0 + 0.05 && inside != 0 { Some(*o) } else { None });
            put(a, b, o.hi, y1, None);
            cur = max(cur, b);
        }
        put(cur, a1, y0, y1, None);
    }
    fn floor(&mut self, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, c: f64, kind: &'static str) {
        self.floors.push(Floor { u0, u1, v0, v1, y, c, kind, ry: None, ax: None, up: None });
    }
    fn ceil(&mut self, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, c: f64) {
        self.ceils.push(Ceil { u0, u1, v0, v1, y, c });
    }
    fn door(&mut self, mut d: DoorSpec) {
        d.id = self.doors.len();
        self.doors.push(d);
    }
    /// `put(k, u, v, y, yaw, o, sz)`: a piece of furniture; with a size [w, d, h] also a collider.
    fn put(
        &mut self,
        k: &'static str,
        u: f64,
        v: f64,
        y: f64,
        yaw: f64,
        o: Vec<(&'static str, P)>,
        sz: Option<[f64; 3]>,
    ) {
        self.furn.push(Piece { k, u, v, y, yaw, o });
        if let Some(sz) = sz {
            let c = cos(yaw).abs();
            let s = sin(yaw).abs();
            let hu = (sz[0] * c + sz[1] * s) / 2.0;
            let hv = (sz[0] * s + sz[1] * c) / 2.0;
            self.solid.push(SolidBox { u0: u - hu, u1: u + hu, v0: v - hv, v1: v + hv, y0: y - 0.1, y1: y + sz[2] });
        }
    }
    /// `stair(ax, a0, a1, b0, b1, y0, y1, up, c)`: a ramp floor and stepped colliders under it.
    fn stair(&mut self, ax: char, a0: f64, a1: f64, b0: f64, b1: f64, y0: f64, y1: f64, up: f64, c: f64) {
        let (u0, u1, v0, v1) = if ax == 'v' { (b0, b1, a0, a1) } else { (a0, a1, b0, b1) };
        self.floors.push(Floor {
            u0,
            u1,
            v0,
            v1,
            y: y1,
            c,
            kind: "stair",
            ry: Some(if up > 0.0 { [y0, y1] } else { [y1, y0] }),
            ax: Some(ax),
            up: Some(up),
        });
        let l = a1 - a0;
        let n = max(1.0, (l / 0.5).ceil()) as usize;
        let nf = n as f64;
        for k in 0..n {
            let kf = k as f64;
            let s0 = a0 + kf * l / nf;
            let s1 = a0 + (kf + 1.0) * l / nf;
            let low_y = if up > 0.0 { y0 + (y1 - y0) * (s0 - a0) / l } else { y0 + (y1 - y0) * (a1 - s1) / l };
            let top = low_y - 0.35;
            if top <= y0 + 0.05 {
                continue;
            }
            self.solid.push(if ax == 'v' {
                SolidBox { u0: b0, u1: b1, v0: s0, v1: s1, y0: y0 - 0.1, y1: top }
            } else {
                SolidBox { u0: s0, u1: s1, v0: b0, v1: b1, y0: y0 - 0.1, y1: top }
            });
        }
    }
    fn rail(&mut self, u0: f64, u1: f64, v0: f64, v1: f64, y: f64) {
        self.walls.push(Wall {
            u0,
            u1,
            v0,
            v1,
            y0: y,
            y1: y + 0.95,
            c: 5913124.0,
            skip: 0,
            win: None,
            inside: 0,
            rail: true,
            hide: false,
        });
    }
}

fn slab_with_hole(p: &mut Plan, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, hole: [f64; 4], c: f64, under: f64) {
    let [hu0, hu1, hv0, hv1] = hole;
    for [a, b, pp, q] in [[u0, hu0, v0, v1], [hu1, u1, v0, v1], [hu0, hu1, v0, hv0], [hu0, hu1, hv1, v1]] {
        if b - a > 0.02 && q - pp > 0.02 {
            p.floor(a, b, pp, q, y, c, "slab");
            p.ceil(a, b, pp, q, y - 0.2, under);
        }
    }
}

/// `face(u, v, tu, tv)`: the yaw that turns a piece's front toward (tu, tv).
fn face(u: f64, v: f64, tu: f64, tv: f64) -> f64 {
    atan2(tu - u, tv - v)
}
fn n(k: &'static str, v: f64) -> (&'static str, P) {
    (k, P::N(v))
}

struct LivingOpt {
    fire_side: f64,
    sideboard: bool,
    sb_u: Option<f64>,
    tv: bool,
    tv_back: bool,
}

fn living_room(p: &mut Plan, r: &mut Mulberry32, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, opt: LivingOpt) {
    let cu = (u0 + u1) / 2.0;
    let cv = (v0 + v1) / 2.0;
    let w = u1 - u0;
    let d = v1 - v0;
    let fire_on = opt.fire_side;
    let fu = if fire_on < 0.0 { u0 + 0.25 } else { u1 - 0.25 };
    let fy = if fire_on < 0.0 { PI / 2.0 } else { -PI / 2.0 };
    let tile = pick(r, &[0x8a6a4a, 0x6a7a5a, 0xa08a6a, 0x5a4a3a]);
    p.put("fireplace", fu, cv, y, fy, vec![n("tile", tile)], Some([1.5, 0.45, 1.2]));
    let sofa_u = if fire_on < 0.0 { min(u1 - 0.6, u0 + 2.9) } else { max(u0 + 0.6, u1 - 2.9) };
    let fab = pick(r, &[0x7a5a3a, 0x5a6a3a, 0xa0703a, 0x8a3a2a, 0x6a5a6a, 0xb08a4a]);
    if w > 3.2 {
        p.put(
            "sofa",
            sofa_u,
            cv,
            y,
            -fy,
            vec![n("c", fab), n("w", min(2.0, d - 1.4))],
            Some([min(2.0, d - 1.4), 0.85, 0.85]),
        );
    }
    let mu = (fu + sofa_u) / 2.0;
    let a1v = min(v1 - 0.5, cv + d * 0.33);
    let a2v = max(v0 + 0.5, cv - d * 0.33);
    let sb = opt.sideboard && w > 3.4 && d > 3.6;
    p.put("armchair", mu, a1v, y, face(mu, a1v, mu, cv), vec![n("c", fab)], Some([0.8, 0.8, 0.85]));
    if d > 3.0 && !sb {
        let c = pick(r, &[0x6a4a2a, 0x4a5a3a, 0x7a6a4a]);
        p.put("armchair", mu, a2v, y, face(mu, a2v, mu, cv), vec![n("c", c)], Some([0.8, 0.8, 0.85]));
    }
    let rc = pick(r, &[0x8a3a2a, 0x3a5a6a, 0xa07a3a, 0x5a3a5a]);
    p.put(
        "rug",
        (fu + sofa_u) / 2.0,
        cv,
        y,
        0.0,
        vec![n("w", min(2.4, (sofa_u - fu).abs() - 0.6)), n("d", min(2.6, d - 1.0)), n("c", rc)],
        None,
    );
    p.put(
        "coffeeTable",
        (fu + sofa_u) / 2.0 + (if fire_on < 0.0 { 0.2 } else { -0.2 }),
        cv,
        y,
        PI / 2.0,
        vec![],
        Some([1.0, 0.5, 0.45]),
    );
    if opt.tv {
        let tu = if fire_on < 0.0 { u1 - 0.45 } else { u0 + 0.45 };
        let tv = if opt.tv_back { v0 + 0.45 } else { v1 - 0.5 };
        p.put("tv", tu, tv, y, face(tu, tv, mu, cv), vec![], Some([0.75, 0.55, 1.1]));
    }
    if sb {
        let c = pick(r, &[0x5a3a20, 0x6a4a2a, 0x4a3018]);
        p.put("sideboard", opt.sb_u.unwrap_or(cu), v0 + 0.3, y, 0.0, vec![n("c", c)], Some([1.6, 0.45, 0.85]));
    }
    let shade = pick(r, &[0xe0c080, 0xd09060, 0xe8d8b0]);
    p.put(
        "lamp",
        fu + (if fire_on < 0.0 { 0.35 } else { -0.35 }),
        min(v1 - 0.4, cv + 1.1),
        y,
        0.0,
        vec![n("shade", shade)],
        None,
    );
    p.lights.push([cu, y + 2.0, cv]);
}

fn kitchen(p: &mut Plan, r: &mut Mulberry32, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, back_v: f64) {
    let w = u1 - u0;
    let vv = if back_v < 0.0 { v0 + 0.3 } else { v1 - 0.3 };
    let yaw = if back_v < 0.0 { 0.0 } else { PI };
    let unit_c = pick(r, &[0xe8e0c0, 0x8a6a3a, 0xc8a050, 0x6a7a4a, 0xd8d0c0]);
    let run_w = max(1.2, w - 0.9);
    let top = pick(r, &[0xd8c8a0, 0x8a7a6a, 0xc0b8a8]);
    p.put(
        "kitchenRun",
        u0 + run_w / 2.0 + 0.05,
        vv,
        y,
        yaw,
        vec![n("w", run_w), n("c", unit_c), n("top", top), n("cooker", 0.25), n("sink", 0.7)],
        Some([run_w, 0.6, 0.92]),
    );
    p.put("fridge", u1 - 0.38, vv, y, yaw, vec![], Some([0.6, 0.6, 1.45]));
    if v1 - v0 > 2.4 && w > 2.2 {
        let c = pick(r, &[0xd0c0a0, 0x8a6a4a, 0xe0d8c8]);
        p.put(
            "kitchenTable",
            (u0 + u1) / 2.0 - 0.2,
            (v0 + v1) / 2.0 + (if back_v < 0.0 { 0.35 } else { -0.35 }),
            y,
            0.0,
            vec![n("c", c)],
            Some([1.1, 0.75, 0.75]),
        );
    }
    p.lights.push([(u0 + u1) / 2.0, y + 2.0, (v0 + v1) / 2.0]);
}

struct BedOpt {
    side: f64,
    double: bool,
    wardrobe: bool,
    ward_v: Option<f64>,
    dresser: bool,
}

fn bedroom(p: &mut Plan, r: &mut Mulberry32, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, opt: BedOpt) {
    let cv = (v0 + v1) / 2.0;
    let d = v1 - v0;
    let side = opt.side;
    let bu = if side < 0.0 { u0 + 1.1 } else { u1 - 1.1 };
    let yaw = if side < 0.0 { PI / 2.0 } else { -PI / 2.0 };
    let dbl = opt.double && d > 2.6;
    let cover = pick(r, &[0x8a5a7a, 0x5a7a8a, 0xc0905a, 0x7a8a5a, 0xa04a3a, 0xd8c8a0]);
    p.put(
        "bed",
        bu,
        cv,
        y,
        yaw,
        vec![n("w", if dbl { 1.4 } else { 0.95 }), n("c", cover)],
        Some([if dbl { 1.4 } else { 0.95 }, 2.05, 0.6]),
    );
    let hu = if side < 0.0 { u0 + 0.25 } else { u1 - 0.25 };
    let sides: &[f64] = if dbl { &[-1.0, 1.0] } else { &[1.0] };
    for &s in sides {
        p.put("bedside", hu, cv + s * (if dbl { 1.0 } else { 0.75 }), y, yaw, vec![], Some([0.45, 0.4, 0.55]));
    }
    if opt.wardrobe {
        let wu = if side < 0.0 { min(u1 - 0.45, u0 + 3.4) } else { max(u0 + 0.45, u1 - 3.4) };
        let c = pick(r, &[0x6a4a2a, 0x8a6a40, 0xd8d0c0]);
        let wy = if opt.ward_v.is_some_and(|wv| wv > cv) { PI } else { 0.0 };
        p.put("wardrobe", wu, opt.ward_v.unwrap_or(v0 + 0.33), y, wy, vec![n("c", c)], Some([1.1, 0.6, 1.95]));
    }
    if opt.dresser {
        p.put("dresser", (u0 + u1) / 2.0 + side * -0.4, v1 - 0.28, y, PI, vec![], Some([1.0, 0.45, 0.8]));
    }
    p.lights.push([(u0 + u1) / 2.0, y + 2.0, cv]);
}

fn bathroom(p: &mut Plan, r: &mut Mulberry32, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, back_v: f64, bath: bool) {
    let vv = if back_v < 0.0 { v0 + 0.4 } else { v1 - 0.4 };
    let yaw = if back_v < 0.0 { 0.0 } else { PI };
    let suite = pick(r, &[0xe8e8e0, 0xa8c0a0, 0xe0c8b0, 0x9ab0b8]);
    let b = if bath { 1.7 } else { 0.0 };
    if bath {
        p.put("bath", u0 + 0.85, vv, y, yaw, vec![n("c", suite)], Some([1.7, 0.75, 0.55]));
    }
    p.put(
        "toilet",
        min(u1 - 0.4, u0 + b + 0.35),
        vv - (if back_v < 0.0 { 0.05 } else { -0.05 }),
        y,
        yaw,
        vec![n("c", suite)],
        Some([0.4, 0.65, 0.8]),
    );
    if u1 - u0 > b + 1.2 {
        p.put(
            "basin",
            min(u1 - 0.35, u0 + b + 1.05),
            vv - (if back_v < 0.0 { 0.1 } else { -0.1 }),
            y,
            yaw,
            vec![n("c", suite)],
            Some([0.55, 0.45, 0.85]),
        );
    }
}

/// One window of a row: centre, sill, head, half width, storey.
#[derive(Clone, Copy, Debug)]
struct Win {
    c: f64,
    y0: f64,
    y1: f64,
    hw: f64,
    f: usize,
}

#[derive(Clone, Copy)]
struct WinOpt {
    spacing: f64,
    w: f64,
    h: f64,
    sill: f64,
    skip: Option<f64>,
    sides: bool,
}
const WIN: WinOpt = WinOpt { spacing: 0.0, w: 0.0, h: 0.0, sill: 0.0, skip: None, sides: true };

/// `winRow`: window rows exactly as models.js windowsZ lays them out (0 in an option = the JS default).
fn win_row(x0: f64, x1: f64, floors: usize, fh: f64, opt: WinOpt) -> Vec<Win> {
    let n = max(1.0, ((x1 - x0) / or(opt.spacing, 2.7)).floor());
    let ww = or(opt.w, 1.0);
    let wh = or(opt.h, 1.25);
    let mut out = Vec::new();
    for f in 0..floors {
        for i in 0..n as usize {
            let cx = x0 + (i as f64 + 0.5) * (x1 - x0) / n;
            if let Some(sk) = opt.skip
                && f == 0
                && (cx - sk).abs() < 1.3
            {
                continue;
            }
            let y0 = f as f64 * fh + or(opt.sill, 0.95);
            out.push(Win { c: cx, y0, y1: y0 + wh, hw: ww / 2.0, f });
        }
    }
    out
}

struct Wins {
    front: Vec<Win>,
    back: Vec<Win>,
    right: Vec<Win>,
    left: Vec<Win>,
}

fn around_wins(w: f64, d: f64, floors: usize, fh: f64, opt: WinOpt) -> Wins {
    let front = win_row(-w / 2.0 + 0.6, w / 2.0 - 0.6, floors, fh, opt);
    let back: Vec<Win> = win_row(-w / 2.0 + 0.6, w / 2.0 - 0.6, floors, fh, WinOpt { skip: None, ..opt })
        .into_iter()
        .map(|o| Win { c: -o.c, ..o })
        .collect();
    let side = if !opt.sides || d <= 5.0 {
        Vec::new()
    } else {
        win_row(-d / 2.0 + 1.0, d / 2.0 - 1.0, floors, fh, WinOpt { skip: None, spacing: 3.4, ..opt })
    };
    Wins { front, back, right: side.iter().map(|o| Win { c: -o.c, ..*o }).collect(), left: side }
}

fn as_open(ws: &[Win], f: usize) -> Vec<Open> {
    ws.iter().filter(|o| o.f == f).map(|o| op(o.c - o.hw, o.c + o.hw, o.y0, o.y1)).collect()
}

fn shell_walls(
    p: &mut Plan,
    w: f64,
    d: f64,
    floors: usize,
    fh: f64,
    h: f64,
    wins: &Wins,
    doors_front: &[Open],
    c: f64,
    c_up: Option<&[f64]>,
) {
    for f in 0..floors {
        let y0 = if f == 0 { -0.3 } else { f as f64 * fh };
        let y1 = if f == floors - 1 { h } else { (f + 1) as f64 * fh };
        let wc = if f == 0 { c } else { c_up.and_then(|u| u.get(f - 1).copied()).filter(|&v| v != 0.0).unwrap_or(c) };
        let mut fr = as_open(&wins.front, f);
        if f == 0 {
            fr.extend_from_slice(doors_front);
        }
        p.wall('u', d / 2.0 - T, T, -w / 2.0, w / 2.0, y0, y1, wc, &fr, 8);
        p.wall('u', -d / 2.0, T, -w / 2.0, w / 2.0, y0, y1, wc, &as_open(&wins.back, f), 4);
        p.wall('v', w / 2.0 - T, T, -d / 2.0 + T, d / 2.0 - T, y0, y1, wc, &as_open(&wins.right, f), 32);
        p.wall('v', -w / 2.0, T, -d / 2.0 + T, d / 2.0 - T, y0, y1, wc, &as_open(&wins.left, f), 16);
    }
}

/// A height function for the front steps (the ground in front of the door).
pub type Hf<'a> = Option<&'a mut dyn FnMut(f64, f64) -> f64>;

fn front_steps(p: &mut Plan, u: f64, w: f64, d: f64, hf: &mut Hf, it: &Item) {
    p.floor(u - w / 2.0 - 0.25, u + w / 2.0 + 0.25, d / 2.0 - T - 0.02, d / 2.0 + 0.85, 0.0, 10130826.0, "step");
    let Some(hf) = hf else { return };
    let yaw = yaw_of(it);
    let c = cos(yaw);
    let s = sin(yaw);
    let v = d / 2.0 + 1.4;
    let g = hf(it.x + c * u + s * v, it.z - s * u + c * v) - it.num("y");
    if g < -0.35 && g > -4.0 {
        let l = -g / 0.62;
        p.stair(
            'v',
            d / 2.0 + 0.85,
            d / 2.0 + 0.85 + l,
            u - w / 2.0 - 0.1,
            u + w / 2.0 + 0.1,
            g,
            0.0,
            -1.0,
            10130826.0,
        );
        let k = p.floors.len() - 1;
        p.floors[k].kind = "steps";
    }
}

fn house_plan(it: &Item, hf: &mut Hf) -> Plan {
    let mut p = Plan::new(it.t);
    let mut r = Mulberry32::world(to_int32(seed_of(it)) ^ 0x51ed);
    let cot = it.t == "cottage";
    let w = it.num("w");
    let d = it.num("d");
    let fl = if cot { 1 } else { it.num("floors") as usize };
    let fh = if cot { 2.6 } else { 2.8 };
    let h = if cot { 2.6 } else { fl as f64 * fh };
    let y = LIFT;
    let dx = door_u(it);
    let dw = if cot { 0.9 } else { 1.0 };
    let dh = if cot { 1.95 } else { 2.1 };
    p.h = h;
    let wins = if cot {
        around_wins(w, d, 1, 2.6, WinOpt { skip: Some(dx), w: 0.8, h: 0.95, sill: 0.9, spacing: 2.3, sides: false })
    } else {
        around_wins(w, d, fl, fh, WinOpt { skip: Some(dx), ..WIN })
    };
    let paper = [pick(&mut r, &WALLPAPER), pick(&mut r, &WALLPAPER), pick(&mut r, &WALLPAPER)];
    shell_walls(
        &mut p,
        w,
        d,
        fl,
        fh,
        h,
        &wins,
        &[op(dx - dw / 2.0, dx + dw / 2.0, -0.3, dh)],
        paper[0],
        Some(&[paper[1]]),
    );
    let dc = {
        let v = it.num("door");
        if v.is_nan() { 3103290.0 } else { v }
    };
    p.door(door(
        dx,
        d / 2.0 - T / 2.0,
        0.0,
        dw,
        dh,
        if hash01(it.num("seed"), 3.0) < 0.5 { -1.0 } else { 1.0 },
        -1.0,
        "house",
        dc,
        Some(1.0),
    ));
    front_steps(&mut p, dx, dw, d, hf, it);
    let (iu0, iu1, iv0, iv1) = (-w / 2.0 + T, w / 2.0 - T, -d / 2.0 + T, d / 2.0 - T);
    let carpet = pick(&mut r, &CARPET);
    let lino = pick(&mut r, &LINO);
    if fl >= 2 {
        let s = if dx > 0.0 { -1.0 } else { 1.0 };
        let su0 = if s > 0.0 { iu1 - 0.9 } else { iu0 };
        let su1 = if s > 0.0 { iu1 } else { iu0 + 0.9 };
        let rise = fh - y;
        let run = rise / STAIR_TAN;
        let sv1 = iv1 - 0.2;
        let sv0 = sv1 - run;
        let ru0 = if s > 0.0 { iu0 } else { su1 };
        let ru1 = if s > 0.0 { su0 } else { iu1 };
        let vk = iv0 + min(2.7, (iv1 - iv0) * 0.42);
        p.floor(ru0, ru1, vk, iv1, y, carpet, "floor");
        p.floor(su0, su1, sv1, iv1, y, carpet, "floor");
        p.floor(su0, su1, iv0, sv0, y, carpet, "floor");
        p.floor(ru0, ru1, iv0, vk, y, lino, "lino");
        p.stair('v', sv0, sv1, su0, su1, y, fh, -1.0, 6965808.0);
        let mid = (ru0 + ru1) / 2.0 + s * 0.6;
        p.wall(
            'u',
            vk - 0.06,
            0.12,
            ru0,
            ru1,
            -0.3,
            fh - 0.2,
            paper[2],
            &[op((ru0 + ru1) / 2.0 + s * 0.6 - 0.45, (ru0 + ru1) / 2.0 + s * 0.6 + 0.45, -0.3, 2.05)],
            0,
        );
        p.door(DoorSpec { v: vk, y, ..door(mid, 0.0, 0.0, 0.9, 1.78, s, 1.0, "inner", 14209208.0, None) });
        p.wall(
            'v',
            if s > 0.0 { su0 - 0.08 } else { su1 },
            0.08,
            sv0 + 0.4,
            sv1 - 1.0,
            -0.3,
            0.9 + y,
            8018490.0,
            &[],
            0,
        );
        let sc = pick(&mut r, &CARPET);
        slab_with_hole(&mut p, iu0, iu1, iv0, iv1, fh, [su0, su1, sv0, sv1], sc, CEIL);
        p.rail(if s > 0.0 { su0 - 0.06 } else { su1 }, if s > 0.0 { su0 } else { su1 + 0.06 }, sv0, sv1, fh);
        p.rail(su0, su1, sv1, sv1 + 0.06, fh);
        living_room(
            &mut p,
            &mut r,
            ru0,
            ru1,
            vk + 0.06,
            iv1,
            y,
            LivingOpt {
                fire_side: -s,
                sideboard: true,
                sb_u: Some((ru0 + ru1) / 2.0 - s * 1.1),
                tv: true,
                tv_back: false,
            },
        );
        kitchen(&mut p, &mut r, ru0, ru1, iv0, vk - 0.06, y, -1.0);
        let vp = iv0 + max(2.3, (iv1 - iv0) * 0.42);
        p.wall(
            'u',
            vp - 0.06,
            0.12,
            ru0,
            ru1,
            fh,
            h,
            paper[1],
            &[op(
                if s > 0.0 { ru1 - 1.1 } else { ru0 + 0.2 },
                if s > 0.0 { ru1 - 0.2 } else { ru0 + 1.1 },
                fh,
                fh + 1.95,
            )],
            0,
        );
        p.door(DoorSpec {
            v: vp,
            y: fh,
            ..door(
                if s > 0.0 { ru1 - 0.65 } else { ru0 + 0.65 },
                0.0,
                0.0,
                0.9,
                1.95,
                -s,
                1.0,
                "inner",
                14209208.0,
                None,
            )
        });
        bedroom(
            &mut p,
            &mut r,
            ru0,
            ru1,
            vp + 0.06,
            iv1,
            fh,
            BedOpt { side: -s, double: true, wardrobe: true, ward_v: Some(vp + 0.4), dresser: true },
        );
        if ru1 - ru0 < 5.6 {
            bathroom(&mut p, &mut r, ru0, ru1, iv0, vp - 0.06, fh, -1.0, true);
        } else {
            bedroom(
                &mut p,
                &mut r,
                ru0,
                (ru0 + ru1) / 2.0,
                iv0,
                vp - 0.06,
                fh,
                BedOpt { side: -1.0, double: false, wardrobe: false, ward_v: None, dresser: false },
            );
            bathroom(&mut p, &mut r, (ru0 + ru1) / 2.0 + 0.1, ru1, iv0, vp - 0.06, fh, -1.0, true);
            p.wall(
                'v',
                (ru0 + ru1) / 2.0 - 0.02,
                0.12,
                iv0,
                vp - 0.06,
                fh,
                h,
                paper[2],
                &[op(vp - 1.2, vp - 0.3, fh, fh + 1.95)],
                0,
            );
        }
        p.ceil(iu0, iu1, iv0, iv1, h - 0.02, CEIL);
        p.lights.push([(su0 + su1) / 2.0, fh + 2.2, sv0 - 0.4]);
    } else {
        let vk = iv0 + min(2.9, (iv1 - iv0) * 0.5);
        let ceil = h - 0.04;
        p.floor(iu0, iu1, vk, iv1, y, carpet, "floor");
        p.floor(iu0, 0.0, iv0, vk, y, lino, "lino");
        let c2 = pick(&mut r, &CARPET);
        p.floor(0.0, iu1, iv0, vk, y, c2, "floor");
        let (gk, gb) = (-1.0, 1.0);
        p.wall(
            'u',
            vk - 0.06,
            0.12,
            iu0,
            iu1,
            -0.3,
            ceil,
            paper[2],
            &[
                op(gk - 0.45, gk + 0.45, -0.3, min(1.95, ceil - 0.2)),
                op(gb - 0.45, gb + 0.45, -0.3, min(1.95, ceil - 0.2)),
            ],
            0,
        );
        p.wall('v', -0.06, 0.12, iv0, vk - 0.06, -0.3, ceil, paper[1], &[], 0);
        p.door(DoorSpec {
            v: vk,
            y,
            ..door(gb, 0.0, 0.0, 0.9, min(1.95, ceil - 0.2) - y, 1.0, -1.0, "inner", 14209208.0, None)
        });
        living_room(
            &mut p,
            &mut r,
            iu0,
            iu1,
            vk + 0.06,
            iv1,
            y,
            LivingOpt {
                fire_side: if dx > 0.0 { -1.0 } else { 1.0 },
                sideboard: false,
                sb_u: None,
                tv: true,
                tv_back: true,
            },
        );
        kitchen(&mut p, &mut r, iu0, -0.06, iv0, vk - 0.06, y, -1.0);
        bedroom(
            &mut p,
            &mut r,
            0.06,
            iu1,
            iv0,
            vk - 0.06,
            y,
            BedOpt { side: 1.0, double: iu1 > 2.0, wardrobe: false, ward_v: None, dresser: false },
        );
        p.ceil(iu0, iu1, iv0, iv1, ceil, CEIL);
    }
    p
}

fn terrace_plan(it: &Item, hf: &mut Hf) -> Plan {
    let mut p = Plan::new("terrace");
    let mut r = Mulberry32::world(to_int32(seed_of(it)) ^ 0x7e11);
    let nu = it.num("units") as usize;
    let itw = it.num("w");
    let uw = itw / nu as f64;
    let d = it.num("d");
    let fl = it.num("floors") as usize;
    let fh = 3.0;
    let h = fl as f64 * fh;
    let y = LIFT;
    p.h = h;
    for i in 0..nu {
        let x = -itw / 2.0 + uw * (i as f64 + 0.5);
        let shop = shop_unit(it, i);
        let paper = [pick(&mut r, &WALLPAPER), pick(&mut r, &WALLPAPER)];
        let iu0 = x - uw / 2.0 + (if i == 0 { T } else { 0.08 });
        let iu1 = x + uw / 2.0 - (if i == nu - 1 { T } else { 0.08 });
        let iv0 = -d / 2.0 + T;
        let iv1 = d / 2.0 - T;
        let d_u = if shop { x + uw / 2.0 - 0.85 } else { x + uw / 2.0 - 1.1 };
        let d_w = if shop { 0.9 } else { 1.0 };
        let d_h = if shop { 2.2 } else { 2.1 };
        let front: Vec<Open> = if shop {
            vec![op(x - uw / 2.0 + 0.3, x + uw / 2.0 - 1.5, 0.5, 2.5)]
        } else {
            win_row(x - uw / 2.0 + 0.4, x + uw / 2.0 - 1.8, 1, fh, WIN)
                .iter()
                .map(|o| op(o.c - o.hw, o.c + o.hw, o.y0, o.y1))
                .collect()
        };
        let up: Vec<Open> =
            win_row(x - uw / 2.0 + 0.4, x + uw / 2.0 - 0.4, fl - 1, fh, WinOpt { sill: fh + 0.9, spacing: 2.4, ..WIN })
                .iter()
                .filter(|o| o.f == 0)
                .map(|o| op(o.c - o.hw, o.c + o.hw, o.y0, o.y1))
                .collect();
        let back: Vec<Win> = win_row(-uw / 2.0 + 0.4, uw / 2.0 - 0.4, fl, fh, WinOpt { spacing: 2.6, ..WIN })
            .into_iter()
            .map(|o| Win { c: x - o.c, ..o })
            .collect();
        for f in 0..min(fl as f64, 2.0) as usize {
            let y0 = if f == 0 { -0.3 } else { fh };
            let y1 = if f == 0 { fh } else { 2.0 * fh };
            let wc = paper[f];
            let fr: Vec<Open> = if f == 0 {
                let mut a = front.clone();
                a.push(op(d_u - d_w / 2.0, d_u + d_w / 2.0, -0.3, d_h));
                a
            } else {
                up.clone()
            };
            p.wall('u', d / 2.0 - T, T, x - uw / 2.0, x + uw / 2.0, y0, y1, wc, &fr, 8);
            p.wall('u', -d / 2.0, T, x - uw / 2.0, x + uw / 2.0, y0, y1, wc, &as_open(&back, f), 4);
            if i == 0 {
                p.wall('v', -itw / 2.0, T, iv0, iv1, y0, y1, wc, &[], 16);
            }
            if i == nu - 1 {
                p.wall('v', itw / 2.0 - T, T, iv0, iv1, y0, y1, wc, &[], 32);
            }
            if i > 0 {
                p.wall('v', x - uw / 2.0 - 0.08, 0.16, iv0, iv1, y0, y1, wc, &[], 0);
            }
        }
        if fl > 2 {
            p.walls.push(Wall {
                u0: x - uw / 2.0,
                u1: x + uw / 2.0,
                v0: -d / 2.0,
                v1: d / 2.0,
                y0: 2.0 * fh,
                y1: h,
                c: 13421772.0,
                skip: 63,
                win: None,
                inside: 0,
                rail: false,
                hide: true,
            });
        }
        p.door(door(
            d_u,
            d / 2.0 - T / 2.0,
            0.0,
            d_w,
            d_h,
            1.0,
            -1.0,
            if shop { "shop" } else { "house" },
            if shop { 3815994.0 } else { 3103290.0 },
            Some(1.0),
        ));
        front_steps(&mut p, d_u, d_w, d, hf, it);
        let rise = fh - y;
        let run = rise / STAIR_TAN;
        let su1 = iu1 - 0.2;
        let su0 = max(iu0 + 0.3, su1 - run);
        let sv0 = iv0;
        let sv1 = iv0 + 0.9;
        p.stair('u', su0, su1, sv0, sv1, y, fh, -1.0, 6965808.0);
        let vp = iv0 + 2.3;
        p.wall('u', vp, 0.12, iu0, iu1, -0.3, fh - 0.2, paper[0], &[op(iu1 - 1.3, iu1 - 0.4, -0.3, 2.05)], 0);
        p.door(DoorSpec {
            v: vp + 0.06,
            y,
            ..door(iu1 - 0.85, 0.0, 0.0, 0.9, 1.78, 1.0, 1.0, "inner", 14209208.0, None)
        });
        let fc = if shop { pick(&mut r, &LINO) } else { pick(&mut r, &CARPET) };
        p.floor(iu0, iu1, vp, iv1, y, fc, if shop { "lino" } else { "floor" });
        let l1 = pick(&mut r, &LINO);
        p.floor(iu0, iu1, sv1, vp, y, l1, "lino");
        let l2 = pick(&mut r, &LINO);
        p.floor(iu0, su0, sv0, sv1, y, l2, "lino");
        let sc = pick(&mut r, &CARPET);
        slab_with_hole(&mut p, iu0, iu1, iv0, iv1, fh, [su0, su1, sv0, sv1], sc, CEIL);
        p.rail(su0, su1, sv1, sv1 + 0.06, fh);
        p.ceil(iu0, iu1, iv0, iv1, 2.0 * fh - 0.02, CEIL);
        if shop {
            shop_fit(&mut p, &mut r, shop_kind(it, i), iu0, iu1, vp + 0.06, iv1, y);
        } else {
            living_room(
                &mut p,
                &mut r,
                iu0,
                iu1,
                vp + 0.06,
                iv1,
                y,
                LivingOpt { fire_side: -1.0, sideboard: true, sb_u: None, tv: true, tv_back: false },
            );
        }
        kitchen(&mut p, &mut r, iu0, iu1 - 1.5, sv1 + 0.05, vp - 0.06, y, 1.0);
        p.wall('u', vp, 0.12, iu0, iu1, fh, 2.0 * fh, paper[1], &[op(iu1 - 1.1, iu1 - 0.2, fh, fh + 1.95)], 0);
        bedroom(
            &mut p,
            &mut r,
            iu0,
            iu1,
            vp + 0.06,
            iv1,
            fh,
            BedOpt { side: -1.0, double: true, wardrobe: true, ward_v: Some(vp + 0.4), dresser: false },
        );
        bathroom(&mut p, &mut r, iu0, iu1 - 1.3, sv1 + 0.05, vp - 0.06, fh, 1.0, false);
    }
    p
}

fn shop_fit(p: &mut Plan, r: &mut Mulberry32, kind: &'static str, u0: f64, u1: f64, v0: f64, v1: f64, y: f64) {
    let cv = v0 + 1.0;
    let c_len = max(1.2, (u1 - u0) - 1.6);
    let c = pick(r, &[0x6a4a2a, 0x8a6a40, 0x4a5a6a]);
    p.put(
        "counter",
        u0 + c_len / 2.0,
        cv,
        y,
        0.0,
        vec![n("w", c_len), n("c", c), ("till", P::B(kind != "cafe" && kind != "pub"))],
        Some([c_len, 0.6, 0.95]),
    );
    let sw = max(1.0, min(2.4, v1 - v0 - 2.6));
    p.put(
        "shelves",
        u0 + 0.22,
        cv + 0.8 + sw / 2.0,
        y,
        PI / 2.0,
        vec![n("w", sw), ("goods", P::S(kind))],
        Some([sw, 0.4, 2.0]),
    );
    p.put(
        "shelves",
        u0 + c_len / 2.0,
        v0 + 0.22,
        y,
        0.0,
        vec![n("w", c_len), ("goods", P::S(kind)), ("low", P::B(true))],
        Some([c_len, 0.4, 1.8]),
    );
    if kind == "grocer" {
        p.put("vegCrates", (u0 + u1) / 2.0 - 0.3, v1 - 0.5, y, PI, vec![], Some([1.4, 0.6, 0.8]));
        p.put("freezer", u0 + 1.3, cv + 1.4, y, 0.0, vec![], Some([1.2, 0.7, 0.85]));
    }
    if kind == "newsagent" {
        p.put("newsRack", u1 - 0.3, (v0 + v1) / 2.0 + 0.3, y, -PI / 2.0, vec![], Some([1.4, 0.5, 1.4]));
        p.put("sweetJars", u0 + 0.6, cv, y + 0.95, 0.0, vec![], None);
    }
    if kind == "hardware" {
        p.put("buckets", u0 + 0.9, v1 - 0.6, y, 0.0, vec![], Some([0.9, 0.6, 0.7]));
        p.put(
            "shelves",
            u1 - 0.22,
            (v0 + v1) / 2.0 + 0.1,
            y,
            -PI / 2.0,
            vec![n("w", 1.6), ("goods", P::S(kind))],
            Some([1.6, 0.4, 2.0]),
        );
    }
    if kind == "pub" {
        for k in 0..3 {
            let tu = u0 + 1.0 + k as f64 * 1.5;
            let tv = v1 - 1.0;
            if tu > u1 - 0.8 {
                break;
            }
            p.put("cafeTable", tu, tv, y, 0.0, vec![n("c", 5913122.0)], Some([0.7, 0.7, 0.75]));
        }
    }
    if kind == "cafe" {
        for k in 0..2 {
            let tu = u0 + 1.1 + k as f64 * 1.6;
            let tv = v1 - 1.1;
            if tu > u1 - 0.8 {
                break;
            }
            let c = pick(r, &[0xc04030, 0x30a050, 0xe0e0d8]);
            p.put("cafeTable", tu, tv, y, 0.0, vec![n("c", c)], Some([0.7, 0.7, 0.75]));
        }
    }
    p.lights.push([(u0 + u1) / 2.0, y + 2.3, (v0 + v1) / 2.0]);
}

fn church_plan(it: &Item) -> Plan {
    let mut p = Plan::new("church");
    let _r = Mulberry32::world(to_int32(seed_of(it)) ^ 0xc4c4);
    let (l, w, h, y, stone) = (20.0, 9.0, 7.0, LIFT, 12103840.0);
    p.h = h;
    let mut lan = Vec::new();
    for i in 0..5 {
        let fi = i as f64;
        lan.push(op(-l / 2.0 + 2.0 + fi * 3.6, -l / 2.0 + 2.9 + fi * 3.6, 2.0, 5.4));
    }
    let mut south = lan.clone();
    south.push(op(-2.7, -1.3, -0.3, 2.6));
    p.wall('u', w / 2.0 - 0.35, 0.35, -l / 2.0, l / 2.0, -0.3, h, stone, &south, 8);
    p.wall('u', -w / 2.0, 0.35, -l / 2.0, l / 2.0, -0.3, h, stone, &lan, 4);
    p.wall('v', l / 2.0 - 0.35, 0.35, -w / 2.0 + 0.35, w / 2.0 - 0.35, -0.3, h, stone, &[], 32);
    p.wall('v', -l / 2.0, 0.35, -w / 2.0 + 0.35, w / 2.0 - 0.35, -0.3, h, stone, &[op(-2.0, 2.0, -0.3, 4.4)], 16);
    p.wall('v', -3.7, 0.25, w / 2.0, w / 2.0 + 3.2 - 0.25, -0.3, 3.2, stone, &[], 16);
    p.wall('v', -0.55, 0.25, w / 2.0, w / 2.0 + 3.2 - 0.25, -0.3, 3.2, stone, &[], 32);
    p.wall('u', w / 2.0 + 3.2 - 0.25, 0.25, -3.7, -0.3, -0.3, 3.2, stone, &[op(-2.7, -1.3, -0.3, 2.6)], 8);
    p.door(door(-2.0, w / 2.0 + 3.2 - 0.125, 0.0, 1.4, 2.6, -1.0, -1.0, "church", 4860442.0, Some(1.0)));
    p.floor(-3.45, -0.55, w / 2.0 - 0.35, w / 2.0 + 3.2, y, 9077880.0, "floor");
    p.floor(-2.6, -1.4, w / 2.0 + 3.2 - 0.25, w / 2.0 + 3.2 + 0.85, 0.0, 10130826.0, "step");
    p.ceil(-3.45, -0.55, w / 2.0, w / 2.0 + 2.95, 2.9, 6969930.0);
    p.wall('u', 3.25 - 0.3, 0.3, -16.0, -l / 2.0, -0.3, 5.5, stone, &[], 8);
    p.wall('u', -3.25, 0.3, -16.0, -l / 2.0, -0.3, 5.5, stone, &[], 4);
    p.wall('v', -16.0, 0.3, -3.25 + 0.3, 3.25 - 0.3, -0.3, 5.5, stone, &[], 16);
    p.floor(-l / 2.0 + 0.35, l / 2.0 - 0.35, -w / 2.0 + 0.35, w / 2.0 - 0.35, y, 9077880.0, "flags");
    p.floor(-15.7, -l / 2.0 + 0.35, -2.95, 2.95, y + 0.17, 8010282.0, "carpet");
    p.ceil(-l / 2.0 + 0.35, l / 2.0 - 0.35, -w / 2.0 + 0.35, w / 2.0 - 0.35, h - 0.05, 5917242.0);
    p.ceil(-15.7, -l / 2.0, -2.95, 2.95, 5.4, 5917242.0);
    for k in 0..7 {
        for s in [-1.0, 1.0] {
            let u = -l / 2.0 + 3.3 + k as f64 * 1.05;
            p.put("pew", u + 0.2, s * 2.3, y, -PI / 2.0, vec![n("w", 3.2)], Some([3.2, 0.55, 0.95]));
        }
    }
    p.put("altar", -15.2, 0.0, y + 0.17, PI / 2.0, vec![], Some([2.0, 0.9, 1.0]));
    p.put("rail", -l / 2.0 - 0.4, 0.0, y + 0.17, PI / 2.0, vec![n("w", 4.6)], Some([4.6, 0.25, 0.8]));
    p.put("pulpit", -l / 2.0 + 1.3, -2.9, y, PI / 2.0, vec![], Some([1.1, 1.1, 1.3]));
    p.put("lectern", -l / 2.0 + 1.3, 2.9, y, PI / 2.0, vec![], Some([0.5, 0.5, 1.2]));
    p.put("font", l / 2.0 - 2.2, 2.6, y, 0.0, vec![], Some([0.8, 0.8, 1.0]));
    p.put("hymnBoard", -l / 2.0 + 0.4, 3.6, y + 1.6, PI / 2.0, vec![], None);
    p.put("organ", l / 2.0 - 1.2, -3.0, y, -PI / 2.0, vec![], Some([1.6, 0.8, 1.6]));
    p.lights.push([0.0, y + 5.0, 0.0]);
    p
}

fn petrol_plan(_it: &Item) -> Plan {
    let mut p = Plan::new("petrol");
    let (y, h, c) = (LIFT, 3.0, 15262936.0);
    p.h = h;
    p.wall('u', -1.0 - T, T, -3.5, 3.5, -0.3, h, c, &[op(-3.0, 2.0, 0.4, 2.4), op(2.3, 3.2, -0.3, 2.1)], 8);
    p.wall('u', -6.0, T, -3.5, 3.5, -0.3, h, c, &[], 4);
    p.wall('v', 3.5 - T, T, -6.0 + T, -1.0 - T, -0.3, h, c, &[], 32);
    p.wall('v', -3.5, T, -6.0 + T, -1.0 - T, -0.3, h, c, &[], 16);
    p.door(door(2.75, -1.0 - T / 2.0, 0.0, 0.9, 2.1, 1.0, -1.0, "shop", 14211280.0, Some(1.0)));
    p.floor(-3.5 + T, 3.5 - T, -6.0 + T, -1.0 - T, y, 11577488.0, "lino");
    p.floor(2.1, 3.4, -1.0 - T, -0.2, 0.0, 9079430.0, "step");
    p.ceil(-3.5 + T, 3.5 - T, -6.0 + T, -1.0 - T, h - 0.05, CEIL);
    p.put(
        "counter",
        -0.6,
        -3.6,
        y,
        0.0,
        vec![n("w", 3.6), n("c", 8006178.0), ("till", P::B(true))],
        Some([3.6, 0.6, 0.95]),
    );
    p.put("shelves", -0.6, -5.6, y, 0.0, vec![n("w", 4.6), ("goods", P::S("oil"))], Some([4.6, 0.4, 2.0]));
    p.put(
        "shelves",
        3.1,
        -3.5,
        y,
        -PI / 2.0,
        vec![n("w", 2.2), ("goods", P::S("newsagent")), ("low", P::B(true))],
        Some([2.2, 0.4, 1.4]),
    );
    p.put("newsRack", -2.9, -1.6, y, PI / 2.0, vec![], Some([1.0, 0.5, 1.4]));
    p.lights.push([0.0, y + 2.2, -3.5]);
    p
}

fn barn_plan(it: &Item) -> Plan {
    let mut p = Plan::new("barn");
    let mut r = Mulberry32::world(to_int32(seed_of(it)) ^ 0xba7);
    let w = it.num("w");
    let d = it.num("d");
    let h = or(it.num("h"), 5.5);
    let (y, c) = (LIFT, 6969930.0);
    p.h = h;
    p.wall('u', d / 2.0 - T, T, -w / 2.0, w / 2.0, -0.3, h, c, &[op(-2.2, 2.2, -0.3, 4.2)], 8);
    p.wall('u', -d / 2.0, T, -w / 2.0, w / 2.0, -0.3, h, c, &[], 4);
    p.wall('v', w / 2.0 - T, T, -d / 2.0 + T, d / 2.0 - T, -0.3, h, c, &[], 32);
    p.wall('v', -w / 2.0, T, -d / 2.0 + T, d / 2.0 - T, -0.3, h, c, &[], 16);
    for s in [-1.0, 1.0] {
        p.door(door(s * 1.1, d / 2.0 - T / 2.0, 0.0, 2.2, 4.2, s, 1.0, "barn", 7032888.0, Some(1.0)));
    }
    p.floor(-w / 2.0 + T, w / 2.0 - T, -d / 2.0 + T, d / 2.0 - T, y, 6970954.0, "earth");
    p.floor(-2.4, 2.4, d / 2.0 - T, d / 2.0 + 1.0, 0.0, 8024154.0, "step");
    p.ceil(-w / 2.0 + T, w / 2.0 - T, -d / 2.0 + T, d / 2.0 - T, h - 0.05, 4865584.0);
    let hx = -w / 2.0 + 1.4;
    let nh = max(2.0, ((w / 2.0 - 3.0) / 1.3).floor());
    p.put("hayStack", hx + 1.2, -d / 2.0 + 1.6, y, 0.0, vec![n("n", nh)], Some([nh * 1.25, 2.6, 2.4]));
    let ty = PI / 2.0 + (r.next_f64() - 0.5) * 0.3;
    p.put("tractor", w / 2.0 - 2.2, 0.0, y, ty, vec![], Some([1.8, 3.6, 2.6]));
    p.put("sacks", -w / 2.0 + 1.0, d / 2.0 - 1.4, y, 0.0, vec![], Some([1.2, 1.0, 0.7]));
    p.put("toolWall", w / 2.0 - 0.25, -d / 2.0 + 1.6, y + 1.2, -PI / 2.0, vec![], None);
    p.lights.push([0.0, y + 4.0, 0.0]);
    p
}

fn boatshed_plan(_it: &Item) -> Plan {
    let mut p = Plan::new("boatshed");
    let (w, d, h, y, c) = (6.0, 10.0, 3.6, LIFT, 5917242.0);
    p.h = h;
    p.wall('u', d / 2.0 - T, T, -w / 2.0, w / 2.0, -0.3, h, c, &[op(-2.0, 2.0, -0.3, 3.0)], 8);
    p.wall('u', -d / 2.0, T, -w / 2.0, w / 2.0, -0.3, h, c, &[], 4);
    p.wall('v', w / 2.0 - T, T, -d / 2.0 + T, d / 2.0 - T, -0.3, h, c, &[], 32);
    p.wall('v', -w / 2.0, T, -d / 2.0 + T, d / 2.0 - T, -0.3, h, c, &[], 16);
    for s in [-1.0, 1.0] {
        p.door(door(s, d / 2.0 - T / 2.0, 0.0, 2.0, 3.0, s, 1.0, "barn", 4864554.0, Some(1.0)));
    }
    p.floor(-w / 2.0 + T, w / 2.0 - T, -d / 2.0 + T, d / 2.0 - T, y, 6969928.0, "boards");
    p.floor(-2.2, 2.2, d / 2.0 - T, d / 2.0 + 1.0, 0.0, 8024154.0, "step");
    p.ceil(-w / 2.0 + T, w / 2.0 - T, -d / 2.0 + T, d / 2.0 - T, h - 0.05, 3813416.0);
    p.put("dinghy", -0.4, -0.5, y, 0.0, vec![], Some([1.6, 4.4, 1.2]));
    p.put("bench", w / 2.0 - 0.5, -d / 2.0 + 1.8, y, -PI / 2.0, vec![], Some([2.0, 0.7, 0.95]));
    p.put("pots", -w / 2.0 + 0.8, -d / 2.0 + 0.8, y, 0.0, vec![], Some([1.4, 1.4, 1.0]));
    p.put("oars", w / 2.0 - 0.2, 1.8, y, -PI / 2.0, vec![], None);
    p.lights.push([0.0, y + 2.6, 0.0]);
    p
}

fn garage_plan(it: &Item) -> Plan {
    let mut p = Plan::new("garage");
    let mut r = Mulberry32::world(to_int32(seed_of(it)) ^ 0x6a7);
    let (w, d, h, y, c) = (3.2, 5.5, 2.5, 0.05, 9077880.0);
    p.h = h;
    p.wall('u', d / 2.0 - 0.12, 0.12, -w / 2.0, w / 2.0, -0.3, h, c, &[op(-1.3, 1.3, -0.3, 2.1)], 8);
    p.wall('u', -d / 2.0, 0.12, -w / 2.0, w / 2.0, -0.3, h, c, &[], 4);
    p.wall('v', w / 2.0 - 0.12, 0.12, -d / 2.0 + 0.12, d / 2.0 - 0.12, -0.3, h, c, &[], 32);
    p.wall('v', -w / 2.0, 0.12, -d / 2.0 + 0.12, d / 2.0 - 0.12, -0.3, h, c, &[], 16);
    p.door(door(0.0, d / 2.0 - 0.06, 0.0, 2.6, 2.1, 0.0, -1.0, "garage", 14211280.0, Some(1.0)));
    p.floor(-w / 2.0 + 0.12, w / 2.0 - 0.12, -d / 2.0 + 0.12, d / 2.0 - 0.12, y, 8026740.0, "concrete");
    p.ceil(-w / 2.0 + 0.12, w / 2.0 - 0.12, -d / 2.0 + 0.12, d / 2.0 - 0.12, h - 0.05, 5921366.0);
    if hash01(it.num("seed"), 30.0) < 0.6 {
        let paint = pick(&mut r, &[0x8a2a20, 0x2e4a6e, 0xd6c27a, 0x6e6a62, 0x2f5a3a]);
        p.put("car", 0.0, 0.3, y, PI, vec![n("paint", paint)], Some([1.7, 4.2, 1.4]));
    }
    p.put("bench", 0.0, -d / 2.0 + 0.4, y, 0.0, vec![], Some([2.0, 0.6, 0.95]));
    p.put("tyres", w / 2.0 - 0.4, -d / 2.0 + 1.3, y, 0.0, vec![], Some([0.65, 0.65, 0.9]));
    p.lights.push([0.0, y + 2.2, 0.0]);
    p
}

/// `QUONSET`: the task force's barracks hut (an arch of radius w / 2 on 1.2 m knee walls).
pub const QUONSET_W: f64 = 6.1;
pub const QUONSET_D: f64 = 14.6;
pub const QUONSET_H: f64 = 4.25;

fn barracks_plan(_it: &Item) -> Plan {
    let mut p = Plan::new("barracks");
    let (w, d, h, y, c) = (QUONSET_W, QUONSET_D, QUONSET_H, 0.25, 6975066.0);
    p.h = h;
    p.wall('v', w / 2.0 - 0.15, 0.15, -d / 2.0 + 0.15, d / 2.0 - 0.15, -0.3, 1.8, c, &[], 32);
    p.wall('v', -w / 2.0, 0.15, -d / 2.0 + 0.15, d / 2.0 - 0.15, -0.3, 1.8, c, &[], 16);
    for s in [-1.0, 1.0] {
        p.wall(
            'u',
            if s > 0.0 { d / 2.0 - 0.15 } else { -d / 2.0 },
            0.15,
            -w / 2.0,
            w / 2.0,
            -0.3,
            h,
            5922378.0,
            &[op(-0.5, 0.5, -0.3, 2.1), op(-2.2, -1.4, 1.0, 1.9), op(1.4, 2.2, 1.0, 1.9)],
            if s > 0.0 { 8 } else { 4 },
        );
        p.door(door(0.0, s * (d / 2.0 - 0.075), 0.0, 1.0, 2.1, -s, -s, "mil", 4870200.0, Some(s)));
        p.floor(
            -0.8,
            0.8,
            if s > 0.0 { d / 2.0 - 0.15 } else { -d / 2.0 - 0.9 },
            if s > 0.0 { d / 2.0 + 0.9 } else { -d / 2.0 + 0.15 },
            0.1,
            9079428.0,
            "step",
        );
    }
    p.floor(-w / 2.0 + 0.15, w / 2.0 - 0.15, -d / 2.0 + 0.15, d / 2.0 - 0.15, y, 9079424.0, "boards");
    for k in 0..4 {
        for s in [-1.0, 1.0] {
            let v = -d / 2.0 + 2.2 + k as f64 * 2.9;
            let yaw = if s > 0.0 { -PI / 2.0 } else { PI / 2.0 };
            p.put("bunk", s * (w / 2.0 - 1.15), v, y, yaw, vec![], Some([0.9, 2.0, 1.7]));
            p.put("footlocker", s * 0.67, v, y, yaw, vec![], Some([0.8, 0.45, 0.45]));
            p.put("locker", s * (w / 2.0 - 0.35), v + 1.35, y, yaw, vec![], Some([0.6, 0.5, 1.8]));
        }
    }
    p.put("stove", 0.0, -0.75, y, 0.0, vec![], Some([0.5, 0.5, 1.0]));
    p.put("desk", -1.6, d / 2.0 - 1.2, y, PI, vec![], Some([1.2, 0.7, 0.75]));
    p.put("rifleRack", 1.6, d / 2.0 - 0.5, y, PI, vec![], Some([1.4, 0.4, 1.5]));
    p.lights.push([0.0, y + 2.6, -3.0]);
    p.lights.push([0.0, y + 2.6, 3.0]);
    p
}

/// The plan cache (`cache` of rooms.js): keyed like chunkgen's `bldKey`, the oldest dropped past 600 down to 449.
#[derive(Default)]
pub struct Plans {
    map: HashMap<String, Plan>,
    order: Vec<String>,
}

/// `bldKey(it)` / planOf's key: type:seed:x10:z10.
pub fn plan_key(it: &Item) -> String {
    format!(
        "{}:{}:{}:{}",
        it.t,
        to_int32(it.num("seed")),
        crate::jsutil::js_num_str(ngc_core::jsmath::round(it.x * 10.0)),
        crate::jsutil::js_num_str(ngc_core::jsmath::round(it.z * 10.0))
    )
}

impl Plans {
    pub fn new() -> Plans {
        Plans::default()
    }

    /// `planOf(it, hf)`: the plan of an item (None if it has no interior). hf: the ground (front steps); the first
    /// call's hf is the one cached, as in the JS.
    pub fn plan_of(&mut self, it: &Item, mut hf: Hf) -> Option<&Plan> {
        if !enterable(it.t) {
            return None;
        }
        let key = plan_key(it);
        if !self.map.contains_key(&key) {
            let mut p = match it.t {
                "house" | "cottage" => house_plan(it, &mut hf),
                "terrace" => terrace_plan(it, &mut hf),
                "church" => church_plan(it),
                "petrol" => petrol_plan(it),
                "barn" => barn_plan(it),
                "boatshed" => boatshed_plan(it),
                "garage" => garage_plan(it),
                "barracks" => barracks_plan(it),
                _ => return None,
            };
            p.key = key.clone();
            self.map.insert(key.clone(), p);
            self.order.push(key.clone());
            if self.map.len() > 600 {
                while let Some(k) = (!self.order.is_empty()).then(|| self.order.remove(0)) {
                    self.map.remove(&k);
                    if self.map.len() < 450 {
                        break;
                    }
                }
            }
        }
        self.map.get(&key)
    }
}

/// `floorY(f, u, v)`: the floor height (item frame) of floor f at (u, v): a slab's y, a stair's ramp.
pub fn floor_y(f: &Floor, u: f64, v: f64) -> f64 {
    let Some(ry) = f.ry else { return f.y };
    let t = if f.ax == Some('v') { (v - f.v0) / (f.v1 - f.v0) } else { (u - f.u0) / (f.u1 - f.u0) };
    ry[0] + (ry[1] - ry[0]) * max(0.0, min(1.0, t))
}

/// `itemToWorld(it, u, v)`.
pub fn item_to_world(it: &Item, u: f64, v: f64) -> (f64, f64) {
    let y = yaw_of(it);
    let c = cos(y);
    let s = sin(y);
    (it.x + c * u + s * v, it.z - s * u + c * v)
}

/// `worldToItem(it, x, z)`.
pub fn world_to_item(it: &Item, x: f64, z: f64) -> (f64, f64) {
    let y = yaw_of(it);
    let c = cos(y);
    let s = sin(y);
    let dx = x - it.x;
    let dz = z - it.z;
    (c * dx - s * dz, s * dx + c * dz)
}
