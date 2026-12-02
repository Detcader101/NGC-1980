//! `game/js/units/naval/containership.js`: the RUNAWAY supply ship (a battery-electric container feeder, Yara
//! Birkeland class: 79.5 m x 14.8 m, 120 TEU, the small deckhouse right forward), run unmanned by the machines:
//! the windows plated over, a sensor mast, cyan IFF strips, the name painted out, RUNAWAY cargo pods among the boxes,
//! a point-defence laser on the forecastle. The containers are one InstancedMesh (a colour per box).
//!
//! Deck contract (war.js deckY via `localDeck`): deck y = 4; the forecastle 1.6 m higher; the container stacks and the
//! deckhouse roof are standing surfaces.

use crate::mounts::{Gun, build_laser, team_paint};
use crate::navkit::{
    DecalSheet, GlyphOpts, Kit, Lcg, StreakOpts, TextOpts, draw_glyphs, draw_streak, draw_text, glow_mat, hull_mat,
    rng, shared, t, t_full, tp,
};
use ngc_canvas::{Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Matrix4, ObjId, Order, Vector2, Vector3};
use ngc_geo::extrude::shape_geometry;
use ngc_geo::gamemats::{self, DETAIL_SHIP, DetailSpec, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{SphereParams, cylinder_geometry, sphere_geometry_with, torus_geometry};
use ngc_geo::{BufferGeometry, Model};
use std::f64::consts::PI;

/// `BOX`
pub const BOX_L: f64 = 80.0;
pub const BOX_W: f64 = 15.0;
pub const DECK: f64 = 4.0;
const HULL: u32 = 0x1f3a52;
const HULL_RED: u32 = 0x6e2420;
const WHITE: u32 = 0xdedfda;
const GREY: u32 = 0x8c9397;
const DARK: u32 = 0x24282c;
const CER: u32 = 0xd3d6d1;
const CYAN: u32 = 0x6fe8ff;
/// a 20 ft ISO container (m)
pub const CW: f64 = 2.44;
pub const CH: f64 = 2.59;
pub const CL: f64 = 6.06;
pub const BAYS: usize = 8;
pub const ROWS: usize = 5;
pub const Z0: f64 = -24.0;
/// `PLAN`: stack heights (tiers) per bay and row: the stow plan.
pub const PLAN: [[u32; 5]; 8] = [
    [2, 3, 3, 3, 2],
    [3, 3, 3, 3, 3],
    [3, 3, 4, 3, 3],
    [2, 3, 3, 3, 3],
    [3, 3, 3, 3, 2],
    [3, 4, 3, 3, 3],
    [2, 3, 3, 2, 2],
    [1, 2, 2, 2, 1],
];
/// `FORECASTLE`
pub const FORECASTLE_Y: f64 = DECK + 1.6;
pub const FORECASTLE_AFT: f64 = -27.0;
/// `HOUSE`
const HOUSE_Y: f64 = FORECASTLE_Y;
const HOUSE_Z: f64 = -30.5;
const ROOF_W: f64 = 12.2;
const ROOF_H: f64 = 0.3;
const ROOF_D: f64 = 5.8;
const ROOF_Y: f64 = 5.85;
const ROOF_Z: f64 = 0.2;

/// `deckHalf(lz)`
pub fn deck_half(lz: f64) -> f64 {
    if lz < -40.0 || lz > 40.0 {
        return 0.0;
    }
    if lz < -26.0 {
        return 7.4 * m::max(0.0, (lz + 40.0) / 14.0).sqrt() * 0.85 + 7.4 * 0.15 * ((lz + 40.0) / 14.0);
    }
    if lz > 34.0 {
        return 7.4 - (lz - 34.0) / 6.0 * 1.6;
    }
    7.4
}

/// `localDeck(lx, lz)`
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if lx.abs() < deck_half(lz) {
        h = if lz < FORECASTLE_AFT { FORECASTLE_Y } else { DECK };
    }
    let b = ((lz - Z0) / (CL + 0.15)).floor();
    let r = ((lx + ROWS as f64 * CW / 2.0) / CW).floor();
    if b >= 0.0 && b < BAYS as f64 && r >= 0.0 && r < ROWS as f64 && lz < Z0 + BAYS as f64 * (CL + 0.15) {
        h = DECK + 0.3 + PLAN[b as usize][r as usize] as f64 * CH;
    }
    if lx.abs() < ROOF_W / 2.0 && (lz - HOUSE_Z - ROOF_Z).abs() < ROOF_D / 2.0 {
        h = HOUSE_Y + ROOF_Y + ROOF_H / 2.0;
    }
    h
}

/// `parts.waterHalf(z)`
pub fn water_half(z: f64) -> f64 {
    if z < -26.0 { deck_half(z) * 0.9 } else { 7.3 }
}

fn hull(kit: &mut Kit) {
    let zs = [40.0, 38.0, 34.0, 26.0, 10.0, -6.0, -20.0, -28.0, -33.0, -36.0, -38.5, -40.0];
    let rings: Vec<Vec<[f64; 3]>> = zs
        .iter()
        .map(|&z| {
            let dh = m::max(0.05, deck_half(z));
            let wl = if z < -26.0 {
                dh * 0.9
            } else if z > 34.0 {
                dh * 0.92
            } else {
                7.3
            };
            [
                [0.0, -3.2],
                [wl * 0.85, -3.2],
                [wl, -1.8],
                [wl, 0.0],
                [m::max(wl, dh * 0.99), 2.4],
                [dh, DECK + if z < -30.0 { 1.6 } else { 0.0 }],
            ]
            .iter()
            .map(|&[x, y]| [x, y, z])
            .collect()
        })
        .collect();
    for sd in [1.0f64, -1.0] {
        let mut r: Vec<Vec<[f64; 3]>> =
            rings.iter().map(|r| r.iter().map(|&[x, y, z]| [x * sd, y, z]).collect()).collect();
        if sd < 0.0 {
            r.reverse();
        }
        kit.loft(&r, HULL);
    }
    let st = &rings[0];
    let mut ol: Vec<Vector2> = st.iter().map(|p| Vector2::new(p[0], p[1])).collect();
    ol.extend(st.iter().rev().map(|p| Vector2::new(-p[0], p[1])));
    kit.add_hex(&shape_geometry(&Shape::from_points(&ol), 12), HULL, Some(&tp(0.0, 0.0, 40.0)));
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let mut z = 40.0;
    while z >= -40.0 {
        pts.push([deck_half(z), z]);
        z -= 1.0;
    }
    let mut z = -40.0;
    while z <= 40.0 {
        pts.push([-deck_half(z), z]);
        z += 1.0;
    }
    kit.floor(&pts, DECK, Color::from_hex(0x5d6266 as f64), false);
    // bulwarks, the forecastle breakwater, hatch coamings
    for sd in [-1.0f64, 1.0] {
        kit.bx(0.25, 1.1, 66.0, 0x2a4a66, sd * 7.3, DECK + 0.5, 3.0);
    }
    kit.box_r(12.0, 2.2, 0.4, WHITE, 0.0, DECK + 1.1, -26.4, -0.35, 0.0, 0.0);
    let mut fc: Vec<[f64; 2]> = pts.iter().copied().filter(|p| p[1] < FORECASTLE_AFT).collect();
    fc.push([-6.0, FORECASTLE_AFT]);
    fc.push([6.0, FORECASTLE_AFT]);
    kit.floor(&fc, FORECASTLE_Y, Color::from_hex(0x5d6266 as f64), false);
    for b in 0..BAYS {
        kit.bx(
            ROWS as f64 * CW + 0.6,
            0.3,
            CL - 0.2,
            0x3a3f44,
            0.0,
            DECK + 0.15,
            Z0 + b as f64 * (CL + 0.15) + CL / 2.0,
        );
    }
}

/// `boxGeo()`: a container (corrugated sides, the door end, corner castings), white: tinted per instance.
pub fn box_geo() -> BufferGeometry {
    let mut k = Kit::with_wear(0.0);
    k.bx(CW - 0.04, CH - 0.04, CL - 0.04, 0xffffff, 0.0, CH / 2.0, 0.0);
    let mut i = -6.0;
    while i <= 6.0 {
        for sd in [-1.0f64, 1.0] {
            k.bx(0.05, CH - 0.25, 0.22, 0xd0d0d0, sd * (CW / 2.0 - 0.01), CH / 2.0, i * 0.44);
        }
        i += 2.0;
    }
    k.bx(CW - 0.1, CH - 0.2, 0.06, 0xc8c8c8, 0.0, CH / 2.0, CL / 2.0 - 0.01);
    k.bx(0.06, CH - 0.3, 0.07, 0x707070, -0.3, CH / 2.0, CL / 2.0 + 0.01);
    k.bx(0.06, CH - 0.3, 0.07, 0x707070, 0.3, CH / 2.0, CL / 2.0 + 0.01);
    for x in [-1.0f64, 1.0] {
        for y in [0.08, CH - 0.08] {
            for z in [-1.0f64, 1.0] {
                k.bx(0.18, 0.16, 0.18, 0x3a3a3a, x * (CW / 2.0 - 0.09), y, z * (CL / 2.0 - 0.09));
            }
        }
    }
    k.geometry()
}

/// The container ship.
pub struct ContainerShip {
    pub model: Model,
    pub hull: ObjId,
    pub lights: ObjId,
    pub decals: ObjId,
    /// the containers' InstancedMesh (matrices and colours in `model.instances` / `instance_colors`)
    pub containers: ObjId,
    pub guns: Vec<Gun>,
    /// `parts.mounts[0]`: the laser on the forecastle, facing forward
    pub mount_pos: Vector3,
    pub team: String,
    /// the decal atlas: its cells and their drawings (`draw_canvas`)
    pub sheet: DecalSheet,
    pub bow: Vector3,
    pub stern: Vector3,
}

pub const DECAL_TEXTURE: &str = "containership.decals";

/// `buildContainerShip()`
pub fn build_container_ship() -> ContainerShip {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "CONTAINER SHIP".into();
    let hull_key = shared(&mut md, "hull", hull_mat);
    let grime = Box::new(|x: f64, y: f64, _z: f64, c: &mut Color, r: &mut Lcg| {
        if y < -0.4 {
            *c = Color::from_hex(HULL_RED as f64);
        } else if y < 0.4 {
            *c = Color::from_hex(0x151515 as f64);
        } else if y < 2.0 && x.abs() > 5.0 {
            *c = c.multiply_scalar(0.8);
        }
        if r.f() < 0.2 {
            *c = c.multiply_scalar(0.92 + r.f() * 0.06);
        }
    });
    let mut kit = Kit::new(0.04, 12.0, Some(grime));
    let mut glow = Kit::with_wear(0.0);
    let mut sheet = DecalSheet::new(1024.0, 8.0, 8.0);
    hull(&mut kit);
    // the deckhouse forward, windows plated over
    kit.push(&tp(0.0, HOUSE_Y, HOUSE_Z));
    kit.bx(10.0, 3.0, 5.5, WHITE, 0.0, 1.5, 0.0);
    kit.bx(11.5, 2.6, 5.0, WHITE, 0.0, 4.4, 0.2);
    kit.bx(ROOF_W, ROOF_H, ROOF_D, GREY, 0.0, ROOF_Y, ROOF_Z);
    for i in 0..7 {
        kit.bx(1.4, 1.2, 0.12, CER, -4.6 + i as f64 * 1.53, 4.6, -2.36);
    }
    for sd in [-1.0f64, 1.0] {
        kit.box_r(1.4, 1.2, 0.12, CER, sd * 5.8, 4.6, 0.2, 0.0, PI / 2.0, 0.0);
    }
    glow.push(&tp(0.0, DECK + 1.6, -30.5));
    glow.bx(11.6, 0.1, 0.06, CYAN, 0.0, 3.6, -2.4);
    glow.bx(0.06, 0.1, 5.0, CYAN, 5.8, 3.6, 0.2);
    glow.bx(0.06, 0.1, 5.0, CYAN, -5.8, 3.6, 0.2);
    // the sensor mast
    kit.rod([0.0, 6.0, 0.5], [0.0, 12.5, 0.8], 0.18, GREY, 5.0);
    kit.rod([-1.4, 6.0, 1.8], [0.0, 10.5, 0.8], 0.08, GREY, 4.0);
    kit.rod([1.4, 6.0, 1.8], [0.0, 10.5, 0.8], 0.08, GREY, 4.0);
    kit.bx(3.2, 0.15, 1.2, GREY, 0.0, 9.4, 0.7);
    let sph = |r: f64| {
        sphere_geometry_with(SphereParams {
            radius: r,
            width_segments: 8.0,
            height_segments: 6.0,
            ..Default::default()
        })
    };
    kit.add_hex(&sph(0.75), CER, Some(&tp(0.0, 13.2, 0.8)));
    for sd in [-1.0f64, 1.0] {
        kit.add_hex(&sph(0.42), CER, Some(&t_full(sd * 1.5, 9.9, 0.7, 0.0, 0.0, 0.0, 1.0, 0.8, 1.3, Order::XYZ)));
        glow.add_hex(
            &torus_geometry(0.4, 0.03, 4.0, 12.0, PI * 2.0),
            CYAN,
            Some(&t(sd * 1.5, 9.9, 0.7, PI / 2.0, 0.0, 0.0)),
        );
    }
    glow.add_hex(&torus_geometry(0.78, 0.04, 4.0, 14.0, PI * 2.0), CYAN, Some(&t(0.0, 13.1, 0.8, PI / 2.0, 0.0, 0.0)));
    glow.bx(0.16, 0.16, 0.16, 0xff3020, 0.0, 14.1, 0.8);
    kit.pop();
    glow.pop();
    // aft: vents, the pods' hatches, winches, the stern IFF strip
    kit.bx(9.0, 1.6, 4.0, WHITE, 0.0, DECK + 0.8, 35.0);
    for i in 0..5 {
        kit.bx(1.2, 0.5, 2.6, 0x6a7176, -3.6 + i as f64 * 1.8, DECK + 1.85, 35.0);
    }
    for sd in [-1.0f64, 1.0] {
        kit.cyl(0.5, 0.5, 1.2, DARK, sd * 4.5, DECK + 0.6, 38.0, 0.0, 0.0, PI / 2.0, 8.0);
        kit.cyl(0.5, 0.5, 1.2, DARK, sd * 3.5, DECK + 2.2, -36.0, 0.0, 0.0, PI / 2.0, 8.0);
    }
    for sd in [-1.0f64, 1.0] {
        glow.bx(0.08, 0.12, 64.0, CYAN, sd * 7.45, DECK + 1.05, 3.0);
    }
    glow.bx(9.0, 0.1, 0.08, CYAN, 0.0, DECK + 1.2, 37.03);
    // container stacks (instanced), RUNAWAY cargo pods in place of some boxes
    let mut r = rng(31.0);
    let cols: [u32; 10] =
        [0x9c3a26, 0x2a5f9e, 0x2f7a46, 0xb98a28, 0x8a8f94, 0xc4c8c4, 0x5b2f6e, 0x1f4f63, 0xa0522d, 0x6c7a3a];
    let mut boxes: Vec<([f64; 3], u32)> = Vec::new();
    let mut pods: Vec<[f64; 3]> = Vec::new();
    for b in 0..BAYS {
        for rw in 0..ROWS {
            for tier in 0..PLAN[b][rw] {
                let x = (rw as f64 - (ROWS as f64 - 1.0) / 2.0) * CW;
                let y = DECK + 0.3 + tier as f64 * CH;
                let z = Z0 + b as f64 * (CL + 0.15) + CL / 2.0;
                if tier == PLAN[b][rw] - 1 && r.f() < 0.12 {
                    pods.push([x, y, z]);
                } else {
                    let c = cols[(r.f() * cols.len() as f64) as usize];
                    boxes.push(([x, y, z], c));
                }
            }
        }
    }
    let mut cm = gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        None,
        &Opts {
            vertex_colors: Some(true),
            rk: Rk::Spec { role: Some("paint"), detail: DetailSpec::Preset(DETAIL_SHIP) },
            ..Opts::default()
        },
        "paint",
        None,
    );
    cm.key = "containers".into();
    md.add_material(cm);
    let mut mats: Vec<Matrix4> = Vec::new();
    let mut ccols: Vec<Color> = Vec::new();
    for ([x, y, z], col) in &boxes {
        mats.push(t(*x, *y, *z, 0.0, if r.f() < 0.5 { 0.0 } else { PI }, 0.0));
        ccols.push(Color::from_hex(*col as f64).multiply_scalar(0.85 + r.f() * 0.25));
    }
    let containers = md.add_mesh(g, "containers", box_geo(), "containers");
    md.scene.meshes.get_mut(&containers).unwrap().eligible = false;
    md.instances.push((containers, mats));
    md.instance_colors.push((containers, ccols));
    for [x, y, z] in pods {
        kit.bx(CW - 0.1, CH - 0.3, CL - 0.3, CER, x, y + CH / 2.0 - 0.1, z);
        kit.add_hex(
            &cylinder_geometry(CW / 2.0 - 0.05, CW / 2.0 - 0.05, CL - 0.6, 6.0),
            0xbfc3be,
            Some(&t_full(x, y + CH - 0.25, z, PI / 2.0, 0.0, 0.0, 1.0, 1.0, 0.35, Order::XYZ)),
        );
        glow.bx(CW - 0.05, 0.06, 0.06, CYAN, x, y + CH / 2.0, z - CL / 2.0 + 0.12);
        glow.bx(CW - 0.05, 0.06, 0.06, CYAN, x, y + CH / 2.0, z + CL / 2.0 - 0.12);
        glow.bx(0.06, 0.06, CL - 0.4, CYAN, x + CW / 2.0 - 0.04, y + CH * 0.7, z);
    }
    // lashing bridges between the bays
    for b in 1..BAYS {
        let z = Z0 + b as f64 * (CL + 0.15) - 0.07;
        kit.bx(ROWS as f64 * CW + 0.4, 0.15, 0.25, 0x8a6a2a, 0.0, DECK + 2.6, z);
        for sd in [-1.0f64, 1.0] {
            kit.bx(0.15, 2.6, 0.2, 0x8a6a2a, sd * (ROWS as f64 * CW / 2.0 + 0.2), DECK + 1.3, z);
        }
    }
    // the name painted out, glyph stencils, rust down the sides
    let nm = sheet.draw(
        0,
        8.0,
        1.0,
        "drawText 'NORDKAPP AUTONOM' { size: 0.5, color: 'rgba(230,230,225,0.45)' }, painted out (rgba(31,58,82,0.85)), drawGlyphs rng(4) { rows: 1 }",
        |x, w, h| {
            let o = TextOpts { size: 0.5, color: "rgba(230,230,225,0.45)", ..TextOpts::default() };
            draw_text(x, w, h, "NORDKAPP AUTONOM", &o);
            x.set_fill_style("rgba(31,58,82,0.85)");
            x.fill_rect(w * 0.1, h * 0.25, w * 0.8, h * 0.5);
            x.save();
            x.translate(w * 0.14, h * 0.2);
            draw_glyphs(x, w * 0.72, h * 0.6, &mut rng(4.0), &GlyphOpts { rows: 1, ..GlyphOpts::default() });
            x.restore();
        },
    );
    for sd in [-1.0f64, 1.0] {
        sheet.place(nm, &t(sd * 7.45, 2.6, -18.0, 0.0, sd * PI / 2.0, 0.0), 14.0, 1.75, sd < 0.0);
    }
    sheet.place(nm, &tp(0.0, 2.2, 40.05), 11.0, 1.4, false);
    let rs = sheet.draw(8, 1.0, 3.0, "drawStreak rng(41) { a: 0.7, n: 5 }", |x, w, h| {
        draw_streak(x, w, h, &mut rng(41.0), &StreakOpts { a: 0.7, n: 5, ..StreakOpts::default() })
    });
    for sd in [-1.0f64, 1.0] {
        for z in [-22.0, -6.0, 10.0, 22.0, 31.0] {
            sheet.place(rs, &t(sd * 7.46, 2.2, z, 0.0, sd * PI / 2.0, 0.0), 1.2, 3.2, sd < 0.0);
        }
    }
    // the point-defence laser on the forecastle
    let team = team_paint(0xff3322);
    kit.cyl(1.0, 1.2, 1.4, DARK, 0.0, DECK + 2.3, -35.5, 0.0, 0.0, 0.0, 6.0);
    let pos = Vector3::new(0.0, DECK + 3.0, -35.5);
    let gun = build_laser(Some(team), 1.0).attach(&mut md, g, "gun0/", "team", pos, None);
    let h = md.add_mesh(g, "container-hull", kit.geometry(), &hull_key);
    let glk = shared(&mut md, "glow", glow_mat);
    let lights = md.add_mesh(g, "", glow.geometry(), &glk);
    let decals = sheet.mesh(&mut md, g, "", DECAL_TEXTURE, "decal");
    ContainerShip {
        model: md,
        hull: h,
        lights,
        decals,
        containers,
        guns: vec![gun],
        mount_pos: pos,
        team: "team".into(),
        sheet,
        bow: Vector3::new(0.0, 0.0, -40.0),
        stern: Vector3::new(0.0, 0.0, 39.0),
    }
}

impl ContainerShip {
    /// The canvas textures the container ship's materials name: the decal sheet's (1024 x 1024, 8 x 8 cells).
    pub fn canvas_names(&self) -> Vec<String> {
        vec![DECAL_TEXTURE.to_string()]
    }

    /// The named canvas as the JS has it once the ship is built ([`DECAL_TEXTURE`], static), or `None`.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        (name == DECAL_TEXTURE).then(|| self.sheet.tape(measure))
    }

    /// `parts.tick(dt)`: the laser's beam timer.
    pub fn tick(&mut self, dt: f64) {
        for gun in self.guns.iter_mut() {
            gun.tick(&mut self.model.graph, dt);
        }
    }
}
