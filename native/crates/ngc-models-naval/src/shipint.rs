//! `game/js/interiors/shipint.js` `createAlbInterior(ship)`: the ALBATROSS inside, as a plan (pure: no geometry) -
//! the hangar deck, the island's levels (Flight Deck Control with the Ouija board, the ready room, flag plot, the
//! navigation bridge, Pri-Fly), their bulkheads, decks, inclined ladders, fittings, doors and the people at their
//! stations - with its queries (`zoneOf`, `floorAt`, `stairAt`, `boxes`).
//!
//! Ship frame (albatross.js): x starboard, y up from the waterline, z aft; flight deck at y 8, the island's tower frame
//! at (10.5, 8, 6), the hangar deck at the lifts' lower stop (y 4.25). The doors are doors.js's (a game-wide registry
//! with their own state): here each is its spec, keyed `ALBATROSS#<key>`; the queries take the leaves' opening.
//! The people are figures (another agent's): their places only ([`IntPlan::crew`]).

use crate::albatross::{ELEVATORS, ISLAND_BOXES};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

/// `HANGAR`
pub mod hangar {
    pub const Y: f64 = 4.25;
    pub const TOP: f64 = 7.45;
    pub const X: f64 = 11.9;
    pub const Z0: f64 = -35.0;
    pub const Z1: f64 = 50.0;
}
/// `HANGAR_DIV`: the divisional doors (bay 1 forward of z -8, bay 2 to z 16, bay 3 aft).
pub const HANGAR_DIV: [f64; 2] = [-8.0, 16.0];
const TX: f64 = 10.5;
const TZ: f64 = 6.0;
const DK: f64 = 8.0;
fn x_(t: f64) -> f64 {
    TX + t
}
fn z_(t: f64) -> f64 {
    TZ + t
}
fn y_(t: f64) -> f64 {
    DK + t
}
const STAIR: f64 = 0.68;
const W: f64 = 0.15;

/// A level's rectangle in the tower frame (`ISL`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
    pub y: f64,
}
/// `ISL`: the island's levels above the flight deck (tower frame).
pub const ISL_BASE: Rect = Rect { x0: -2.3, x1: 2.6, z0: -8.5, z1: 8.8, y: 0.0 };
pub const ISL_L1: Rect = Rect { x0: -2.2, x1: 2.5, z0: -8.0, z1: 8.5, y: 3.2 };
pub const ISL_L2: Rect = Rect { x0: -2.4, x1: 2.5, z0: -7.2, z1: 4.0, y: 6.4 };
pub const ISL_BR: Rect = Rect { x0: -2.5, x1: 2.5, z0: -6.0, z1: 4.0, y: 9.1 };
/// `BRIDGE_GLASS`, `BRIDGE_BLUE`
pub const BRIDGE_GLASS: [f64; 2] = [1.15, 2.4];
pub const BRIDGE_BLUE: u32 = 0x8ea6b4;
/// `PRIFLY`
pub mod prifly {
    pub const X0: f64 = -3.4;
    pub const X1: f64 = 1.0;
    pub const Z0: f64 = 0.3;
    pub const Z1: f64 = 4.9;
    pub const Y: f64 = 13.3;
    pub const TOP: f64 = 15.8;
    pub const GLASS: [f64; 2] = [0.8, 2.2];
    pub const C: u32 = 0xa9c4b0;
}

/// A bulkhead box `[x0, x1, z0, z1, y0, y1]` (ship frame) with how it is drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wall {
    pub b: [f64; 6],
    pub c: u32,
    /// collision only (the model's skin, the furniture's and people's footprints, under the stairs)
    pub no_draw: bool,
    /// the island's outer skin: drawn inset, the model covers it outside
    pub no_draw_out: bool,
    /// a window band [low, high] above the box's foot
    pub glass: Option<[f64; 2]>,
    pub under: bool,
    pub abs: bool,
    pub hangar_side: Option<i8>,
    pub furn: bool,
    pub crew: bool,
}

/// A deck plate `{ x0, x1, z0, z1, y }` (ship frame), or an inclined ladder (`ry`: y at the axis' low and high end).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Floor {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
    pub y: f64,
    pub c: u32,
    pub ry: Option<[f64; 2]>,
    pub stair: bool,
    pub hangar: bool,
    pub sill: bool,
    pub deck: bool,
    pub roof: bool,
    pub no_ceil: bool,
    pub wing: Option<i8>,
    /// the roof hatch's slab: a floor only while the hatch is shut (`when`)
    pub hatch: bool,
}

/// A fitting (`furn`): kind, place (ship frame), heading, its width option; handrails, ladders, doors carry their own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Furn {
    pub k: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    /// `o.w`
    pub ow: Option<f64>,
    pub z0: f64,
    pub z1: f64,
    pub y0: f64,
    pub y1: f64,
    pub w: f64,
    pub h: f64,
}

/// A person at a station (interiors.js draws the figure): kind, pose, place, heading and the options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CrewAt {
    pub kind: &'static str,
    pub pose: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub jersey: Option<&'static str>,
    pub arms: Option<&'static str>,
    pub look: Option<&'static str>,
    pub hat: Option<&'static str>,
    pub seat_h: Option<f64>,
    /// where the helmsman steps when you take the wheel: [x, z, yaw] (ship frame)
    pub aside: Option<[f64; 3]>,
}

/// A door's plan (doors.js `d`, tower frame u = x, v = z): the wall it is in runs along `ax`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoorSpec {
    pub key: &'static str,
    pub u: f64,
    pub v: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub ax: char,
    pub hinge: f64,
    pub swing: f64,
    pub kind: &'static str,
    pub c: u32,
    pub out: Option<f64>,
    pub horizontal: bool,
}

/// A ladder (GR's ship-frame format): the bridge ladder up through the roof hatch.
#[derive(Clone, Debug, PartialEq)]
pub struct InLadder {
    pub name: &'static str,
    pub lx: f64,
    pub lz: f64,
    pub yaw: f64,
    pub y0: f64,
    pub y1: f64,
    pub w: f64,
    pub top: [f64; 2],
}

/// A doorway punched through the model's skin (seen from outside): the door it belongs to (or a hangar opening).
#[derive(Clone, Debug, PartialEq)]
pub struct Punch {
    pub door: Option<&'static str>,
    pub hangar: bool,
    pub x: f64,
    pub z: f64,
    pub y0: f64,
    pub y1: f64,
    pub w: f64,
    pub nx: f64,
}

/// A lift opening in the hangar side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub sd: f64,
    pub z0: f64,
    pub z1: f64,
    /// the lift's index (its platform height decides the chain)
    pub lift: usize,
}

/// The interior plan.
#[derive(Clone, Debug)]
pub struct IntPlan {
    pub walls: Vec<Wall>,
    pub floors: Vec<Floor>,
    pub furn: Vec<Furn>,
    pub crew: Vec<CrewAt>,
    pub doors: Vec<DoorSpec>,
    pub ladders: Vec<InLadder>,
    pub punches: Vec<Punch>,
    pub openings: Vec<Opening>,
    /// the chains across the openings (boxes) while their lift is not down
    pub chains: Vec<[f64; 6]>,
    /// where helm.js mounts the wheel (ship frame)
    pub wheel_at: [f64; 3],
    /// `zones.island` x0, x1, z0, z1, y0 and `zones.hangar` x0, x1, z0, z1, y0, y1
    pub island_zone: [f64; 5],
    pub hangar_zone: [f64; 6],
}

#[derive(Default, Clone)]
struct O {
    no_draw: bool,
    no_draw_out: bool,
    glass: Option<[f64; 2]>,
    under: bool,
    abs: bool,
    hangar_side: Option<i8>,
    furn: bool,
    crew: bool,
}

#[derive(Default, Clone)]
struct FO {
    deck: bool,
    roof: bool,
    no_ceil: bool,
    wing: Option<i8>,
}

/// A door gap in a wall: from a to b (along the wall), h high.
#[derive(Clone, Copy)]
struct Gap {
    a: f64,
    b: f64,
    h: f64,
}

struct B<'a> {
    p: &'a mut IntPlan,
}

impl B<'_> {
    #[allow(clippy::too_many_arguments)]
    fn bx(&mut self, x0: f64, x1: f64, z0: f64, z1: f64, y0: f64, y1: f64, c: u32, o: &O) -> [f64; 6] {
        let b = if o.abs { [x0, x1, z0, z1, y0, y1] } else { [x_(x0), x_(x1), z_(z0), z_(z1), y_(y0), y_(y1)] };
        self.p.walls.push(Wall {
            b,
            c,
            no_draw: o.no_draw,
            no_draw_out: o.no_draw_out,
            glass: o.glass,
            under: o.under,
            abs: o.abs,
            hangar_side: o.hangar_side,
            furn: o.furn,
            crew: o.crew,
        });
        b
    }
    #[allow(clippy::too_many_arguments)]
    fn wall_z(&mut self, x: f64, s: f64, z0: f64, z1: f64, y0: f64, y1: f64, gaps: &[Gap], c: u32, o: &O) {
        let (xa, xb) = if s > 0.0 { (x, x + W) } else { (x - W, x) };
        let mut cur = z0;
        let mut gs = gaps.to_vec();
        gs.sort_by(|p, q| (p.a - q.a).partial_cmp(&0.0).unwrap());
        for g in gs {
            if g.a > cur {
                self.bx(xa, xb, cur, g.a, y0, y1, c, o);
            }
            if g.h < y1 - y0 {
                self.bx(xa, xb, g.a, g.b, y0 + g.h, y1, c, o);
            }
            cur = g.b;
        }
        if z1 > cur {
            self.bx(xa, xb, cur, z1, y0, y1, c, o);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn wall_x(&mut self, z: f64, s: f64, x0: f64, x1: f64, y0: f64, y1: f64, gaps: &[Gap], c: u32, o: &O) {
        let (za, zb) = if s > 0.0 { (z, z + W) } else { (z - W, z) };
        let mut cur = x0;
        let mut gs = gaps.to_vec();
        gs.sort_by(|p, q| (p.a - q.a).partial_cmp(&0.0).unwrap());
        for g in gs {
            if g.a > cur {
                self.bx(cur, g.a, za, zb, y0, y1, c, o);
            }
            if g.h < y1 - y0 {
                self.bx(g.a, g.b, za, zb, y0 + g.h, y1, c, o);
            }
            cur = g.b;
        }
        if x1 > cur {
            self.bx(cur, x1, za, zb, y0, y1, c, o);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn slab(&mut self, x0: f64, x1: f64, z0: f64, z1: f64, ty: f64, c: u32, o: &FO) {
        self.p.floors.push(Floor {
            x0: x_(x0),
            x1: x_(x1),
            z0: z_(z0),
            z1: z_(z1),
            y: y_(ty),
            c,
            deck: o.deck,
            roof: o.roof,
            no_ceil: o.no_ceil,
            wing: o.wing,
            ..Floor::default()
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn slab_hole(&mut self, x0: f64, x1: f64, z0: f64, z1: f64, ty: f64, h: [f64; 4], c: u32, o: &FO) {
        let [hx0, hx1, hz0, hz1] = h;
        for [a, b, p, q] in [[x0, hx0, z0, z1], [hx1, x1, z0, z1], [hx0, hx1, z0, hz0], [hx0, hx1, hz1, z1]] {
            if b - a > 0.01 && q - p > 0.01 {
                self.slab(a, b, p, q, ty, c, o);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn stair(&mut self, x0: f64, x1: f64, z0: f64, z1: f64, y_low: f64, y_high: f64, up: f64, c: u32) {
        self.p.floors.push(Floor {
            x0: x_(x0),
            x1: x_(x1),
            z0: z_(z0),
            z1: z_(z1),
            y: y_(y_high),
            ry: Some(if up > 0.0 { [y_(y_low), y_(y_high)] } else { [y_(y_high), y_(y_low)] }),
            c,
            stair: true,
            ..Floor::default()
        });
        let l = z1 - z0;
        let n = (l / 0.5).ceil();
        let mut k = 0.0;
        while k < n {
            let s0 = z0 + k * l / n;
            let s1 = z0 + (k + 1.0) * l / n;
            let low = if up > 0.0 {
                y_low + (y_high - y_low) * (s0 - z0) / l
            } else {
                y_low + (y_high - y_low) * (z1 - s1) / l
            };
            if low - 0.35 > y_low + 0.05 {
                self.bx(x0, x1, s0, s1, y_low - 0.1, low - 0.35, c, &O { under: true, no_draw: true, ..O::default() });
            }
            k += 1.0;
        }
        for x in [x0 - 0.03, x1 + 0.03] {
            self.p.furn.push(Furn {
                k: "handrail",
                x: x_(x),
                z0: z_(z0),
                z1: z_(z1),
                y0: y_(if up > 0.0 { y_low } else { y_high }) + 0.9,
                y1: y_(if up > 0.0 { y_high } else { y_low }) + 0.9,
                ..Furn::default()
            });
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, k: &'static str, tx: f64, ty: f64, tz: f64, yaw: f64, ow: Option<f64>, sz: Option<[f64; 3]>) {
        self.p.furn.push(Furn { k, x: x_(tx), y: y_(ty), z: z_(tz), yaw, ow, ..Furn::default() });
        if let Some(sz) = sz {
            let c = m::cos(yaw).abs();
            let s = m::sin(yaw).abs();
            let hx = (sz[0] * c + sz[1] * s) / 2.0;
            let hz = (sz[0] * s + sz[1] * c) / 2.0;
            self.bx(
                tx - hx,
                tx + hx,
                tz - hz,
                tz + hz,
                ty - 0.05,
                ty + sz[2],
                0,
                &O { no_draw: true, furn: true, ..O::default() },
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn put_abs(&mut self, k: &'static str, x: f64, y: f64, z: f64, yaw: f64, ow: Option<f64>, sz: Option<[f64; 3]>) {
        self.put(k, x - TX, y - DK, z - TZ, yaw, ow, sz);
    }
    #[allow(clippy::too_many_arguments)]
    fn man(&mut self, kind: &'static str, pose: &'static str, tx: f64, ty: f64, tz: f64, yaw: f64, o: CrewAt) {
        let aside = o.aside.is_some();
        self.p.crew.push(CrewAt { kind, pose, x: x_(tx), y: y_(ty), z: z_(tz), yaw, ..o });
        if pose == "stand" && !aside {
            self.bx(
                tx - 0.22,
                tx + 0.22,
                tz - 0.22,
                tz + 0.22,
                ty,
                ty + 1.75,
                0,
                &O { no_draw: true, crew: true, ..O::default() },
            );
        }
    }
    fn door(&mut self, d: DoorSpec) {
        self.p.doors.push(d);
    }
}

fn crew_o() -> CrewAt {
    CrewAt::default()
}

/// `createAlbInterior(ship)`: the plan for an ALBATROSS (its lifts and island boxes are albatross.js's).
pub fn create_alb_interior() -> IntPlan {
    use hangar as h;
    let mut p = IntPlan {
        walls: Vec::new(),
        floors: Vec::new(),
        furn: Vec::new(),
        crew: Vec::new(),
        doors: Vec::new(),
        ladders: Vec::new(),
        punches: Vec::new(),
        openings: Vec::new(),
        chains: Vec::new(),
        wheel_at: [0.0; 3],
        island_zone: [0.0; 5],
        hangar_zone: [0.0; 6],
    };
    // =========================================================================== the hangar deck
    let openings: Vec<Opening> = ELEVATORS
        .iter()
        .enumerate()
        .map(|(i, e)| Opening { sd: m::sign(e.x0 + e.x1), z0: m::max(h::Z0, e.z0), z1: m::min(h::Z1, e.z1), lift: i })
        .collect();
    let mut b = B { p: &mut p };
    b.p.floors.push(Floor {
        x0: -h::X,
        x1: h::X,
        z0: h::Z0,
        z1: h::Z1,
        y: h::Y,
        c: 0x4a4e52,
        hangar: true,
        ..Floor::default()
    });
    for o in &openings {
        b.p.floors.push(Floor {
            x0: if o.sd > 0.0 { h::X } else { -14.05 },
            x1: if o.sd > 0.0 { 14.05 } else { -h::X },
            z0: o.z0,
            z1: o.z1,
            y: h::Y,
            c: 0x55595c,
            sill: true,
            ..Floor::default()
        });
    }
    for sd in [-1.0f64, 1.0] {
        let mut gaps: Vec<Gap> =
            openings.iter().filter(|o| o.sd == sd).map(|o| Gap { a: o.z0, b: o.z1, h: 2.6 }).collect();
        gaps.sort_by(|p, q| (p.a - q.a).partial_cmp(&0.0).unwrap());
        let o = O { abs: true, hangar_side: Some(sd as i8), ..O::default() };
        let (xa, xb) = if sd > 0.0 { (h::X, h::X + 0.2) } else { (-h::X - 0.2, -h::X) };
        let mut cur = h::Z0;
        for g in gaps {
            if g.a > cur {
                b.bx(xa, xb, cur, g.a, h::Y - 0.3, h::TOP, 0x9aa0a4, &o);
            }
            b.bx(xa, xb, g.a, g.b, h::Y + g.h, h::TOP, 0x9aa0a4, &o);
            cur = g.b;
        }
        if h::Z1 > cur {
            b.bx(xa, xb, cur, h::Z1, h::Y - 0.3, h::TOP, 0x9aa0a4, &o);
        }
    }
    let abs = O { abs: true, ..O::default() };
    b.bx(-h::X, h::X, h::Z0 - 0.2, h::Z0, h::Y - 0.3, h::TOP, 0x9aa0a4, &abs);
    b.bx(-h::X, h::X, h::Z1, h::Z1 + 0.2, h::Y - 0.3, h::TOP, 0x9aa0a4, &abs);
    let chains: Vec<[f64; 6]> = openings
        .iter()
        .map(|o| {
            [
                if o.sd > 0.0 { h::X + 0.05 } else { -h::X - 0.25 },
                if o.sd > 0.0 { h::X + 0.25 } else { -h::X - 0.05 },
                o.z0,
                o.z1,
                h::Y,
                h::Y + 1.0,
            ]
        })
        .collect();
    b.put_abs("hdcBooth", -9.8, h::Y, 4.0, PI / 2.0, None, Some([3.0, 2.2, 2.6]));
    b.put_abs("engineStand", -6.5, h::Y, -16.0, 0.2, None, Some([1.2, 4.2, 1.6]));
    b.put_abs("engineStand", -6.0, h::Y, 36.0, -0.1, None, Some([1.2, 4.2, 1.6]));
    b.put_abs("tilly", 4.5, h::Y, -28.0, 0.4, None, Some([2.4, 4.6, 2.6]));
    b.put_abs("tractor", -2.5, h::Y, 22.0, 1.2, None, Some([1.7, 3.0, 1.3]));
    b.put_abs("tractor", 5.5, h::Y, 40.0, -0.4, None, Some([1.7, 3.0, 1.3]));
    for [x, z, a] in [[-10.6, -20.0, 0.0], [-10.6, 30.0, 0.0], [10.6, -5.0, PI], [10.6, 44.0, PI], [-10.6, 12.0, 0.0]] {
        b.put_abs("toolbox", x, h::Y, z, a + PI / 2.0, None, Some([1.0, 0.55, 1.1]));
    }
    for [x, z] in [[-10.4, -30.0], [-10.4, 46.0], [9.8, 47.0], [-3.0, -33.6]] {
        b.put_abs("drums", x, h::Y, z, 0.0, None, Some([1.4, 1.4, 0.95]));
    }
    for [x, z, a] in [[8.5, -33.0, 0.1], [-8.5, 46.5, -0.2], [2.0, 47.5, 0.0]] {
        b.put_abs("crates", x, h::Y, z, a, None, Some([2.2, 1.4, 1.5]));
    }
    for z in [-34.75, 49.75] {
        for x in [-7.0, 7.0] {
            b.put_abs("fireStation", x, h::Y, z, if z < 0.0 { 0.0 } else { PI }, None, None);
        }
    }
    for z in HANGAR_DIV {
        b.p.furn.push(Furn { k: "divDoor", x: 0.0, y: h::Y, z, w: 2.0 * h::X, h: h::TOP - h::Y, ..Furn::default() });
        for sd in [-1.0f64, 1.0] {
            b.bx(
                if sd > 0.0 { h::X - 1.25 } else { -h::X },
                if sd > 0.0 { h::X } else { -h::X + 1.25 },
                z - 0.35,
                z + 0.35,
                h::Y,
                h::TOP,
                0,
                &O { abs: true, no_draw: true, ..O::default() },
            );
        }
    }
    let mut z = h::Z0 + 3.0;
    while z < h::Z1 - 1.0 {
        let mut x = -9.0;
        while x <= 9.0 {
            b.p.furn.push(Furn { k: "padeye", x, y: h::Y, z, ..Furn::default() });
            x += 3.0;
        }
        z += 3.0;
    }
    b.p.furn.push(Furn { k: "hangarLines", y: h::Y, ..Furn::default() });
    b.man(
        "deck",
        "stand",
        -9.8 - TX + 0.2,
        h::Y - DK,
        4.0 - TZ - 0.4,
        PI / 2.0,
        CrewAt { jersey: Some("yellow"), ..crew_o() },
    );
    b.man(
        "deck",
        "stand",
        -6.5 - TX + 1.0,
        h::Y - DK,
        -16.0 - TZ + 1.4,
        -2.0,
        CrewAt { jersey: Some("green"), ..crew_o() },
    );
    b.man("deck", "kneel", -6.0 - TX - 0.9, h::Y - DK, 36.0 - TZ, 1.4, CrewAt { jersey: Some("green"), ..crew_o() });
    b.man(
        "deck",
        "stand",
        4.5 - TX - 1.7,
        h::Y - DK,
        -28.0 - TZ + 1.0,
        2.6,
        CrewAt { jersey: Some("blue"), ..crew_o() },
    );

    // =========================================================================== the island
    let (bb, l1, l2, br) = (ISL_BASE, ISL_L1, ISL_L2, ISL_BR);
    let (inner, deckc, tile) = (0xb8bcb4u32, 0x5a5f63u32, 0x6a6e66u32);
    let ext = O { no_draw_out: true, ..O::default() };
    let ext_g = |g: [f64; 2]| O { no_draw_out: true, glass: Some(g), ..O::default() };
    let none = O::default();
    let d_port = Gap { a: -1.0 - 0.45, b: -1.0 + 0.45, h: 1.9 };
    b.wall_z(bb.x0, 1.0, bb.z0, bb.z1, 0.0, 3.2, &[d_port], inner, &ext);
    b.wall_z(bb.x1, -1.0, bb.z0, bb.z1, 0.0, 3.2, &[], inner, &ext);
    b.wall_x(bb.z0, 1.0, bb.x0, bb.x1, 0.0, 3.2, &[], inner, &ext);
    b.wall_x(bb.z1, -1.0, bb.x0, bb.x1, 0.0, 3.2, &[], inner, &ext);
    b.wall_z(l1.x0, 1.0, l1.z0, l1.z1, 3.2, 6.4, &[], inner, &ext);
    b.wall_z(l1.x1, -1.0, l1.z0, l1.z1, 3.2, 6.4, &[], inner, &ext);
    b.wall_x(l1.z0, 1.0, l1.x0, l1.x1, 3.2, 6.4, &[], inner, &ext);
    b.wall_x(l1.z1, -1.0, l1.x0, l1.x1, 3.2, 6.4, &[], inner, &ext);
    b.wall_z(l2.x0, 1.0, l2.z0, l2.z1, 6.4, 9.0, &[], inner, &ext_g([7.6 - 6.4, 8.3 - 6.4]));
    b.wall_z(l2.x1, -1.0, l2.z0, l2.z1, 6.4, 9.0, &[], inner, &ext_g([1.2, 1.9]));
    b.wall_x(l2.z0, 1.0, l2.x0, l2.x1, 6.4, 9.0, &[], inner, &ext_g([1.2, 1.9]));
    b.wall_x(l2.z1, -1.0, l2.x0, l2.x1, 6.4, 9.0, &[], 0x8a8f90, &ext);
    let wz = |sd: f64| if sd < 0.0 { -3.2 } else { -4.6 };
    let d_wing = |sd: f64| Gap { a: wz(sd) - 0.42, b: wz(sd) + 0.42, h: 1.95 };
    b.wall_z(br.x0, 1.0, br.z0, br.z1, 9.0, 13.05, &[d_wing(-1.0)], BRIDGE_BLUE, &ext_g(BRIDGE_GLASS));
    b.wall_z(br.x1, -1.0, br.z0, br.z1, 9.0, 13.05, &[d_wing(1.0)], BRIDGE_BLUE, &ext_g(BRIDGE_GLASS));
    b.wall_x(br.z0, 1.0, br.x0, br.x1, 9.0, 13.05, &[], BRIDGE_BLUE, &ext_g(BRIDGE_GLASS));
    b.wall_x(br.z1, -1.0, br.x0, br.x1, 9.0, 13.05, &[], BRIDGE_BLUE, &ext_g(BRIDGE_GLASS));
    let nd = O { no_draw: true, ..O::default() };
    for ib in &ISLAND_BOXES[5..] {
        b.bx(ib[0], ib[1], ib[2], ib[3], ib[4], ib[5], 0, &nd);
    }
    for sd in [-1.0f64, 1.0] {
        let z = wz(sd);
        b.bx(
            if sd > 0.0 { 3.85 } else { -3.95 },
            if sd > 0.0 { 3.95 } else { -3.85 },
            z - 1.2,
            z + 1.2,
            9.1,
            10.1,
            0,
            &nd,
        );
        b.bx(
            if sd > 0.0 { 2.5 } else { -3.95 },
            if sd > 0.0 { 3.95 } else { -2.5 },
            z - 1.3,
            z - 1.15,
            9.1,
            10.1,
            0,
            &nd,
        );
    }
    // ---- O-3: Flight Deck Control, the vestibule, the trunk down, the stairs up
    b.slab_hole(
        -3.96,
        3.29,
        -9.3,
        9.4,
        0.0,
        [0.3, 1.2, 1.0, 1.0 + 3.75 / STAIR],
        deckc,
        &FO { deck: true, ..FO::default() },
    );
    b.wall_x(-2.2, -1.0, bb.x0 + W, bb.x1 - W, 0.0, 3.05, &[Gap { a: -1.7, b: -0.8, h: 2.0 }], inner, &none);
    b.wall_x(6.65, 1.0, bb.x0 + W, bb.x1 - W, 0.0, 3.05, &[], inner, &none);
    b.slab(-2.15, 2.45, -8.35, -2.2, 0.02, tile, &FO::default());
    b.put("ouija", 0.3, 0.0, -5.4, 0.0, None, Some([1.9, 3.8, 0.95]));
    b.put("shipChair", -1.1, 0.0, -6.2, PI / 2.0, None, None);
    b.put("shipChair", 1.7, 0.0, -4.4, -PI / 2.0, None, None);
    b.put("plotBoard", 0.2, 0.0, -8.3, 0.0, Some(3.6), None);
    b.put("console", 2.15, 0.0, -7.4, -PI / 2.0, Some(1.6), Some([1.6, 0.7, 1.2]));
    b.put("phones", -2.1, 1.3, -3.5, PI / 2.0, None, None);
    b.man("officer", "seated", 1.7, 0.0, -4.4, -PI / 2.0, CrewAt { look: Some("down"), ..crew_o() });
    b.man("sailor", "stand", -0.75, 0.0, -5.4, PI / 2.0, CrewAt { arms: Some("table"), ..crew_o() });
    b.man("deck", "stand", 0.6, 0.0, -7.4, 0.0, CrewAt { jersey: Some("yellow"), arms: Some("table"), ..crew_o() });
    b.door(DoorSpec {
        key: "trunk",
        u: 0.75,
        v: 0.95,
        y: 0.0,
        w: 0.75,
        h: 1.88,
        ax: 'u',
        hinge: -1.0,
        swing: -1.0,
        kind: "wt",
        c: 0x8c9296,
        out: None,
        horizontal: false,
    });
    b.wall_x(0.95 - W / 2.0, 1.0, 0.15, 0.375, 0.0, 2.1, &[], inner, &none);
    b.wall_x(0.95 - W / 2.0, 1.0, 1.125, 1.35, 0.0, 2.1, &[], inner, &none);
    b.bx(0.375, 1.125, 0.95 - W / 2.0, 0.95 + W / 2.0, 1.88, 2.1, inner, &none);
    b.wall_z(0.15, -1.0, 0.95, 6.65, 0.0, 1.0, &[], 0x5a5f63, &none);
    b.wall_z(1.35, 1.0, 0.95, 6.65, 0.0, 1.0, &[], 0x5a5f63, &none);
    b.stair(0.3, 1.2, 1.0, 1.0 + 3.75 / STAIR, -3.75, 0.0, -1.0, 0x6a7076);
    b.wall_z(0.15, -1.0, 0.95, 6.65, -3.75, -0.3, &[], inner, &none);
    b.wall_z(1.35, 1.0, 0.95, 6.65, -3.75, -0.3, &[], inner, &none);
    b.wall_x(0.95, -1.0, 0.15 - W, 1.35 + W, -3.75, -0.3, &[], inner, &none);
    b.stair(-1.0, -0.1, 1.0, 1.0 + 3.2 / STAIR, 0.0, 3.2, 1.0, 0x6a7076);
    // ---- O-5: the squadron ready room
    b.slab_hole(l1.x0, l1.x1, l1.z0, l1.z1, 3.2, [-1.0, -0.1, 1.0, 1.0 + 3.2 / STAIR], 0x4a4e3e, &FO::default());
    b.wall_z(-0.1, 1.0, 1.0, 1.0 + 3.2 / STAIR, 3.2, 4.2, &[], 0x5a5f63, &none);
    b.wall_z(-1.0, -1.0, 1.0, 1.0 + 3.2 / STAIR, 3.2, 4.2, &[], 0x5a5f63, &none);
    b.wall_x(1.0, -1.0, -1.0 - W, -0.1 + W, 3.2, 4.2, &[], 0x5a5f63, &none);
    b.wall_x(0.5, 1.0, l1.x0 + W, l1.x1 - W, 3.2, 6.25, &[Gap { a: 0.3, b: 1.2, h: 2.0 }], inner, &none);
    for r in 0..4 {
        for c in 0..4 {
            b.put("readyChair", -1.45 + c as f64 * 0.95, 3.2, -5.4 + r as f64 * 1.35, PI, None, Some([0.7, 0.75, 1.1]));
        }
    }
    b.put("statusBoard", 0.15, 3.2, -7.85, 0.0, Some(4.2), None);
    b.put("tvSet", 2.1, 5.2, -7.4, -0.5, None, None);
    b.man("pilot", "seated", -0.5, 3.2, -4.05, PI, crew_o());
    b.man("pilot", "seated", 1.4, 3.2, -2.7, PI, crew_o());
    b.man("pilot", "seated", -1.45, 3.2, -1.35, PI, crew_o());
    b.man("officer", "stand", 0.9, 3.2, -7.1, 0.3, CrewAt { arms: Some("point"), ..crew_o() });
    b.stair(1.3, 2.2, 5.6 - 3.2 / STAIR, 5.6, 3.2, 6.4, -1.0, 0x6a7076);
    // ---- O-7: flag plot
    b.slab_hole(
        l2.x0 + W,
        l2.x1 - W,
        l2.z0 + W,
        l2.z1 - W,
        6.4,
        [1.3, 2.2, 5.6 - 3.2 / STAIR, 5.6],
        0x4a4e52,
        &FO::default(),
    );
    b.slab_hole(
        l1.x0,
        l1.x1,
        l1.z0,
        l1.z1,
        6.4,
        [1.3, 2.2, 5.6 - 3.2 / STAIR, 5.6],
        deckc,
        &FO { roof: true, ..FO::default() },
    );
    b.wall_z(1.3, -1.0, 5.6 - 3.2 / STAIR, 4.0, 6.4, 7.4, &[], 0x5a5f63, &none);
    b.put("plotTable", 0.0, 6.4, -3.2, 0.0, None, Some([1.6, 2.4, 0.95]));
    b.put("flagChair", -1.5, 6.4, -5.8, PI + 0.3, None, Some([0.7, 0.7, 1.1]));
    b.put("plotBoard", 0.2, 6.4, 3.85, PI, Some(3.0), None);
    b.put("console", 2.1, 6.4, -1.2, -PI / 2.0, Some(1.4), Some([1.4, 0.7, 1.2]));
    b.man("officer", "stand", 0.9, 6.4, -3.2, -PI / 2.0, CrewAt { arms: Some("table"), ..crew_o() });
    b.man("sailor", "stand", 0.2, 6.4, 3.3, 0.0, CrewAt { arms: Some("point"), ..crew_o() });
    let s4 = [-2.3, -1.4, -2.6, -2.6 + 2.7 / STAIR];
    b.stair(s4[0], s4[1], s4[2], s4[3], 6.4, 9.1, 1.0, 0x6a7076);
    // ---- O-9: the navigation bridge
    let hatch_r = [1.6, 2.4, 3.0, 3.85];
    b.slab_hole(br.x0, br.x1, br.z0, br.z1, 9.1, s4, 0x3b3530, &FO::default());
    let roof = FO { roof: true, ..FO::default() };
    b.slab(l2.x0, l2.x1, l2.z0, br.z0, 9.0, deckc, &roof);
    b.slab(l2.x0, l2.x1, br.z1, 6.0, 9.0, deckc, &roof);
    b.wall_z(s4[1], 1.0, s4[2] - W, s4[3], 9.1, 10.1, &[], 0x5a5f63, &none);
    b.wall_x(s4[2], -1.0, s4[0] - 0.05, s4[1], 9.1, 10.1, &[], 0x5a5f63, &none);
    for sd in [-1.0f64, 1.0] {
        b.slab(
            if sd > 0.0 { 2.5 } else { -3.95 },
            if sd > 0.0 { 3.95 } else { -2.5 },
            wz(sd) - 1.2,
            wz(sd) + 1.2,
            9.12,
            deckc,
            &FO { wing: Some(sd as i8), roof: true, no_ceil: true, ..FO::default() },
        );
    }
    b.slab(-3.62, -2.3, -7.2, 5.2, 6.4, deckc, &FO { roof: true, no_ceil: true, ..FO::default() });
    b.door(DoorSpec {
        key: "wingP",
        u: br.x0 + W / 2.0,
        v: wz(-1.0),
        y: 9.1,
        w: 0.84,
        h: 1.85,
        ax: 'v',
        hinge: 1.0,
        swing: 1.0,
        kind: "wt",
        c: 0x8c9296,
        out: Some(-1.0),
        horizontal: false,
    });
    b.door(DoorSpec {
        key: "wingS",
        u: br.x1 - W / 2.0,
        v: -4.6,
        y: 9.1,
        w: 0.84,
        h: 1.85,
        ax: 'v',
        hinge: 1.0,
        swing: -1.0,
        kind: "wt",
        c: 0x8c9296,
        out: Some(1.0),
        horizontal: false,
    });
    b.put("helmStand", -0.2, 9.1, -3.75, 0.0, None, Some([0.65, 0.55, 1.3]));
    let wheel_at = [x_(-0.2), y_(9.1 + 1.05), z_(-3.6 + 0.12)];
    b.put("leeHelm", 0.85, 9.1, -3.7, 0.0, None, Some([0.95, 0.55, 1.2]));
    b.put("captainChair", -1.85, 9.1, -4.9, PI + 0.25, None, Some([0.75, 0.75, 1.3]));
    b.put("radarRepeater", 1.4, 9.1, -1.5, -0.6, None, Some([0.8, 0.8, 1.2]));
    b.put("radarRepeater", -0.75, 9.1, -1.35, 0.4, None, Some([0.8, 0.8, 1.2]));
    b.put("pelorus", -3.45, 9.12, wz(-1.0) - 0.6, 0.0, None, None);
    b.put("pelorus", 3.4, 9.12, wz(1.0) - 0.6, 0.0, None, None);
    b.put("chartTable", -0.5, 9.1, 3.1, PI, None, Some([1.6, 1.0, 0.95]));
    b.put("sillConsole", 0.0, 9.1, -5.55, 0.0, Some(4.7), Some([4.7, 0.6, 1.15]));
    b.put("binocs", 2.0, 9.1, -5.3, 0.0, None, None);
    b.put("phones", br.x1 - 0.2, 10.4, 0.8, -PI / 2.0, None, None);
    b.man(
        "sailor",
        "stand",
        -0.2,
        9.1,
        -3.0,
        PI,
        CrewAt { arms: Some("wheel"), hat: Some("white"), aside: Some([x_(-1.15), z_(-2.35), PI - 0.5]), ..crew_o() },
    );
    b.man("sailor", "stand", 1.2, 9.1, -3.4, PI + 0.35, CrewAt { arms: Some("side"), hat: Some("white"), ..crew_o() });
    b.man(
        "officer",
        "seated",
        -1.85,
        9.1,
        -4.9,
        PI + 0.25,
        CrewAt { hat: Some("ball"), seat_h: Some(0.85), ..crew_o() },
    );
    b.man("officer", "stand", 1.9, 9.1, -4.6, PI - 0.15, CrewAt { arms: Some("binocs"), ..crew_o() });
    b.door(DoorSpec {
        key: "hatch",
        u: 2.0,
        v: (hatch_r[2] + hatch_r[3]) / 2.0,
        y: 13.3,
        w: hatch_r[3] - hatch_r[2],
        h: hatch_r[1] - hatch_r[0],
        ax: 'v',
        hinge: -1.0,
        swing: 1.0,
        kind: "hatch",
        c: 0x8c9296,
        out: None,
        horizontal: true,
    });
    let roof_hatch = Floor {
        x0: x_(hatch_r[0]),
        x1: x_(hatch_r[1]),
        z0: z_(hatch_r[2]),
        z1: z_(hatch_r[3]),
        y: y_(13.3),
        c: deckc,
        hatch: true,
        ..Floor::default()
    };
    b.p.ladders.push(InLadder {
        name: "BRIDGE LADDER (HATCH)",
        lx: x_(2.0),
        lz: z_(3.83),
        yaw: PI,
        y0: y_(9.1),
        y1: y_(13.3),
        w: 0.5,
        top: [0.0, -1.3],
    });
    b.p.furn.push(Furn { k: "ladderIn", x: x_(2.0), z: z_(3.83), y0: y_(9.1), y1: y_(13.3), ..Furn::default() });
    b.slab_hole(-2.65, 2.65, -6.15, 4.15, 13.3, hatch_r, deckc, &roof);
    b.p.floors.push(roof_hatch);
    b.slab(-2.5, 2.65, -6.15, 0.4, 13.33, deckc, &roof);
    b.slab(-3.4, 1.0, 0.3, 4.9, 15.8, deckc, &roof);
    b.slab(-2.0, 2.2, 5.9, 10.4, 17.8, deckc, &roof);
    // ---- Pri-Fly
    use prifly as pf;
    let pf_out = ext_g(pf::GLASS);
    let d_pf = Gap { a: 1.55, b: 2.4, h: 1.9 };
    b.wall_z(pf::X0, 1.0, pf::Z0, pf::Z1, pf::Y, pf::TOP - 0.1, &[], pf::C, &pf_out);
    b.wall_z(pf::X1, -1.0, pf::Z0, pf::Z1, pf::Y, pf::TOP - 0.1, &[d_pf], pf::C, &ext);
    b.wall_x(pf::Z0, 1.0, pf::X0, pf::X1, pf::Y, pf::TOP - 0.1, &[], pf::C, &pf_out);
    b.wall_x(pf::Z1, -1.0, pf::X0, pf::X1, pf::Y, pf::TOP - 0.1, &[], pf::C, &pf_out);
    b.slab(pf::X0 + W, pf::X1 - W, pf::Z0 + W, pf::Z1 - W, pf::Y + 0.02, 0x4a5a4e, &FO::default());
    b.door(DoorSpec {
        key: "prifly",
        u: pf::X1 - W / 2.0,
        v: (d_pf.a + d_pf.b) / 2.0,
        y: pf::Y,
        w: d_pf.b - d_pf.a,
        h: d_pf.h,
        ax: 'v',
        hinge: -1.0,
        swing: -1.0,
        kind: "wt",
        c: 0x8c9296,
        out: Some(1.0),
        horizontal: false,
    });
    b.put("bossChair", -2.55, pf::Y, 1.55, -PI / 2.0, None, Some([0.8, 0.8, 1.4]));
    b.put("bossChair", -2.55, pf::Y, 3.55, -PI / 2.0, None, Some([0.8, 0.8, 1.4]));
    b.put("priflyConsole", -3.0, pf::Y, 2.6, -PI / 2.0, Some(4.2), Some([4.3, 0.55, 1.1]));
    b.put("statusBoard", -1.65, pf::Y, pf::Z1 - 0.22, PI, Some(2.7), Some([2.7, 0.12, 2.3]));
    b.put("phones", -1.2, pf::Y + 1.3, pf::Z0 + 0.2, 0.0, None, None);
    b.put("phones", 0.55, pf::Y + 1.3, pf::Z1 - 0.2, PI, None, None);
    b.put("tvSet", -1.7, pf::Y + 1.75, pf::Z0 + 0.4, 0.25, None, None);
    b.put("binocs", -1.6, pf::Y, 4.3, 0.0, None, None);
    b.man(
        "officer",
        "seated",
        -2.55,
        pf::Y,
        1.55,
        -PI / 2.0,
        CrewAt { look: Some("out"), seat_h: Some(1.0), hat: Some("ball"), ..crew_o() },
    );
    b.man(
        "officer",
        "seated",
        -2.55,
        pf::Y,
        3.55,
        -PI / 2.0,
        CrewAt { seat_h: Some(1.0), hat: Some("ball"), ..crew_o() },
    );
    b.man("sailor", "stand", -0.2, pf::Y, 2.6, -PI / 2.0 - 0.4, CrewAt { arms: Some("side"), ..crew_o() });
    // the island's port door, the punches
    b.door(DoorSpec {
        key: "port",
        u: bb.x0 + W / 2.0,
        v: -1.0,
        y: 0.0,
        w: d_port.b - d_port.a,
        h: d_port.h,
        ax: 'v',
        hinge: -1.0,
        swing: 1.0,
        kind: "wt",
        c: 0x2b2e32,
        out: Some(-1.0),
        horizontal: false,
    });
    let mut punches = vec![
        Punch {
            door: Some("port"),
            hangar: false,
            x: x_(bb.x0) - 0.14,
            z: z_(-1.0),
            y0: y_(0.0),
            y1: y_(1.9),
            w: d_port.b - d_port.a,
            nx: -1.0,
        },
        Punch {
            door: Some("wingP"),
            hangar: false,
            x: x_(br.x0) - 0.14,
            z: z_(wz(-1.0)),
            y0: y_(9.1),
            y1: y_(10.95),
            w: 0.84,
            nx: -1.0,
        },
        Punch {
            door: Some("wingS"),
            hangar: false,
            x: x_(br.x1) + 0.14,
            z: z_(-4.6),
            y0: y_(9.1),
            y1: y_(10.95),
            w: 0.84,
            nx: 1.0,
        },
        Punch {
            door: Some("prifly"),
            hangar: false,
            x: x_(pf::X1) + 0.14,
            z: z_(1.975),
            y0: y_(13.3),
            y1: y_(15.15),
            w: 0.8,
            nx: 1.0,
        },
    ];
    for o in &openings {
        punches.push(Punch {
            door: None,
            hangar: true,
            x: o.sd * 12.37,
            z: (o.z0 + o.z1) / 2.0,
            y0: h::Y,
            y1: h::Y + 2.6,
            w: o.z1 - o.z0,
            nx: o.sd,
        });
    }
    p.punches = punches;
    p.openings = openings;
    p.chains = chains;
    p.wheel_at = wheel_at;
    p.island_zone = [x_(-3.96), x_(3.96), z_(-9.3), z_(9.4), h::Y - 0.6];
    p.hangar_zone = [-14.06, 14.06, h::Z0, h::Z1, h::Y - 0.6, h::TOP + 0.1];
    p
}

impl IntPlan {
    /// `INT.zoneOf(lx, ly, lz)`: 'island' | 'hangar' | None.
    pub fn zone_of(&self, lx: f64, ly: f64, lz: f64) -> Option<&'static str> {
        let i = self.island_zone;
        if lx > i[0] && lx < i[1] && lz > i[2] && lz < i[3] && ly > i[4] {
            return Some("island");
        }
        let g = self.hangar_zone;
        if lz > g[2] && lz < g[3] && ly > g[4] && ly < g[5] {
            if lx.abs() < hangar::X + 0.05 {
                return Some("hangar");
            }
            for o in &self.openings {
                if lz > o.z0 && lz < o.z1 && (if o.sd > 0.0 { lx > 0.0 && lx < 14.06 } else { lx < 0.0 && lx > -14.06 })
                {
                    return Some("hangar");
                }
            }
        }
        None
    }

    /// `INT.floorAt(lx, ly, lz)`: the highest floor at or under ly in a zone (`None` outside the zones: the old deck
    /// rules apply; -inf when nothing is under ly). `hatch_a`: the roof hatch's opening (doors.js `D.a`).
    pub fn floor_at(&self, lx: f64, ly: f64, lz: f64, hatch_a: f64) -> Option<f64> {
        self.zone_of(lx, ly, lz)?;
        let mut best = f64::NEG_INFINITY;
        for f in &self.floors {
            if lx < f.x0 || lx > f.x1 || lz < f.z0 || lz > f.z1 {
                continue;
            }
            if f.hatch && hatch_a >= 0.5 {
                continue;
            }
            let mut y = f.y;
            if let Some(ry) = f.ry {
                let t = (lz - f.z0) / (f.z1 - f.z0);
                y = ry[0] + (ry[1] - ry[0]) * t;
            }
            if y <= ly + 1e-3 && y > best {
                best = y;
            }
        }
        Some(best)
    }

    /// `INT.stairAt(lx, ly, lz)`: on an inclined ladder.
    pub fn stair_at(&self, lx: f64, ly: f64, lz: f64) -> bool {
        if self.zone_of(lx, ly, lz).is_none() {
            return false;
        }
        for f in &self.floors {
            if let Some(ry) = f.ry
                && lx >= f.x0
                && lx <= f.x1
                && lz >= f.z0
                && lz <= f.z1
            {
                let y = ry[0] + (ry[1] - ry[0]) * (lz - f.z0) / (f.z1 - f.z0);
                if (y - ly).abs() < 0.35 {
                    return true;
                }
            }
        }
        false
    }

    /// `INT.boxes()`: the walls, the chains at the openings whose lift is not down (`lift_y(i)`), the doors' leaves as
    /// they stand (`door_a(key)`: doors.js `D.a`).
    pub fn boxes(&self, lift_y: &dyn Fn(usize) -> f64, door_a: &dyn Fn(&str) -> f64) -> Vec<[f64; 6]> {
        let mut out: Vec<[f64; 6]> = self.walls.iter().map(|w| w.b).collect();
        for (c, o) in self.chains.iter().zip(&self.openings) {
            // `!(L.y < H.y + 0.3)`: a NaN height keeps the chain up, as in the JS
            let down = lift_y(o.lift) < hangar::Y + 0.3;
            if !down {
                out.push(*c);
            }
        }
        for d in &self.doors {
            if let Some(b) = door_box(d, door_a(d.key)) {
                out.push(b);
            }
        }
        out
    }
}

/// `doorBox(D)`: a hinged leaf in the ship frame as an axis-aligned box (across the opening shut, against the wall
/// open), None for a hatch.
pub fn door_box(d: &DoorSpec, a: f64) -> Option<[f64; 6]> {
    if d.horizontal {
        return None;
    }
    let open = a > 0.45;
    let t = 0.08;
    let or1 = |v: f64| if v == 0.0 || v.is_nan() { 1.0 } else { v };
    if d.ax == 'v' {
        if !open {
            return Some([x_(d.u) - t, x_(d.u) + t, z_(d.v - d.w / 2.0), z_(d.v + d.w / 2.0), y_(d.y), y_(d.y + d.h)]);
        }
        let hz = d.v + or1(d.hinge) * d.w / 2.0;
        let sx = or1(d.swing);
        return Some([
            x_(d.u) + m::min(0.0, sx * d.w),
            x_(d.u) + m::max(0.0, sx * d.w),
            z_(hz) - t,
            z_(hz) + t,
            y_(d.y),
            y_(d.y + d.h),
        ]);
    }
    if !open {
        return Some([x_(d.u - d.w / 2.0), x_(d.u + d.w / 2.0), z_(d.v) - t, z_(d.v) + t, y_(d.y), y_(d.y + d.h)]);
    }
    let hx = d.u + or1(d.hinge) * d.w / 2.0;
    let sz = or1(d.swing);
    Some([
        x_(hx) - t,
        x_(hx) + t,
        z_(d.v) + m::min(0.0, sz * d.w),
        z_(d.v) + m::max(0.0, sz * d.w),
        y_(d.y),
        y_(d.y + d.h),
    ])
}
