//! `game/js/units/naval/leviathan.js`: RW-9 LEVIATHAN, the RUNAWAY railgun monitor (a 96 m wave-piercing tumblehome
//! hull, ceramic upper works over dark composite, cyan seams, the sensor blade to starboard, the power spine aft; three
//! railgun turrets that train and elevate, four point-defence lasers).
//!
//! Deck contract (war.js deckY via `localDeck`): deck y = 5 inside the hull outline ([`deck_half`]); the sensor blade
//! block |x - 2.6| < 3.6, -6 < z < 12 stands 11 m above it.

use crate::mounts::{Gun, build_laser, team_paint};
use crate::navkit::{DecalSheet, GlyphOpts, Kit, Lcg, draw_glyphs, glow_mat, hull_mat, rng, shared, t, t_full, tp};
use ngc_canvas::{Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Graph, ObjId, Order, Vector3};
use ngc_geo::extrude::shape_geometry;
use ngc_geo::path::Shape;
use ngc_geo::primitives::{SphereParams, cylinder_geometry, octahedron_geometry, sphere_geometry_with, torus_geometry};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Model};
use std::f64::consts::PI;

/// `LEV`
pub const LEV_L: f64 = 96.0;
pub const LEV_W: f64 = 16.0;
pub const DECK: f64 = 5.0;
const CER: u32 = 0xcfd2cd;
const CER_D: u32 = 0xa9ada9;
const COMP: u32 = 0x23272c;
const COMP_L: u32 = 0x353a40;
const CYAN: u32 = 0x6fe8ff;
const DARKG: u32 = 0x14171a;

/// `deckHalf(lz)`: the wave-piercing bow narrows to a point, a rounded stern.
pub fn deck_half(lz: f64) -> f64 {
    if lz < -38.0 || lz > 47.0 {
        return 0.0;
    }
    if lz < -6.0 {
        return 6.0 * m::pow((lz + 38.0) / 32.0, 0.55);
    }
    if lz > 38.0 {
        // `** 2`: V8 and fdlibm return x * x for an exponent of 2
        let q = (lz - 38.0) / 9.5;
        return 6.0 * (m::max(0.0, 1.0 - q * q) * 0.7 + 0.3).sqrt();
    }
    6.0
}

/// `localDeck(lx, lz)`
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if lx.abs() < deck_half(lz) {
        h = DECK;
    }
    if (lx - 2.6).abs() < 3.6 && lz > -6.0 && lz < 12.0 {
        h = DECK + 11.0;
    }
    h
}

/// `parts.waterHalf(z)`
pub fn water_half(z: f64) -> f64 {
    if z < -50.0 {
        0.0
    } else if z < -6.0 {
        7.2 * m::pow((z + 50.0) / 44.0, 0.65)
    } else {
        7.2
    }
}

/// `hull(kit, glow)`: the rings (x, y, z), lofted both sides, the transom, the sloped stern deck, the ceramic deck and
/// its seams, the knuckle's emissive seams.
fn hull(kit: &mut Kit, glow: &mut Kit) -> Vec<Vec<[f64; 3]>> {
    let zs = [
        48.6, 47.0, 45.0, 40.0, 30.0, 15.0, 0.0, -10.0, -20.0, -28.0, -34.0, -37.9, -40.0, -42.0, -44.0, -46.0, -48.0,
        -50.0,
    ];
    let rings: Vec<Vec<[f64; 3]>> = zs
        .iter()
        .map(|&z| {
            let dh = m::max(0.05, deck_half(m::max(-38.0, m::min(47.0, z))));
            let mut wl = m::min(7.2, dh * 1.2 + 0.1);
            if z < -6.0 {
                wl = 7.2 * m::pow(m::max(0.0, (z + 50.0) / 44.0), 0.65);
            }
            if z > 40.0 {
                wl = m::min(wl, 6.8);
            }
            let top = if z < -38.0 {
                DECK * m::max(0.0, (z + 50.0) / 12.0)
            } else if z > 47.0 {
                4.2
            } else {
                DECK
            };
            let yb = if z < -40.0 {
                -3.4 * m::max(0.0, (z + 50.0) / 10.0)
            } else if z > 47.0 {
                -1.4
            } else {
                -3.4
            };
            let mut pts = [
                [0.0, yb],
                [wl * 0.7, yb],
                [wl * 0.96, m::min(-1.5, top * 0.1)],
                [wl, m::min(0.0, top * 0.3)],
                [wl * 0.97, m::min(0.9, top * 0.5)],
                [dh + (wl - dh) * 0.4, top * 0.6],
                [dh + (wl - dh) * 0.15, top * 0.86],
                [m::max(0.05, dh), top],
            ];
            if z < -38.0 {
                for p in pts.iter_mut() {
                    p[0] = m::min(p[0], wl * 0.97 * (1.0 - m::max(0.0, p[1]) / m::max(0.1, top) * 0.7));
                }
            }
            pts.iter().map(|&[x, y]| [x, y, z]).collect()
        })
        .collect();
    for sd in [1.0f64, -1.0] {
        let mut r: Vec<Vec<[f64; 3]>> =
            rings.iter().map(|r| r.iter().map(|&[x, y, z]| [x * sd, y, z]).collect()).collect();
        if sd < 0.0 {
            r.reverse();
        }
        kit.loft(&r, COMP);
    }
    // transom
    let st = &rings[0];
    let mut ol: Vec<ngc_core::three::Vector2> = st.iter().map(|p| ngc_core::three::Vector2::new(p[0], p[1])).collect();
    ol.extend(st.iter().rev().map(|p| ngc_core::three::Vector2::new(-p[0], p[1])));
    kit.add_hex(&shape_geometry(&Shape::from_points(&ol), 12), COMP_L, Some(&tp(0.0, 0.0, 48.6)));
    // the sloped stern deck between the transom top and the deck edge
    {
        let a = deck_half(46.9);
        let b = st[7][0];
        let q = [a, DECK, 47.0, -a, DECK, 47.0, -b, 4.2, 48.6, a, DECK, 47.0, -b, 4.2, 48.6, b, 4.2, 48.6];
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&q, 3));
        kit.add_hex(&g, CER_D, None);
    }
    // the deck
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let mut z = 47.0;
    while z >= -44.0 {
        pts.push([deck_half(z), z]);
        z -= 1.0;
    }
    let mut z = -44.0;
    while z <= 47.0 {
        pts.push([-deck_half(z), z]);
        z += 1.0;
    }
    kit.floor(&pts, DECK + 0.01, Color::from_hex(CER_D as f64), false);
    let mut z = -36.0;
    while z < 44.0 {
        let w = deck_half(z) * 2.0;
        glow.bx(w * 0.98, 0.03, 0.08, 0x3a6c78, 0.0, DECK + 0.03, z);
        z += 6.0;
    }
    // emissive seams along the hull knuckle and the waterline boot
    for sd in [1.0f64, -1.0] {
        for i in 2..rings.len() - 2 {
            let a = rings[i][5];
            let b = rings[i + 1][5];
            let l = m::hypot2(b[0] - a[0], b[2] - a[2]);
            glow.box_r(
                0.06,
                0.1,
                l,
                CYAN,
                sd * (a[0] + b[0]) / 2.0 + sd * 0.05,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
                0.0,
                m::atan2(sd * (b[0] - a[0]), b[2] - a[2]),
                0.0,
            );
        }
    }
    rings
}

/// A railgun turret: its group, the pitching cradle (`userData.barrels`), the glowing bore, the heat.
#[derive(Clone, Debug, PartialEq)]
pub struct RailTurret {
    pub node: ObjId,
    pub barrels: ObjId,
    pub bore: ObjId,
    /// the bore's material key (its opacity and colour follow the heat)
    pub bore_mat: String,
    pub heat: f64,
    pub aft: bool,
}

impl RailTurret {
    /// `userData.fire()`: the cradle kicks back, the bore flares.
    pub fn fire(&mut self, g: &mut Graph) {
        self.heat = 1.0;
        g[self.barrels].position.z = 1.0;
    }

    /// `userData.tick(dt)`: the bore cools, the cradle runs out.
    pub fn tick(&mut self, md: &mut Model, dt: f64) {
        self.heat = m::max(0.0, self.heat - dt * 0.6);
        let mat = md.material_mut(&self.bore_mat).unwrap();
        mat.opacity = 0.5 + 0.5 * self.heat;
        mat.color = Color::rgb(1.0 + self.heat, 1.0 + self.heat * 0.6, 1.0);
        let c = &mut md.graph[self.barrels].position;
        c.z += (-0.8 - c.z) * m::min(1.0, dt * 1.5);
    }
}

/// `railTurret(z)`, added to `parent`.
fn rail_turret(md: &mut Model, parent: ObjId, z: f64, idx: usize) -> RailTurret {
    let tg = md.add_group(parent, "");
    md.graph[tg].position = Vector3::new(0.0, DECK, z);
    let mut k = Kit::with_wear(0.02);
    let mut gk = Kit::with_wear(0.0);
    k.cyl(3.2, 3.6, 0.6, COMP, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0, 8.0);
    k.add_hex(
        &cylinder_geometry(2.4, 3.1, 1.9, 6.0),
        CER,
        Some(&t_full(0.0, 1.55, 0.4, 0.0, PI / 6.0, 0.0, 1.0, 1.0, 1.3, Order::XYZ)),
    );
    k.bx(3.6, 0.5, 2.2, CER_D, 0.0, 2.45, 1.4);
    k.bx(1.2, 0.6, 1.2, DARKG, -1.5, 2.6, 2.4);
    gk.add_hex(
        &cylinder_geometry(3.12, 3.12, 0.06, 6.0),
        CYAN,
        Some(&t_full(0.0, 1.0, 0.4, 0.0, PI / 6.0, 0.0, 1.0, 1.0, 1.3, Order::XYZ)),
    );
    gk.bx(0.5, 0.06, 0.06, CYAN, -1.5, 2.95, 1.8);
    let hk = shared(md, "hull", hull_mat);
    let glk = shared(md, "glow", glow_mat);
    md.add_mesh(tg, "", k.geometry(), &hk);
    md.add_mesh(tg, "", gk.geometry(), &glk);
    let cradle = md.add_group(tg, "");
    md.graph[cradle].position = Vector3::new(0.0, 1.9, -0.8);
    let mut b = Kit::with_wear(0.01);
    let mut bg = Kit::with_wear(0.0);
    for sd in [-1.0f64, 1.0] {
        b.bx(0.38, 0.75, 13.0, COMP_L, sd * 0.42, 0.0, -6.2);
        b.bx(0.42, 0.2, 13.2, CER, sd * 0.42, 0.45, -6.2);
    }
    b.bx(1.5, 1.2, 2.6, CER, 0.0, 0.0, 0.2);
    b.cyl(0.85, 0.85, 0.5, COMP, 0.0, 0.0, -12.5, PI / 2.0, 0.0, 0.0, 8.0);
    for i in 1..6 {
        b.bx(1.35, 0.95, 0.25, COMP, 0.0, 0.0, -(i as f64) * 2.1);
    }
    bg.bx(0.12, 0.3, 12.6, CYAN, 0.0, 0.0, -6.4);
    bg.add_hex(&torus_geometry(0.62, 0.06, 4.0, 12.0, PI * 2.0), CYAN, Some(&tp(0.0, 0.0, -12.78)));
    md.add_mesh(cradle, "", b.geometry(), &hk);
    let key = format!("bore{idx}");
    md.add_material(Material {
        key: key.clone(),
        kind: MaterialKind::Basic,
        vertex_colors: true,
        transparent: true,
        opacity: 0.85,
        ..Material::default()
    });
    let bore = md.add_mesh(cradle, "", bg.geometry(), &key);
    RailTurret { node: tg, barrels: cradle, bore, bore_mat: key, heat: 0.0, aft: false }
}

/// A mount on the LEVIATHAN (`parts.mounts`): the lasers (with their gun index) and the railgun turrets.
#[derive(Clone, Debug, PartialEq)]
pub struct LevMount {
    pub kind: &'static str,
    pub pos: Vector3,
    pub dir: Vector3,
    pub node: ObjId,
    pub gun: Option<usize>,
}

/// The LEVIATHAN.
pub struct Leviathan {
    pub model: Model,
    pub hull: ObjId,
    pub lights: ObjId,
    pub decals: ObjId,
    pub turrets: Vec<RailTurret>,
    pub guns: Vec<Gun>,
    pub mounts: Vec<LevMount>,
    pub team: String,
    /// the decal atlas: its cells and their drawings (`draw_canvas`)
    pub sheet: DecalSheet,
    pub bow: Vector3,
    pub stern: Vector3,
}

pub const DECAL_TEXTURE: &str = "leviathan.decals";

/// `buildLeviathan()`
pub fn build_leviathan() -> Leviathan {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "LEVIATHAN".into();
    let hull_key = shared(&mut md, "hull", hull_mat);
    let cer_d = Color::from_hex(CER_D as f64);
    let grime = Box::new(move |x: f64, y: f64, _z: f64, c: &mut Color, r: &mut Lcg| {
        if c.r < 0.2 && y > 3.3 && y < DECK - 0.05 && x.abs() > 3.5 {
            *c = cer_d;
        }
        if y < 0.5 && y > -0.6 {
            *c = Color::from_hex(0x101214 as f64);
        }
        if y > 0.5 && r.f() < 0.2 {
            *c = c.multiply_scalar(0.93 + r.f() * 0.05);
        }
    });
    let mut kit = Kit::new(0.02, 4.0, Some(grime));
    let mut glow = Kit::with_wear(0.0);
    let mut sheet = DecalSheet::new(512.0, 4.0, 4.0);
    hull(&mut kit, &mut glow);
    // the sensor blade
    kit.push(&tp(2.6, DECK, 3.0));
    kit.add_hex(
        &cylinder_geometry(0.82, 1.0, 1.0, 6.0),
        CER,
        Some(&t_full(0.0, 2.3, 0.5, 0.0, 0.0, 0.0, 3.6, 4.6, 9.2, Order::XYZ)),
    );
    kit.prism(
        &[[-7.5, 0.0], [8.5, 0.0], [6.5, 6.8], [-2.5, 6.8]],
        3.6,
        CER,
        Some(&t(-1.8, 4.6, 0.0, 0.0, PI / 2.0, 0.0)),
    );
    kit.prism(
        &[[-6.0, 0.0], [6.6, 0.0], [5.2, 2.0], [-3.8, 2.0]],
        2.2,
        CER_D,
        Some(&t(-1.1, 11.4, 0.0, 0.0, PI / 2.0, 0.0)),
    );
    let arrays = [[8.4, -4.6, 1.5], [6.6, 1.0, 1.2], [9.6, 2.8, 1.0]];
    for [y, z, s] in arrays {
        for sd in [-1.0f64, 1.0] {
            kit.add_hex(&cylinder_geometry(s, s, 0.2, 6.0), DARKG, Some(&t(sd * 1.85, y, z, 0.0, 0.0, PI / 2.0)));
        }
    }
    kit.add_hex(
        &octahedron_geometry(0.9, 0),
        DARKG,
        Some(&t_full(0.0, 13.9, -2.6, 0.0, 0.4, 0.0, 1.0, 1.4, 1.0, Order::XYZ)),
    );
    glow.push(&tp(2.6, DECK, 3.0));
    glow.bx(3.66, 0.08, 15.6, CYAN, 0.0, 4.62, 0.5);
    glow.bx(0.06, 6.8, 0.08, CYAN, 1.83, 8.0, -5.6);
    glow.bx(0.06, 6.8, 0.08, CYAN, -1.83, 8.0, -5.6);
    for [y, z, s] in arrays {
        for sd in [-1.0f64, 1.0] {
            glow.add_hex(
                &torus_geometry(s * 0.95, 0.05, 4.0, 6.0, PI * 2.0),
                CYAN,
                Some(&t(sd * 1.96, y, z, 0.0, PI / 2.0, 0.0)),
            );
        }
    }
    glow.add_hex(
        &sphere_geometry_with(SphereParams {
            radius: 0.25,
            width_segments: 6.0,
            height_segments: 4.0,
            ..Default::default()
        }),
        0xbff8ff,
        Some(&tp(0.0, 14.6, -3.2)),
    );
    glow.pop();
    kit.pop();
    // the port-side sensor fin
    kit.prism(
        &[[-3.4, 0.0], [3.0, 0.0], [1.6, 5.2], [-1.2, 5.2]],
        1.3,
        CER_D,
        Some(&t(-4.0 - 0.65, DECK, -1.5, 0.0, PI / 2.0, 0.0)),
    );
    kit.add_hex(
        &cylinder_geometry(0.75, 0.75, 0.16, 6.0),
        DARKG,
        Some(&t(-4.0 - 0.7, DECK + 3.0, -1.2, 0.0, 0.0, PI / 2.0)),
    );
    glow.add_hex(
        &torus_geometry(0.72, 0.04, 4.0, 6.0, PI * 2.0),
        CYAN,
        Some(&t(-4.0 - 0.8, DECK + 3.0, -1.2, 0.0, PI / 2.0, 0.0)),
    );
    kit.add_hex(
        &octahedron_geometry(0.55, 0),
        DARKG,
        Some(&t_full(-4.0, DECK + 5.7, -1.4, 0.0, 0.3, 0.0, 1.0, 1.3, 1.0, Order::XYZ)),
    );
    glow.add_hex(
        &sphere_geometry_with(SphereParams {
            radius: 0.16,
            width_segments: 6.0,
            height_segments: 4.0,
            ..Default::default()
        }),
        0xbff8ff,
        Some(&tp(-4.0, DECK + 6.4, -1.4)),
    );
    // the power spine aft of the blade
    kit.bx(2.6, 1.6, 16.0, COMP_L, 1.2, DECK + 0.8, 20.0);
    kit.bx(2.0, 0.4, 16.4, CER, 1.2, DECK + 1.7, 20.0);
    let mut z = 13.0;
    while z <= 27.0 {
        for sd in [-1.0f64, 1.0] {
            kit.box_r(0.08, 1.4, 0.9, COMP, 1.2 + sd * 1.4, DECK + 1.6, z, 0.0, 0.0, sd * 0.4);
        }
        z += 1.6;
    }
    glow.bx(0.3, 0.06, 16.2, CYAN, 1.2, DECK + 1.92, 20.0);
    // bow sensor ball and the stern wake-control fins
    kit.add_hex(&octahedron_geometry(0.8, 0), DARKG, Some(&tp(0.0, DECK + 0.6, -38.0)));
    for sd in [-1.0f64, 1.0] {
        kit.bx(0.3, 1.6, 3.0, COMP_L, sd * 5.8, -0.6, 44.0);
    }
    // stencils
    let gl = sheet.draw(0, 4.0, 1.0, "drawGlyphs rng(19) { rows: 1, color: 'rgba(30,34,40,0.9)' }", |x, w, h| {
        draw_glyphs(x, w, h, &mut rng(19.0), &GlyphOpts { rows: 1, color: "rgba(30,34,40,0.9)" })
    });
    let gc = sheet.draw(4, 4.0, 1.0, "drawGlyphs rng(29) { rows: 1, color: 'rgba(130,240,255,0.95)' }", |x, w, h| {
        draw_glyphs(x, w, h, &mut rng(29.0), &GlyphOpts { rows: 1, color: "rgba(130,240,255,0.95)" })
    });
    for sd in [-1.0f64, 1.0] {
        sheet.place(gc, &t(sd * 4.85, 3.2, -28.0, 0.0, sd * (PI / 2.0 - 0.16), 0.0), 9.0, 1.2, sd < 0.0);
        sheet.place(gl, &t(2.6 + sd * 1.83, DECK + 5.2, 3.0 + 2.0, 0.0, sd * PI / 2.0, 0.0), 6.0, 0.8, sd < 0.0);
    }
    // railgun turrets, point-defence lasers
    let mut turrets = Vec::new();
    for (i, z) in [-30.0f64, -17.0, 33.0].into_iter().enumerate() {
        let mut tt = rail_turret(&mut md, g, z, i);
        if z > 0.0 {
            let mut e = md.graph[tt.node].rotation();
            e.y = PI;
            md.graph[tt.node].set_rotation(e);
        }
        tt.aft = z > 0.0;
        turrets.push(tt);
    }
    kit.cyl(1.8, 2.2, 1.2, COMP_L, 0.0, DECK + 0.4, -17.0, 0.0, 0.0, 0.0, 8.0); // the superfiring barbette
    md.graph[turrets[1].node].position.y = DECK + 1.0;
    let team = team_paint(0xff3322);
    let mut guns = Vec::new();
    let mut mounts = Vec::new();
    let pd: [(f64, f64, [f64; 3]); 4] = [
        (-4.6, -8.0, [-1.0, 0.0, -0.3]),
        (4.6, -10.0, [1.0, 0.0, -0.3]),
        (-4.4, 26.0, [-1.0, 0.0, 0.5]),
        (5.2, 38.0, [1.0, 0.0, 0.6]),
    ];
    for (i, (x, z, out)) in pd.into_iter().enumerate() {
        kit.cyl(0.9, 1.1, 1.0, COMP_L, x, DECK + 0.5, z, 0.0, 0.0, 0.0, 6.0);
        let gun = build_laser(Some(team.clone()), 1.0);
        let a = m::atan2(-out[0], -out[2]);
        let gn = gun.attach(&mut md, g, &format!("gun{i}/"), "team", Vector3::new(x, DECK + 1.0, z), Some(a));
        mounts.push(LevMount {
            kind: "laser",
            pos: Vector3::new(x, DECK + 1.0, z),
            dir: Vector3::new(out[0], out[1], out[2]).normalize(),
            node: gn.node,
            gun: Some(i),
        });
        guns.push(gn);
    }
    for tt in &turrets {
        mounts.push(LevMount {
            kind: "railgun",
            pos: md.graph[tt.node].position,
            dir: Vector3::new(0.0, 0.0, if tt.aft { 1.0 } else { -1.0 }),
            node: tt.node,
            gun: None,
        });
    }
    let h = md.add_mesh(g, "leviathan-hull", kit.geometry(), &hull_key);
    let glk = shared(&mut md, "glow", glow_mat);
    let lights = md.add_mesh(g, "", glow.geometry(), &glk);
    let decals = sheet.mesh_basic(&mut md, g, "", DECAL_TEXTURE, "decal");
    Leviathan {
        model: md,
        hull: h,
        lights,
        decals,
        turrets,
        guns,
        mounts,
        team: "team".into(),
        sheet,
        bow: Vector3::new(0.0, 0.0, -47.0),
        stern: Vector3::new(0.0, 0.0, 46.0),
    }
}

impl Leviathan {
    /// The canvas textures the LEVIATHAN's materials name: the decal sheet's (512 x 512, 4 x 4 cells).
    pub fn canvas_names(&self) -> Vec<String> {
        vec![DECAL_TEXTURE.to_string()]
    }

    /// The named canvas as the JS has it once the ship is built ([`DECAL_TEXTURE`], static), or `None`.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        (name == DECAL_TEXTURE).then(|| self.sheet.tape(measure))
    }

    /// `parts.tick(dt)`: the turrets cool and run out, the lasers' beams time out.
    pub fn tick(&mut self, dt: f64) {
        for t in self.turrets.iter_mut() {
            t.tick(&mut self.model, dt);
        }
        for gun in self.guns.iter_mut() {
            gun.tick(&mut self.model.graph, dt);
        }
    }
}
