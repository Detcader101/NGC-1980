//! `game/js/units/naval/kraken.js`: KRAKEN, the RUNAWAY's seized 2030s supercarrier (Ford-class style: the small
//! island far aft and outboard with flat radar arrays, no funnel, flush EMALS tracks, three arresting wires on the
//! angled deck, deck-edge elevators), refitted by the machines (ceramic sensor pods, cyan IFF strips, glyph stencils,
//! a crystalline spire, glowing conduits, autonomous tugs, RUNAWAY drones parked in rows).
//!
//! Deck contract (war.js deckY via `localDeck`): deck y = 8 inside [`DECK_POLY`]; island block |x - 10.5| < 2.9,
//! |z - 22| < 9, 13 m over the deck.

use crate::albatross::{build_hull, build_ladder_geo, deck_half as alb_deck_half, deck_mat, stern_ladder};
use crate::mounts::{Gun, MountModel, build_laser, build_ram, team_paint};
use crate::navkit::{
    DecalSheet, GlyphOpts, Grime, Kit, Lcg, StreakOpts, TextOpts, canvas_tex, draw_glyphs, draw_streak, draw_text,
    glow_mat, hull_mat, rng, shared, t, t_full, tp,
};
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Color, Matrix4, ObjId, Order, Vector2, Vector3};
use ngc_geo::extrude::shape_geometry;
use ngc_geo::path::Shape;
use ngc_geo::primitives::{SphereParams, cylinder_geometry, octahedron_geometry, sphere_geometry_with, torus_geometry};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Model};
use std::f64::consts::PI;

/// `KRK`
pub const KRK_TOWER_X: f64 = 10.5;
pub const KRK_TOWER_Z: f64 = 22.0;
pub const KRK_TOWER_H: f64 = 13.0;
const DECK: f64 = 8.0;
const GREY: u32 = 0x6d757b;
const GREY_D: u32 = 0x5b6268;
const CERAMIC: u32 = 0xd9dbd6;
const COMPOSITE: u32 = 0x2c3035;
const CYAN: u32 = 0x5fe6ff;
const GLASS: u32 = 0x18242c;

/// `DECK_POLY`: the flight deck outline (x starboard, z aft), the straight deck with the angled-deck sponson to port
/// and the starboard elevator bulges.
pub const DECK_POLY: [[f64; 2]; 25] = [
    [13.2, 60.0],
    [14.0, 40.0],
    [14.0, 10.0],
    [16.6, 8.0],
    [16.6, -6.0],
    [14.4, -8.0],
    [14.4, -10.0],
    [16.6, -12.0],
    [16.6, -26.0],
    [14.0, -28.0],
    [13.6, -40.0],
    [12.8, -52.0],
    [10.2, -61.0],
    [6.0, -65.2],
    [0.0, -66.0],
    [-6.0, -65.2],
    [-10.2, -61.0],
    [-12.8, -52.0],
    [-13.6, -40.0],
    [-14.2, -26.0],
    [-20.5, -14.0],
    [-22.5, 6.0],
    [-21.5, 30.0],
    [-18.5, 52.0],
    [-15.5, 60.0],
];

/// `ELEVS`: the elevators [x0, z0, x1, z1] (two starboard forward of the island, one to port aft).
pub const ELEVS: [[f64; 4]; 3] = [[10.0, -26.0, 16.6, -12.0], [10.0, -6.0, 16.6, 8.0], [-20.5, 34.0, -15.0, 48.0]];

fn in_poly(x: f64, z: f64, p: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = p.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, zi, xj, zj) = (p[i][0], p[i][1], p[j][0], p[j][1]);
        if (zi > z) != (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// `localDeck(lx, lz)`
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if lz > -66.0 && lz < 60.0 && lx > -23.0 && lx < 17.0 && in_poly(lx, lz, &DECK_POLY) {
        h = DECK;
    }
    if (lx - KRK_TOWER_X).abs() < 2.9 && (lz - KRK_TOWER_Z).abs() < 9.0 {
        h = DECK + KRK_TOWER_H;
    }
    h
}

/// `hullHalf(z)`: the symmetric hull's own deck edge under the overhangs.
pub fn hull_half(z: f64) -> f64 {
    m::min(alb_deck_half(z), 13.6)
}

/// The deck texture (deckTexture(): 640 x 2016, the canvas frame x -23..17, z -66..60): the renderer draws it.
pub const DECK_TEXTURE: &str = "kraken.deck";
pub const DECAL_TEXTURE: &str = "kraken.decals";
const X0: f64 = -23.0;
const X1: f64 = 17.0;
/// `DT_W`, `DT_H`: the deck texture's canvas size.
pub const DT_W: f64 = 640.0;
pub const DT_H: f64 = 2016.0;
const PXM: f64 = DT_H / 126.0;
/// `px(x)`: `(x - X0) * DT_W / (X1 - X0)`
fn px(x: f64) -> f64 {
    (x - X0) * DT_W / (X1 - X0)
}
/// `pz(z)`: `(z + 66) * PXM`
fn pz(z: f64) -> f64 {
    (z + 66.0) * PXM
}

/// `deckTexture()`: the flight deck's paint, [`DECK_TEXTURE`], 640 x 2016.
pub fn deck_texture(measure: &Measure) -> Tape {
    canvas_tex(DT_W, DT_H, measure, |x, w, h| draw_deck(x, w, h, &mut rng(81.0)))
}

/// `deckTexture()`'s drawing with its generator (`rng(81)` in the JS), call for call. It draws 121,170 numbers from
/// `r`: the patches (90 x 5), the grit (24,000 x 5), the tyre marks (70 x 6), the oil and soot (50 x 6); the painted
/// out "82"'s glyphs draw from their own `rng(5)`.
pub fn draw_deck(x: &mut Ctx2d, w: f64, h: f64, r: &mut Lcg) {
    x.set_fill_style("#383b3f");
    x.fill_rect(0.0, 0.0, w, h);
    for _ in 0..90 {
        let g = m::to_int32(48.0 + r.f() * 16.0);
        x.set_fill_style(&format!("rgba({},{},{},0.5)", g, g + 1, g + 3));
        let (a, b, c, d) = (r.f() * w, r.f() * h, 20.0 + r.f() * 160.0, 20.0 + r.f() * 120.0);
        x.fill_rect(a, b, c, d);
    }
    for _ in 0..24000 {
        let g = m::to_int32(42.0 + r.f() * 24.0);
        x.set_fill_style(&format!("rgb({},{},{})", g, g + 1, g + 3));
        let (a, b, c, d) = (r.f() * w, r.f() * h, 1.0 + r.f() * 2.0, 1.0 + r.f() * 2.0);
        x.fill_rect(a, b, c, d);
    }
    x.set_fill_style("rgba(18,18,20,0.5)");
    let mut zz = -64.0;
    while zz < 60.0 {
        let mut xx = -22.0;
        while xx < 17.0 {
            x.fill_rect(px(xx) - 1.5, pz(zz) - 1.5, 3.0, 3.0);
            xx += 1.6;
        }
        zz += 1.6;
    }
    let line = |x: &mut Ctx2d, x0: f64, z0: f64, x1: f64, z1: f64, col: &str, wpx: f64, dash: &[f64]| {
        x.set_stroke_style(col);
        x.set_line_width(wpx);
        x.set_line_dash(dash);
        x.begin_path();
        x.move_to(px(x0), pz(z0));
        x.line_to(px(x1), pz(z1));
        x.stroke();
        x.set_line_dash(&[]);
    };
    // angled deck landing area (axis from (-6, 58) to (-16, -10)): edges, dashed centreline, three AAG wires
    let ax = |t: f64, off: f64| -> [f64; 2] {
        let (x0, z0, x1, z1) = (-6.0, 58.0, -16.5, -12.0);
        let dx = x1 - x0;
        let dz = z1 - z0;
        let l = m::hypot2(dx, dz);
        [x0 + dx * t - dz / l * off, z0 + dz * t + dx / l * off]
    };
    {
        let (a, b) = (ax(0.0, -8.0), ax(1.0, -8.0));
        line(x, a[0], a[1], b[0], b[1], "#d8d8d0", 4.0, &[]);
        let (c, d) = (ax(0.0, 8.0), ax(1.0, 8.0));
        line(x, c[0], c[1], d[0], d[1], "#d8d8d0", 4.0, &[]);
        let (e, f) = (ax(0.0, 0.0), ax(1.0, 0.0));
        line(x, e[0], e[1], f[0], f[1], "#e8e8e0", 5.0, &[3.0 * PXM, 3.0 * PXM]);
    }
    {
        let (a, b) = (ax(0.0, 9.5), ax(0.75, 9.5));
        line(x, a[0], a[1], b[0], b[1], "#c4302a", 5.0, &[PXM, PXM]); // foul line
    }
    for t in [0.17, 0.22, 0.27] {
        let (a, b) = (ax(t, -8.5), ax(t, 8.5));
        line(x, a[0], a[1], b[0], b[1], "rgba(25,25,25,0.8)", 7.0, &[]);
    }
    for _ in 0..70 {
        let t = 0.08 + r.f() * 0.5;
        let o = (r.f() - 0.5) * 6.0;
        let [a0, b0] = ax(t, o);
        let t1 = t - 0.05 - r.f() * 0.12;
        let [a1, b1] = ax(t1, o + (r.f() - 0.5));
        x.set_stroke_style(&format!("rgba(14,14,14,{})", js_num_str(0.15 + r.f() * 0.25)));
        x.set_line_width(2.0 + r.f() * 4.0);
        x.begin_path();
        x.move_to(px(a0), pz(b0));
        x.line_to(px(a1), pz(b1));
        x.stroke();
    }
    // stern ramp stripes, four flush EMALS tracks (two bow, two waist on the angled deck)
    let mut xx = -15.0;
    while xx < 13.0 {
        x.set_fill_style(if m::round(xx) % 4.0 == 0.0 { "#d8d8d0" } else { "#b02a20" });
        x.fill_rect(px(xx), pz(58.6), 2.0 * DT_W / (X1 - X0), pz(60.0) - pz(58.6));
        xx += 2.0;
    }
    for [xa, za, xb, zb] in
        [[-3.0, -8.0, -3.0, -56.0], [5.0, -10.0, 5.0, -54.0], [-13.5, -6.0, -15.5, -40.0], [-8.5, 0.0, -11.5, -36.0]]
    {
        line(x, xa, za, xb, zb, "#141516", 4.0, &[]);
        line(x, xa - 0.35, za, xb - 0.35, zb, "#6c6e70", 1.5, &[]);
        line(x, xa + 0.35, za, xb + 0.35, zb, "#6c6e70", 1.5, &[]);
        line(x, xa, za + 2.0, xa, za + 5.0, "#d8b21e", 3.0, &[8.0, 6.0]);
    }
    // elevator outlines (starboard bulges and port aft), taxi lines
    for [x0, z0, x1, z1] in ELEVS {
        x.set_line_width(6.0);
        x.set_line_dash(&[14.0, 14.0]);
        x.set_stroke_style("#d8b21e");
        x.stroke_rect(px(x0), pz(z0), px(x1) - px(x0), pz(z1) - pz(z0));
        x.set_line_dash_offset(14.0);
        x.set_stroke_style("#151515");
        x.stroke_rect(px(x0), pz(z0), px(x1) - px(x0), pz(z1) - pz(z0));
        x.set_line_dash(&[]);
        x.set_line_dash_offset(0.0);
    }
    line(x, 8.0, -50.0, 8.0, 10.0, "#c9a51c", 3.0, &[]);
    line(x, 8.0, 10.0, 6.5, 40.0, "#c9a51c", 3.0, &[]);
    // the old hull number on the bow, crudely painted out and overpainted with machine glyphs
    x.save();
    x.set_fill_style("rgba(224,224,216,0.55)");
    x.set_font("bold 200px Liberation Sans, Arial, sans-serif");
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.translate(px(0.0), pz(-56.0));
    x.scale(1.0, 1.25);
    x.fill_text("82", 0.0, 0.0);
    x.restore();
    x.set_fill_style("rgba(40,43,46,0.9)");
    x.fill_rect(px(-9.0), pz(-62.0), px(9.0) - px(-9.0), 100.0);
    x.fill_rect(px(-8.0), pz(-53.0), px(8.0) - px(-8.0), 70.0);
    x.save();
    x.translate(px(-8.0), pz(-60.0));
    draw_glyphs(x, px(8.0) - px(-8.0), 150.0, &mut rng(5.0), &GlyphOpts { color: "rgba(120,235,255,0.85)", rows: 2 });
    x.restore();
    // RUNAWAY: glowing conduit channels across the deck (also built as geometry), and their scorched / bleached tracks
    x.set_stroke_style("rgba(160,220,230,0.18)");
    x.set_line_width(10.0);
    for zz in [-30.0, 12.0] {
        x.begin_path();
        x.move_to(px(-20.0), pz(zz));
        x.line_to(px(14.0), pz(zz + 3.0));
        x.stroke();
    }
    // oil and soot
    for _ in 0..50 {
        x.set_fill_style(&format!("rgba(16,15,14,{})", js_num_str(0.2 + r.f() * 0.3)));
        x.begin_path();
        let (a, b, c, d, e) = (r.f() * w, r.f() * h, 4.0 + r.f() * 14.0, 3.0 + r.f() * 10.0, r.f() * 3.0);
        x.ellipse(a, b, c, d, e, 0.0, 6.283);
        x.fill();
    }
}

/// `buildDeck()`'s geometry.
pub fn deck_geometry() -> BufferGeometry {
    let v: Vec<Vector2> = DECK_POLY.iter().map(|&[x, z]| Vector2::new(x, -z)).collect();
    let mut g = shape_geometry(&Shape::from_points(&v), 12);
    g.rotate_x(-PI / 2.0);
    let p = g.position().clone();
    let uv = g.attribute_mut("uv").unwrap();
    for i in 0..p.count() {
        uv.set_xy(i, (p.get_x(i) - X0) / (X1 - X0), 1.0 - (p.get_z(i) + 66.0) / 126.0);
    }
    g
}

/// `rwDroneGeos()`: the RUNAWAY ducted-fan flying wing (body + glow seams), parked on the deck.
pub fn rw_drone_geos() -> (BufferGeometry, BufferGeometry) {
    let mut b = Kit::with_wear(0.02);
    let mut gl = Kit::with_wear(0.0);
    let half: [[f64; 2]; 8] =
        [[0.0, -2.8], [1.0, -1.7], [4.6, 0.9], [4.6, 1.6], [3.0, 1.15], [2.0, 2.1], [0.9, 1.2], [0.0, 1.9]];
    let mut plan: Vec<[f64; 2]> = half.to_vec();
    plan.extend(half[1..half.len() - 1].iter().rev().map(|&[x, z]| [-x, z]));
    b.slab(&plan, 1.48, 1.78, CERAMIC, COMPOSITE);
    b.add_hex(
        &sphere_geometry_with(SphereParams {
            radius: 0.75,
            width_segments: 8.0,
            height_segments: 5.0,
            ..Default::default()
        }),
        CERAMIC,
        Some(&t_full(0.0, 1.72, -0.5, 0.0, 0.0, 0.0, 0.95, 0.42, 2.2, Order::XYZ)),
    );
    b.add_hex(
        &octahedron_geometry(0.38, 0),
        0x1d2024,
        Some(&t_full(0.0, 1.62, -2.5, 0.0, 0.0, 0.0, 1.0, 0.7, 1.0, Order::XYZ)),
    );
    for sd in [-1.0f64, 1.0] {
        b.add_hex(
            &torus_geometry(0.62, 0.12, 6.0, 14.0, PI * 2.0),
            COMPOSITE,
            Some(&t(sd * 1.75, 1.8, 0.2, PI / 2.0, 0.0, 0.0)),
        );
        b.cyl(0.56, 0.56, 0.05, 0x15171a, sd * 1.75, 1.8, 0.2, 0.0, 0.0, 0.0, 14.0);
        b.bx(0.12, 0.8, 0.12, COMPOSITE, sd * 1.0, 0.95, -1.0);
        b.bx(0.12, 0.8, 0.12, COMPOSITE, sd * 1.0, 0.95, 0.9);
        b.bx(0.14, 0.1, 2.6, COMPOSITE, sd * 1.0, 0.55, -0.05);
        gl.rod([sd * 1.05, 1.8, -1.68], [sd * 4.5, 1.8, 0.88], 0.035, CYAN, 4.0);
        gl.add_hex(
            &torus_geometry(0.66, 0.035, 4.0, 16.0, PI * 2.0),
            CYAN,
            Some(&t(sd * 1.75, 1.84, 0.2, PI / 2.0, 0.0, 0.0)),
        );
    }
    gl.add_hex(&torus_geometry(0.28, 0.045, 4.0, 10.0, PI * 2.0), CYAN, Some(&tp(0.0, 1.62, -2.82)));
    (b.geometry(), gl.geometry())
}

/// `pod(kit, glow, x, y, z, s = 1, yaw = 0)`: a RUNAWAY sensor pod.
fn pod(kit: &mut Kit, glow: &mut Kit, x: f64, y: f64, z: f64, s: f64, yaw: f64) {
    let mm = t(x, y, z, 0.0, yaw, 0.0);
    kit.push(&mm);
    glow.push(&mm);
    kit.bx(0.25 * s, 0.6 * s, 0.25 * s, COMPOSITE, 0.0, -0.3 * s, 0.0);
    kit.add_hex(
        &sphere_geometry_with(SphereParams {
            radius: 0.55 * s,
            width_segments: 8.0,
            height_segments: 6.0,
            ..Default::default()
        }),
        CERAMIC,
        Some(&t_full(0.0, 0.25 * s, 0.0, 0.0, 0.0, 0.0, 1.0, 0.8, 1.35, Order::XYZ)),
    );
    kit.add_hex(&octahedron_geometry(0.22 * s, 0), 0x16191c, Some(&tp(0.0, 0.3 * s, -0.7 * s)));
    glow.add_hex(
        &torus_geometry(0.5 * s, 0.035 * s, 4.0, 14.0, PI * 2.0),
        CYAN,
        Some(&t(0.0, 0.25 * s, 0.0, PI / 2.0, 0.0, 0.0)),
    );
    kit.pop();
    glow.pop();
}

/// A mount on the KRAKEN (`parts.mounts`).
#[derive(Clone, Debug, PartialEq)]
pub struct KrakenMount {
    pub kind: &'static str,
    pub pos: Vector3,
    pub dir: Vector3,
    pub node: ObjId,
    pub gun: usize,
}

/// The KRAKEN.
pub struct Kraken {
    pub model: Model,
    pub hull: ObjId,
    pub deck: ObjId,
    pub decals: ObjId,
    pub lights: ObjId,
    /// the parked drones: body and glow InstancedMeshes (9 each)
    pub drones: ObjId,
    pub drone_glow: ObjId,
    pub tower: ObjId,
    pub band: ObjId,
    pub dish: ObjId,
    pub lamp: ObjId,
    pub guns: Vec<Gun>,
    pub mounts: Vec<KrakenMount>,
    pub team: String,
    /// the decal atlas: its cells and their drawings (`draw_canvas`)
    pub sheet: DecalSheet,
    pub bow: Vector3,
    pub stern: Vector3,
}

fn grime() -> Grime {
    Box::new(|x: f64, y: f64, _z: f64, c: &mut Color, r: &mut Lcg| {
        if y < -0.7 {
            *c = Color::from_hex(0x4a2220 as f64);
        } else if y < 0.7 {
            *c = Color::from_hex(0x1a1b1d as f64);
        } else if y < 2.6 && x.abs() > 6.0 {
            *c = c.multiply_scalar(0.8 + r.f() * 0.06);
        }
        if y > 0.7 && r.f() < 0.25 {
            *c = c.multiply_scalar(0.9 + r.f() * 0.08);
        }
    })
}

fn tri_geo(pos: &[f64]) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    g
}

/// `buildKraken(opts)`
pub fn build_kraken() -> Kraken {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "KRAKEN".into();
    let hull_key = shared(&mut md, "hull", hull_mat);
    let mut kit = Kit::new(0.05, 9.0, Some(grime()));
    let mut glow = Kit::with_wear(0.0);
    let mut sheet = DecalSheet::new(1024.0, 8.0, 8.0);
    build_hull(&mut kit, &hull_half, GREY, GREY_D, true);
    // the flight deck's underside wherever it overhangs the hull, and its edge fascia
    kit.floor(&DECK_POLY, DECK - 0.9, Color::from_hex(GREY_D as f64), true);
    let n = DECK_POLY.len();
    for i in 0..n {
        let a = DECK_POLY[i];
        let b = DECK_POLY[(i + 1) % n];
        let mx = (a[0] + b[0]) / 2.0;
        let mz = (a[1] + b[1]) / 2.0;
        let l = m::hypot2(b[0] - a[0], b[1] - a[1]);
        if l < 0.2 || (mx.abs() < hull_half(mz) + 0.15 && mz > -40.0) || mz > 59.5 {
            continue;
        }
        let yaw = m::atan2(b[0] - a[0], b[1] - a[1]);
        kit.box_r(0.25, 0.9, l + 0.1, GREY, mx, DECK - 0.45, mz, 0.0, yaw, 0.0);
    }
    let mut z = -14.0;
    while z <= 56.0 {
        let xo = if z < -8.0 {
            -18.0
        } else if z < 40.0 {
            -21.0
        } else {
            -18.0
        };
        kit.rod([-11.8, 3.5, z], [xo, DECK - 1.0, z], 0.3, GREY_D, 5.0);
        z += 10.0;
    }
    for [z0, z1] in [[-26.0, -12.0], [-6.0, 8.0]] {
        kit.bx(0.12, 2.8, z1 - z0, 0x1d2023, 12.25, 5.3, (z0 + z1) / 2.0);
        kit.bx(0.16, 1.0, z1 - z0, 0x5a6167, 12.28, 6.2, (z0 + z1) / 2.0);
    }
    kit.bx(5.5, 0.9, 14.0, GREY, -17.8, DECK - 1.0, 41.0); // port aft elevator
    // the island
    let tw_m = tp(KRK_TOWER_X, DECK, KRK_TOWER_Z);
    kit.push(&tw_m);
    glow.push(&tw_m);
    kit.bx(5.2, 4.2, 15.6, GREY, 0.0, 2.1, 0.4);
    kit.bx(5.0, 3.4, 13.4, GREY, 0.0, 5.9, -0.4);
    kit.bx(5.4, 2.4, 9.8, GREY, 0.0, 8.8, -1.6);
    kit.bx(5.45, 1.0, 9.85, GLASS, 0.0, 8.9, -1.6);
    kit.bx(4.4, 2.2, 4.4, GREY, -0.4, 11.1, 3.6);
    kit.bx(4.5, 0.8, 4.5, GLASS, -0.4, 11.2, 3.6);
    kit.bx(4.6, 3.4, 7.0, GREY, 0.0, 11.7, -2.6);
    kit.bx(4.2, 0.3, 6.6, GREY_D, 0.0, 13.5, -2.6);
    for [rx, rz, yaw] in [[-2.36, -3.4, -PI / 2.0], [2.36, -3.4, PI / 2.0], [0.0, 0.95, PI]] {
        kit.add_hex(
            &cylinder_geometry(1.35, 1.35, 0.22, 6.0),
            0x7b8389,
            Some(&t_full(rx, 11.8, rz, PI / 2.0, yaw, 0.0, 1.0, 1.0, 1.0, Order::YXZ)),
        );
        kit.add_hex(
            &cylinder_geometry(1.15, 1.15, 0.26, 6.0),
            0x3b4247,
            Some(&t_full(rx, 11.8, rz, PI / 2.0, yaw, 0.0, 1.0, 1.0, 1.0, Order::YXZ)),
        );
    }
    kit.add_hex(&cylinder_geometry(0.5, 0.9, 6.0, 4.0), GREY_D, Some(&t(0.0, 16.4, -2.6, 0.0, PI / 4.0, 0.0)));
    kit.rod([0.0, 19.4, -2.6], [0.0, 23.5, -2.6], 0.18, GREY_D, 6.0);
    kit.bx(2.4, 0.2, 2.4, GREY_D, 0.0, 17.6, -2.6);
    kit.bx(3.6, 0.12, 0.25, GREY_D, 0.0, 20.6, -2.6);
    kit.cyl(0.4, 0.4, 0.9, 0xb0b4b0, 0.0, 23.9, -2.6, 0.0, 0.0, 0.0, 8.0);
    // RUNAWAY additions on the island
    kit.cyl(0.9, 1.1, 0.8, COMPOSITE, 1.0, 10.4, 3.4, 0.0, 0.0, 0.0, 6.0);
    kit.add_hex(
        &octahedron_geometry(1.0, 0),
        0xc8e8ee,
        Some(&t_full(1.0, 13.6, 3.4, 0.0, 0.3, 0.0, 0.45, 3.2, 0.45, Order::XYZ)),
    );
    glow.add_hex(
        &octahedron_geometry(1.0, 0),
        0x7ff0ff,
        Some(&t_full(1.0, 13.6, 3.4, 0.0, 0.3, 0.0, 0.18, 3.3, 0.18, Order::XYZ)),
    );
    glow.bx(5.25, 0.18, 0.06, CYAN, 0.0, 4.25, -7.43);
    glow.bx(0.06, 0.18, 15.7, CYAN, 2.62, 4.25, 0.4);
    glow.bx(0.06, 0.18, 15.7, CYAN, -2.62, 4.25, 0.4);
    pod(&mut kit, &mut glow, 2.9, 10.6, -4.0, 1.1, PI / 2.0);
    pod(&mut kit, &mut glow, -2.9, 10.6, -4.0, 1.1, -PI / 2.0);
    pod(&mut kit, &mut glow, -1.6, 12.85, 4.4, 1.0, PI);
    let num = sheet.draw(
        0,
        2.0,
        1.0,
        "drawText '82' { size: 0.95, shadow: '#151515', stretch: 0.9 }, painted over (rgba(52,56,60,0.85) band), drawGlyphs rng(3) { rows: 3, color: 'rgba(120,235,255,0.9)' }",
        |x, w, h| {
            draw_text(x, w, h, "82", &TextOpts { size: 0.95, shadow: Some("#151515"), stretch: 0.9, ..TextOpts::default() });
            x.set_fill_style("rgba(52,56,60,0.85)");
            x.fill_rect(w * 0.05, h * 0.3, w * 0.9, h * 0.42);
            draw_glyphs(x, w, h, &mut rng(3.0), &GlyphOpts { rows: 3, color: "rgba(120,235,255,0.9)" });
        },
    );
    let mk = kit.top();
    sheet.place(num, &Matrix4::multiply_matrices(&mk, &t(2.62, 6.2, 2.2, 0.0, PI / 2.0, 0.0)), 6.0, 4.0, false);
    sheet.place(num, &Matrix4::multiply_matrices(&mk, &t(-2.62, 6.2, 2.2, 0.0, -PI / 2.0, 0.0)), 6.0, 4.0, true);
    let rs = sheet.draw(3, 1.0, 2.0, "drawStreak rng(14) { a: 0.75, n: 5 }", |x, w, h| {
        draw_streak(x, w, h, &mut rng(14.0), &StreakOpts { a: 0.75, n: 5, ..StreakOpts::default() })
    });
    for zz in [-6.0, -2.0, 3.0, 6.5] {
        sheet.place(rs, &Matrix4::multiply_matrices(&mk, &t(2.63, 7.3, zz, 0.0, PI / 2.0, 0.0)), 1.5, 3.0, false);
        sheet.place(rs, &Matrix4::multiply_matrices(&mk, &t(-2.63, 7.3, zz, 0.0, -PI / 2.0, 0.0)), 1.5, 3.0, false);
    }
    for [x, y, z] in [[0.0, 24.4, -2.6], [-1.8, 20.7, -2.6], [1.8, 20.7, -2.6]] {
        glow.bx(0.18, 0.18, 0.18, 0xff2a1a, x, y, z);
    }
    kit.pop();
    glow.pop();
    // deck: wires, catapult shuttles, conduits, the IFF strip, pods round the edge, deck tugs
    let ax = |tt: f64, off: f64| -> [f64; 2] {
        let (x0, z0, x1, z1) = (-6.0, 58.0, -16.5, -12.0);
        let dx = x1 - x0;
        let dz = z1 - z0;
        let l = m::hypot2(dx, dz);
        [x0 + dx * tt - dz / l * off, z0 + dz * tt + dx / l * off]
    };
    for tt in [0.17, 0.22, 0.27] {
        let (a, b) = (ax(tt, -8.5), ax(tt, 8.5));
        kit.rod([a[0], DECK + 0.12, a[1]], [b[0], DECK + 0.12, b[1]], 0.045, 0x3a3a38, 4.0);
    }
    for [x, z] in [[-3.0, -12.0], [5.0, -14.0], [-13.6, -10.0], [-8.7, -4.0]] {
        kit.bx(0.45, 0.18, 0.9, 0x50555a, x, DECK + 0.08, z);
    }
    for zz in [-30.0, 12.0] {
        let a = -m::atan2(3.0, 34.0);
        kit.box_r(34.0, 0.22, 0.6, COMPOSITE, -3.0, DECK + 0.1, zz + 1.5, 0.0, a, 0.0);
        glow.box_r(34.0, 0.06, 0.18, CYAN, -3.0, DECK + 0.23, zz + 1.5, 0.0, a, 0.0);
    }
    for i in 0..n {
        let a = DECK_POLY[i];
        let b = DECK_POLY[(i + 1) % n];
        let l = m::hypot2(b[0] - a[0], b[1] - a[1]);
        if l < 0.5 || (a[1] > 59.0 && b[1] > 59.0) {
            continue;
        }
        glow.box_r(
            0.12,
            0.14,
            l,
            CYAN,
            (a[0] + b[0]) / 2.0,
            DECK - 0.25,
            (a[1] + b[1]) / 2.0,
            0.0,
            m::atan2(b[0] - a[0], b[1] - a[1]),
            0.0,
        );
    }
    for [x, z, s] in [
        [14.6, -34.0, 1.2],
        [-14.9, -24.0, 1.2],
        [14.4, 48.0, 1.1],
        [-19.2, 50.0, 1.2],
        [-22.9, 10.0, 1.3],
        [6.0, -62.0, 1.0],
        [-6.0, -62.0, 1.0],
    ] {
        pod(&mut kit, &mut glow, x, DECK + 0.6, z, s, m::atan2(-x, -z));
    }
    let mut z = -40.0;
    while z < 56.0 {
        glow.bx(0.25, 0.06, 0.25, 0xc8f4ff, 13.6, DECK + 0.03, z);
        z += 6.0;
    }
    let nm = sheet.draw(
        16,
        8.0,
        1.0,
        "drawText 'DORIS MILLER' { size: 0.55, color: 'rgba(225,225,215,0.5)' }, painted out (rgba(45,48,52,0.8)), drawGlyphs rng(8) { rows: 1 }",
        |x, w, h| {
            draw_text(x, w, h, "DORIS MILLER", &TextOpts { size: 0.55, color: "rgba(225,225,215,0.5)", ..TextOpts::default() });
            x.set_fill_style("rgba(45,48,52,0.8)");
            x.fill_rect(w * 0.15, h * 0.22, w * 0.7, h * 0.56);
            x.save();
            x.translate(w * 0.18, h * 0.15);
            draw_glyphs(x, w * 0.64, h * 0.7, &mut rng(8.0), &GlyphOpts { rows: 1, ..GlyphOpts::default() });
            x.restore();
        },
    );
    sheet.place(nm, &tp(0.0, 4.4, 57.06), 14.0, 1.75, false);
    let rust = sheet.draw(24, 1.0, 3.0, "drawStreak rng(23) { a: 0.85, n: 7 }", |x, w, h| {
        draw_streak(x, w, h, &mut rng(23.0), &StreakOpts { a: 0.85, n: 7, ..StreakOpts::default() })
    });
    let mut rr = rng(66.0);
    for sd in [-1.0f64, 1.0] {
        sheet.place(rust, &t(sd * 7.0, 2.6, -55.6, 0.0, sd * (PI / 2.0 - 0.55), 0.0), 2.2, 4.4, sd < 0.0);
        let mut z = -44.0;
        while z < 54.0 {
            let y = 5.4 - rr.f() * 0.5;
            let mm = t(sd * 12.27, y, z, 0.0, sd * PI / 2.0, 0.0);
            let w = 1.0 + rr.f() * 0.8;
            let h = 2.6 + rr.f() * 1.4;
            sheet.place(rust, &mm, w, h, sd < 0.0);
            z += 4.0 + rr.f() * 5.0;
        }
    }
    for sd in [-1.0f64, 1.0] {
        kit.cyl(0.55, 0.55, 0.6, 0x111111, sd * 6.3, 4.6, -56.5, 0.0, 0.0, PI / 2.0 - sd * 0.3, 10.0);
    }
    // deck tugs (autonomous, parked) and RUNAWAY cargo pallets
    for [x, z, yaw] in [[11.5, -2.0, 0.2], [-19.0, 22.0, 1.4], [9.5, 44.0, 3.0]] {
        kit.push(&t(x, DECK, z, 0.0, yaw, 0.0));
        kit.bx(1.8, 0.7, 3.0, COMPOSITE, 0.0, 0.55, 0.0);
        kit.bx(1.5, 0.3, 1.0, CERAMIC, 0.0, 1.05, -0.6);
        glow.push(&kit.top());
        glow.bx(1.82, 0.06, 0.06, CYAN, 0.0, 0.75, -1.52);
        glow.pop();
        for [wx, wz] in [[-0.9, -1.0], [0.9, -1.0], [-0.9, 1.0], [0.9, 1.0]] {
            kit.cyl(0.32, 0.32, 0.3, 0x141414, wx, 0.32, wz, 0.0, 0.0, PI / 2.0, 8.0);
        }
        kit.pop();
    }
    for i in 0..6 {
        let x = 9.0 + (i % 2) as f64 * 2.4;
        let z = 2.0 + (i / 2) as f64 * 2.6;
        kit.bx(2.1, 1.4, 2.2, if i % 3 != 0 { 0x4a5058 } else { 0x3b4148 }, x, DECK + 0.7, z);
        glow.bx(2.12, 0.06, 0.06, CYAN, x, DECK + 1.2, z - 1.11);
    }
    struct Spot {
        kind: &'static str,
        x: f64,
        z: f64,
        y: f64,
        out: [f64; 3],
    }
    let mounts_at = [
        Spot { kind: "ram", x: 15.6, z: -38.0, y: DECK - 1.2, out: [1.0, 0.0, -0.5] },
        Spot { kind: "ram", x: -15.4, z: -32.0, y: DECK - 1.2, out: [-1.0, 0.0, -0.5] },
        Spot { kind: "laser", x: -19.4, z: 56.0, y: DECK - 1.0, out: [-1.0, 0.0, 0.6] },
        Spot { kind: "laser", x: 15.4, z: 54.0, y: DECK - 1.0, out: [1.0, 0.0, 0.6] },
    ];
    for sp in &mounts_at {
        let sd = m::sign(sp.x);
        kit.bx(4.2, 0.35, 4.6, GREY, sp.x - sd * 0.6, sp.y - 0.18, sp.z);
        let geo =
            tri_geo(&[0.0, 0.0, 0.0, 0.0, -3.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -3.0, 0.0]);
        kit.add_hex(
            &geo,
            GREY_D,
            Some(&t_full(sd * 12.0, sp.y - 0.3, sp.z, 0.0, 0.0, 0.0, sd * (sp.x.abs() - 12.5), 1.0, 1.0, Order::XYZ)),
        );
    }
    build_ladder_geo(&mut kit, &stern_ladder());
    let hull = md.add_mesh(g, "kraken-hull", kit.geometry(), &hull_key);
    let mut dm = deck_mat(DECK_TEXTURE);
    dm.key = "deck".into();
    md.add_material(dm);
    let deck = md.add_mesh(g, "flightdeck", deck_geometry(), "deck");
    md.graph[deck].position.y = DECK + 0.01;
    let decals = sheet.mesh(&mut md, g, "", DECAL_TEXTURE, "decal");
    let glow_key = shared(&mut md, "glow", glow_mat);
    let lights = md.add_mesh(g, "", glow.geometry(), &glow_key);
    // parked RUNAWAY drones: rows on the bow and aft starboard
    let (body, dglow) = rw_drone_geos();
    let mut spots: Vec<[f64; 3]> = Vec::new();
    for i in 0..4 {
        spots.push([8.6, -50.0 + i as f64 * 9.5, -0.6]);
    }
    for i in 0..3 {
        spots.push([-9.5 + i as f64 * 0.4, -52.0 + i as f64 * 8.5, 0.5]);
    }
    for i in 0..2 {
        spots.push([10.5, 36.0 + i as f64 * 9.0, -0.4]);
    }
    let mats: Vec<Matrix4> = spots.iter().map(|&[x, z, yw]| t(x, DECK, z, 0.0, yw, 0.0)).collect();
    let drones = md.add_mesh(g, "parked-rw-drones", body, &hull_key);
    let drone_glow = md.add_mesh(g, "", dglow, &glow_key);
    for o in [drones, drone_glow] {
        md.instances.push((o, mats.clone()));
        md.scene.meshes.get_mut(&o).unwrap().eligible = false;
    }
    // the tower group (radars) and the beacon
    let tw = md.add_group(g, "");
    md.graph[tw].position = Vector3::new(KRK_TOWER_X, DECK, KRK_TOWER_Z);
    let band = md.add_group(tw, "");
    let dish = md.add_group(tw, "");
    md.graph[dish].position = Vector3::new(0.0, 17.75, -2.6);
    {
        let mut k = Kit::with_wear(0.0);
        k.bx(2.4, 0.9, 0.18, 0x8a9298, 0.0, 0.6, 0.0);
        k.bx(2.2, 0.75, 0.05, 0x30363b, 0.0, 0.6, -0.12);
        k.cyl(0.15, 0.2, 0.5, GREY_D, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 6.0);
        md.add_mesh(dish, "", k.geometry(), &hull_key);
    }
    md.add_material(Material {
        key: "lamp".into(),
        kind: MaterialKind::Basic,
        color: Color::from_hex(0x66f0ff as f64),
        ..Material::default()
    });
    let lamp = md.add_mesh(
        tw,
        "",
        sphere_geometry_with(SphereParams {
            radius: 0.3,
            width_segments: 6.0,
            height_segments: 4.0,
            ..Default::default()
        }),
        "lamp",
    );
    md.graph[lamp].position = Vector3::new(1.0, 17.2, 3.4);
    // weapon mounts: seized RAM launchers forward, RUNAWAY lasers aft
    let team = team_paint(0xff3322);
    let mut guns = Vec::new();
    let mut mounts = Vec::new();
    for (i, sp) in mounts_at.iter().enumerate() {
        let gun: MountModel =
            if sp.kind == "ram" { build_ram(Some(team.clone())) } else { build_laser(Some(team.clone()), 1.2) };
        let a = m::atan2(-sp.out[0], -sp.out[2]);
        let gn = gun.attach(&mut md, g, &format!("gun{i}/"), "team", Vector3::new(sp.x, sp.y, sp.z), Some(a));
        mounts.push(KrakenMount {
            kind: sp.kind,
            pos: Vector3::new(sp.x, sp.y, sp.z),
            dir: Vector3::new(sp.out[0], sp.out[1], sp.out[2]).normalize(),
            node: gn.node,
            gun: i,
        });
        guns.push(gn);
    }
    Kraken {
        model: md,
        hull,
        deck,
        decals,
        lights,
        drones,
        drone_glow,
        tower: tw,
        band,
        dish,
        lamp,
        guns,
        mounts,
        team: "team".into(),
        sheet,
        bow: Vector3::new(0.0, 1.0, -60.0),
        stern: Vector3::new(0.0, 0.0, 57.0),
    }
}

impl Kraken {
    /// The canvas textures the KRAKEN's materials name, in the JS's creation order: the decal sheet's (`new
    /// DecalSheet` at the start of buildKraken), then the deck's (`deckTexture()` in buildDeck).
    pub fn canvas_names(&self) -> Vec<String> {
        vec![DECAL_TEXTURE.to_string(), DECK_TEXTURE.to_string()]
    }

    /// The named canvas as the JS has it once the ship is built: [`DECK_TEXTURE`] (640 x 2016) or [`DECAL_TEXTURE`]
    /// (1024 x 1024). Both static. `None` for any other name.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        match name {
            DECK_TEXTURE => Some(deck_texture(measure)),
            DECAL_TEXTURE => Some(self.sheet.tape(measure)),
            _ => None,
        }
    }

    /// `parts.tick(dt, t)`: the guns' timers, the beacon blinking (`t % 1.1 < 0.5`).
    pub fn tick(&mut self, dt: f64, t: f64) {
        for gun in self.guns.iter_mut() {
            gun.tick(&mut self.model.graph, dt);
        }
        self.model.graph[self.lamp].visible = (t % 1.1) < 0.5;
    }
}
