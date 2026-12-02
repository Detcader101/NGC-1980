//! `game/js/units/wheeled/civmodel.js`: the 1980 civilian vehicles of the islands: the Land Rover Series III 109
//! pick-up (with its canvas tilt as a variant), the Toyota Hilux RN37, the VW Beetle 1200 (lofted from its traced side
//! profile) and the Lada 2101; glass you can see through, number plates (canvases), the cabins' trim and seats;
//! `setVariant` (paint colour: the wear colours are re-baked; the tilt), `animate(look)` (wheels, solid axles).
//!
//! Model frame = vehiclefm's: x right, y up, nose -z, origin on the ground in the middle of the wheelbase.

use crate::beetletrace;
use crate::modelkit::{
    self as mk, CanvasTex, Look, MatOpts, WheelKey, build, builder, glass_mat, lamp_mat, mat, pal, set_no_wear, wear,
};
use crate::{pos, rot, sign};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, ObjId, Vector3};
use ngc_geo::attribute::BufferAttribute;
use ngc_geo::gamemats::{self as gm, DETAIL_ARMY, DetailSpec, Opts, Rk};
use ngc_geo::loftkit::pl;
use ngc_geo::primitives::{box_geometry, torus_geometry};
use ngc_geo::wheelkit::{self, Builder, Wear, box_, cyl_x, cyl_z, extrude_x, extrude_y, mirror_x, rod, sphere, tube};
use ngc_geo::{BufferGeometry, Material, Model, Side};
use ngc_ground::wheeled::spec::Spec;
use ngc_ground::wheeled::tyre::tyre;
use std::collections::HashMap;
use std::f64::consts::PI;

/// The paint colours each car's spec offers (`spec.colours`) and the Land Rover's roof (`spec.roof`): civilian.js.
pub fn colours(id: &str) -> &'static [u32] {
    match id {
        "landrover" => &[0x4d5b3f, 0x7f8a6a, 0x8b8466, 0x2f4a5c, 0xb8b29c],
        "hilux" => &[0xc8641e, 0xd8b23a, 0xe8e4d8, 0x5a7a46, 0x8a2a20],
        "beetle" => &[0x8fb3c9, 0xe07a24, 0xece8da, 0xc9372c, 0x6f8f3f, 0xe8c44a],
        "lada" => &[0xe9e4d2, 0xd8c79a, 0x9b2a24, 0x2f6a8a, 0x8fa36a, 0xd9a03a],
        _ => &[0x888888],
    }
}

/// `spec.roof` (the Land Rover's Limestone roof; the others have none)
pub fn roof(id: &str) -> Option<u32> {
    (id == "landrover").then_some(0xd8d4c4)
}

/// `WEAR`
fn wear_civ() -> Wear {
    wear(0.32, 0.12, 0.15, 0.75, 0.32)
}

/// `RIMS[id]`: rim style, tread, rim radius.
fn rims(id: &str) -> (&'static str, &'static str, f64) {
    match id {
        "landrover" => ("lr", "xc", 0.205),
        "hilux" => ("car", "road", 0.19),
        "beetle" => ("beetle", "road", 0.19),
        _ => ("car", "road", 0.165),
    }
}

/// a traced outline's height at z: `pick` over the lines spanning z (None outside)
fn trace_at(lines: &[&[[f64; 2]]], z: f64, pick: fn(f64, f64) -> f64) -> Option<f64> {
    let mut v: Option<f64> = None;
    for l in lines {
        for i in 1..l.len() {
            let ([z0, y0], [z1, y1]) = (l[i - 1], l[i]);
            if z < m::min(z0, z1) || z > m::max(z0, z1) || z0 == z1 {
                continue;
            }
            let y = y0 + (y1 - y0) * (z - z0) / (z1 - z0);
            v = Some(match v {
                None => y,
                Some(v) => pick(v, y),
            });
        }
    }
    v
}

fn bx(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    box_(w, h, d, x, y, z, 0.0, 0.0, 0.0)
}

fn bxr(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64, rx: f64) -> BufferGeometry {
    box_(w, h, d, x, y, z, rx, 0.0, 0.0)
}

fn v(p: [f64; 3]) -> Vector3 {
    Vector3::new(p[0], p[1], p[2])
}

/// `quad(a, b, c, d)`: two triangles (a b c, a c d), normals computed.
fn quad(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> BufferGeometry {
    let mut p = Vec::with_capacity(18);
    for q in [a, b, c, a, c, d] {
        p.extend(q);
    }
    soup(&p)
}

fn soup(p: &[f64]) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(p, 3));
    g.compute_vertex_normals();
    g
}

/// `arch(zc, rr, yc, n = 9, ybot)`: a wheel arch from the rear edge over the top to the front edge (descending z).
fn arch(zc: f64, rr: f64, yc: f64, n: usize, ybot: Option<f64>) -> Vec<[f64; 2]> {
    let a0 = match ybot {
        None => 0.0,
        Some(yb) => m::asin(m::max(-1.0, m::min(1.0, (yb - yc) / rr))),
    };
    (0..=n)
        .map(|i| {
            let a = a0 + (PI - 2.0 * a0) * i as f64 / n as f64;
            [zc + m::cos(a) * rr, yc + m::sin(a) * rr]
        })
        .collect()
}

/// `arch(...).map(([z, y]) => [s * X, y, z]).filter(p => p[1] > lo)` as tube points
fn arch_pts(a: &[[f64; 2]], x: f64, lo: Option<f64>) -> Vec<Vector3> {
    a.iter().filter(|p| lo.is_none_or(|l| p[1] > l)).map(|&[z, y]| Vector3::new(x, y, z)).collect()
}

/// The materials and builders of one car (`ctx`).
struct Ctx {
    md: Model,
    g: ObjId,
    b: Builder,
    wells: Builder,
    interior: Builder,
    canvases: Vec<CanvasTex>,
    paint: String,
    black: String,
    steel_d: String,
    glass: String,
    lamp_w: String,
    lamp_a: String,
    lamp_r: String,
    chrome: String,
    roof_m: String,
    tyre_m: String,
    rim_m: String,
    trim: String,
    floor_m: String,
    head_m: String,
}

impl Ctx {
    fn add(&mut self, geo: BufferGeometry, key: &str) {
        let mt = mk::bm(&self.md, key);
        self.b.add(geo, mt);
    }
    fn well(&mut self, geo: BufferGeometry, key: &str) {
        let mt = mk::bm(&self.md, key);
        self.wells.add(geo, mt);
    }
    fn inner(&mut self, geo: BufferGeometry, key: &str) {
        let mt = mk::bm(&self.md, key);
        self.interior.add(geo, mt);
    }
    fn mat(&mut self, c: u32) -> String {
        mat(&mut self.md, c, &MatOpts::default())
    }
    /// `plate(text, bg, fg, w, h)`: a number plate decal (opacity 1)
    fn plate(&mut self, text: &str, bg: &str, w: f64, h: f64) -> ObjId {
        let t = CanvasTex {
            key: format!("plate:{text}{bg}"),
            width: 256,
            height: 60,
            recipe: format!("civmodel plate: {bg} with a #151515 3 px border, {text:?} bold 40px Arial Narrow"),
            draw: crate::canvas::Draw::Plate { text: text.into(), bg: bg.into(), fg: "#151515".into() },
        };
        let g = self.g;
        mk::decal(&mut self.md, &mut self.canvases, g, t, w, h, 1.0)
    }
    /// `lettering(text, color, w, h)`: a word on the bodywork (opacity 0.95)
    fn lettering(&mut self, text: &str, color: &str, w: f64, h: f64) -> ObjId {
        let t = CanvasTex {
            key: format!("let:{text}{color}"),
            width: 512,
            height: 80,
            recipe: format!("civmodel lettering: {text:?} {color}, bold 62px Arial"),
            draw: crate::canvas::Draw::Lettering { text: text.into(), color: color.into() },
        };
        let g = self.g;
        mk::decal(&mut self.md, &mut self.canvases, g, t, w, h, 0.95)
    }
    /// `lamp(B, x, y, z, r, lensM, rimM, dir = -1, depth = 0.08)`
    fn lamp(&mut self, x: f64, y: f64, z: f64, r: f64, lens: &str, rim: &str, dir: f64, depth: f64) {
        self.add(cyl_z(r * 1.08, depth, x, y, z - dir * depth / 2.0, 14.0, r * 1.08), rim);
        self.add(cyl_z(r, 0.012, x, y, z + dir * 0.004, 14.0, r), lens);
    }
    /// `wheelHouse(B, spec, axle, m, top)` into the wells
    fn wheel_house(&mut self, spec: &Spec, axle: usize, key: &str, top: f64) {
        for w in spec.wheels.iter().filter(|w| w.axle == axle) {
            let t = tyre(w.tyre);
            let s = sign(w.x);
            let xi = w.x.abs() - t.w / 2.0 - 0.06;
            self.well(bx(0.02, top - 0.25, t.r * 2.5, s * xi, (top + 0.25) / 2.0, w.z), key);
            self.well(bx(m::max(0.05, 0.84 - xi), 0.02, t.r * 2.5, s * (xi + 0.84) / 2.0, top, w.z), key);
        }
    }
    /// `seat(interior, x, y, z, w, m, back = 0.55, bench = false)`
    fn seat(&mut self, x: f64, y: f64, z: f64, w: f64, key: &str, back: f64, bench: bool) {
        self.inner(bx(w, 0.1, 0.48, x, y, z), key);
        self.inner(bxr(w, back, 0.09, x, y + back / 2.0, z + 0.26, -0.2), key);
        if !bench {
            let sd = self.mat(pal::STEEL_DARK);
            self.inner(bx(w * 0.7, y - 0.25, 0.4, x, (y + 0.25) / 2.0, z), &sd);
        }
    }
}

/// One wheel of a car: corner (travel), steering group, the wheel, its side and radius.
#[derive(Clone, Copy, Debug)]
pub struct CivWheel {
    pub corner: ObjId,
    pub steer_g: ObjId,
    pub wm: ObjId,
    pub side: f64,
    pub r: f64,
}

/// A solid axle: its beam (and differential when driven) between two wheels.
#[derive(Clone, Copy, Debug)]
pub struct CivAxle {
    pub l: usize,
    pub r: usize,
    pub beam: ObjId,
    pub diff: Option<ObjId>,
}

/// What `buildCivMesh` returns.
#[derive(Clone, Debug)]
pub struct Civ {
    pub model: Model,
    pub id: &'static str,
    pub colour: f64,
    pub tilt: bool,
    pub wheels: Vec<CivWheel>,
    pub axles: Vec<CivAxle>,
    /// the Land Rover's canvas tilt and spare wheel
    pub tilt_g: Option<ObjId>,
    pub spare: Option<ObjId>,
    pub seats: ObjId,
    /// the paint material and the meshes it paints (their wear colours follow the paint)
    pub paint: String,
    pub paint_meshes: Vec<ObjId>,
    pub canvases: Vec<CanvasTex>,
    pub charred: HashMap<ObjId, String>,
}

/// `buildCivMesh({ spec, colour = 0, tilt = true })`
pub fn build_civ_mesh(spec: &Spec, colour: f64, tilt: bool) -> Civ {
    let id = spec.id;
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = id.into();
    let cols = colours(id);
    let pc = cols[(colour % cols.len() as f64) as usize];
    let civ_dust = DETAIL_ARMY.dust(0.14).wear(0.04);
    let mut paint_mat = gm::pbr(
        Material::default,
        Some(pc),
        &Opts {
            flat_shading: Some(true),
            vertex_colors: Some(true),
            side: Some(Side::Double),
            rk: Rk::Spec { role: Some("paint"), detail: DetailSpec::Preset(civ_dust) },
            ..Opts::default()
        },
        "paint",
        None,
    );
    paint_mat.key = "paint".into();
    let paint = md.add_material(paint_mat);
    let b = builder(Some(wear_civ()));
    let black = mat(&mut md, pal::BLACK, &MatOpts::default());
    let _steel = mat(&mut md, pal::STEEL, &MatOpts::default());
    let steel_d = mat(&mut md, pal::STEEL_DARK, &MatOpts::default());
    let glass = glass_mat(&mut md, 0x9fb6c0, 0.36);
    let lamp_w = lamp_mat(&mut md, pal::LAMP_W, 0.15);
    let lamp_a = lamp_mat(&mut md, pal::LAMP_A, 0.25);
    let lamp_r = lamp_mat(&mut md, pal::LAMP_R, 0.3);
    let chrome = mat(&mut md, pal::CHROME, &MatOpts { emissive: Some(0x2a2c30), ..MatOpts::default() });
    let rc = roof(id).unwrap_or(0xd8d4c4);
    let mut roof_mat = gm::pbr(
        Material::default,
        Some(rc),
        &Opts {
            flat_shading: Some(true),
            vertex_colors: Some(true),
            side: Some(Side::Double),
            rk: Rk::Role("paint"),
            ..Opts::default()
        },
        "paint",
        None,
    );
    roof_mat.key = "roof".into();
    let roof_m = md.add_material(roof_mat);
    let tyre_m = mat(&mut md, pal::TYRE_WALL, &MatOpts::default());
    let rim_m = mat(
        &mut md,
        if id == "landrover" {
            0x9a9c96
        } else if id == "beetle" {
            0xd8d6cc
        } else {
            0xb8bab6
        },
        &MatOpts::default(),
    );
    let interior = builder(Some(wear(0.1, 0.0, 0.2, 99.0, 0.35)));
    let wells = builder(Some(wear_civ()));
    let trim = mat(&mut md, 0x2e2b28, &MatOpts::side(Side::Double));
    set_no_wear(&mut md, &trim);
    let floor_m = mat(&mut md, 0x232322, &MatOpts::default());
    let head_m =
        mat(&mut md, 0xb4ae9e, &MatOpts { side: Some(Side::Double), emissive: Some(0x4a463e), ..MatOpts::default() });
    set_no_wear(&mut md, &head_m);
    let mut c = Ctx {
        md,
        g,
        b,
        wells,
        interior,
        canvases: Vec::new(),
        paint,
        black,
        steel_d,
        glass,
        lamp_w,
        lamp_a,
        lamp_r,
        chrome,
        roof_m,
        tyre_m,
        rim_m,
        trim,
        floor_m,
        head_m,
    };
    let (tilt_g, spare) = match id {
        "landrover" => build_land_rover(spec, &mut c),
        "hilux" => {
            build_hilux(spec, &mut c);
            (None, None)
        }
        "beetle" => {
            build_beetle(spec, &mut c);
            (None, None)
        }
        "lada" => {
            build_lada(spec, &mut c);
            (None, None)
        }
        _ => panic!("buildCivMesh: unknown spec {id}"),
    };
    let statics = build(&mut c.md, &mut c.b, g, &format!("{id}Body"));
    build(&mut c.md, &mut c.wells, g, "wells");
    let seats = c.md.add_group(g, "seats");
    build(&mut c.md, &mut c.interior, seats, "seats");
    let paint_meshes: Vec<ObjId> = statics.into_iter().filter(|o| c.md.scene.meshes[o].material == c.paint).collect();
    // wheels and axles
    let (rim, tread, rim_r) = rims(id);
    let wheels: Vec<CivWheel> = spec
        .wheels
        .iter()
        .map(|w| {
            let t = tyre(w.tyre);
            let (r, side) = (t.r, sign(w.x));
            let corner = c.md.add_group(g, &format!("corner{}", w.id));
            pos(&mut c.md, corner, w.x, r, w.z);
            let steer_g = c.md.add_group(corner, "");
            let key = WheelKey { r, w: t.w, rim: Some(rim), tread: Some(tread), rim_r: Some(rim_r), studs: Some(5) };
            let (tm, rm) = (c.tyre_m.clone(), c.rim_m.clone());
            let wm = mk::wheel_mesh(&mut c.md, steer_g, &key, side, &tm, &rm);
            let sd = c.steel_d.clone();
            c.md.add_mesh(steer_g, "", cyl_x(rim_r * 0.7, 0.03, -side * t.w * 0.42, 0.0, 0.0, 12.0, rim_r * 0.7), &sd);
            CivWheel { corner, steer_g, wm, side, r }
        })
        .collect();
    let axles: Vec<CivAxle> = spec
        .axles
        .iter()
        .filter(|a| a.solid)
        .map(|a| {
            let sd = c.steel_d.clone();
            let beam = c.md.add_mesh(g, "axle", box_geometry(1.0, 0.085, 0.085), &sd);
            let diff = a.driven.map(|_| {
                let mut s = sphere(0.13, 0.0, 0.0, 0.0, 10.0, 7.0);
                s.scale(1.0, 0.9, 1.2);
                c.md.add_mesh(g, "axle", s, &sd)
            });
            CivAxle { l: a.wheels[0], r: a.wheels[1], beam, diff }
        })
        .collect();
    let mut api = Civ {
        model: c.md,
        id,
        colour,
        tilt,
        wheels,
        axles,
        tilt_g,
        spare,
        seats,
        paint: c.paint,
        paint_meshes,
        canvases: c.canvases,
        charred: HashMap::new(),
    };
    api.set_variant(None, None);
    let rest = Look { wheels: vec![Default::default(); api.wheels.len()], ..Look::default() };
    api.animate(&rest);
    api
}

impl Civ {
    /// `setVariant({ colour, tilt })`: a new paint colour re-bakes the painted meshes' wear colours; the Land Rover's
    /// tilt shown unless `tilt: false`.
    pub fn set_variant(&mut self, colour: Option<f64>, tilt: Option<bool>) {
        if let Some(c) = colour {
            self.colour = c;
        }
        if let Some(t) = tilt {
            self.tilt = t;
        }
        let cols = colours(self.id);
        let n = cols.len() as i64;
        let c = cols[(((m::to_int32(self.colour) as i64) % n + n) % n) as usize];
        let m = self.model.material(&self.paint).unwrap();
        if m.color.get_hex() != c {
            self.model.material_mut(&self.paint).unwrap().color = Color::from_hex(c as f64);
            for o in &self.paint_meshes {
                let g = &mut self.model.scene.meshes.get_mut(o).unwrap().geometry;
                wheelkit::wear(g, c as f64, &wear_civ());
            }
        }
        if let Some(t) = self.tilt_g {
            self.model.graph[t].visible = self.tilt;
        }
    }

    /// `animate(look)`: the wheels (travel, a flat tyre 0.07 m, steer, spin, camber), the solid axles' beams between
    /// their hubs (0.2 m short) and the differentials (0.08 m right of centre).
    pub fn animate(&mut self, look: &Look) {
        let md = &mut self.model;
        for (i, w) in self.wheels.iter().enumerate() {
            let Some(l) = look.wheels.get(i) else { continue };
            md.graph[w.corner].position.y = w.r + l.dy - l.flat * 0.07;
            rot(md, w.steer_g, |e| e.y = -l.steer);
            rot(md, w.wm, |e| e.x = -l.spin);
            rot(md, w.wm, |e| e.z = w.side * l.camber * 0.8);
        }
        for a in &self.axles {
            let (pa, pb) = (md.graph[self.wheels[a.l].corner].position, md.graph[self.wheels[a.r].corner].position);
            let (dx, dy) = (pb.x - pa.x, pb.y - pa.y);
            let len = m::hypot(&[dx, dy]) - 0.2;
            md.graph[a.beam].position = Vector3::new((pa.x + pb.x) / 2.0, (pa.y + pb.y) / 2.0, (pa.z + pb.z) / 2.0);
            rot(md, a.beam, |e| e.z = m::atan2(dy, dx));
            md.graph[a.beam].scale.x = len;
            if let Some(d) = a.diff {
                md.graph[d].position =
                    Vector3::new((pa.x + pb.x) / 2.0 + 0.08, (pa.y + pb.y) / 2.0, (pa.z + pb.z) / 2.0);
            }
        }
    }

    /// `charModel(group, on)`
    pub fn char_model(&mut self, on: bool) {
        let root = self.model.root;
        mk::char_model(&mut self.model, root, on, &mut self.charred);
    }
}

// ------------------------------------------------------------------------------------------------ Land Rover 109

fn build_land_rover(spec: &Spec, c: &mut Ctx) -> (Option<ObjId>, Option<ObjId>) {
    let (zf, zr) = (spec.wheels[0].z, spec.wheels[2].z);
    let t0 = tyre(spec.wheels[0].tyre);
    let r = t0.r;
    let (front, wfront, rear, wx, cx, bulk, cabr, waist, wingy, bon, tuby, roof) =
        (-1.96, -1.87, 2.42, 0.85, 0.74, -0.68, 0.44, 1.26, 1.15, 1.235, 1.25, 1.97);
    let (black, steel_d, glass, lamp_w, lamp_a, lamp_r, chrome, paint) = (
        c.black.clone(),
        c.steel_d.clone(),
        c.glass.clone(),
        c.lamp_w.clone(),
        c.lamp_a.clone(),
        c.lamp_r.clone(),
        c.chrome.clone(),
        c.paint.clone(),
    );
    for s in [-1.0, 1.0] {
        c.well(bx(0.07, 0.15, 4.25, s * 0.43, 0.48, 0.2), &black);
    }
    c.add(bx(1.72, 0.17, 0.15, 0.0, 0.535, front + 0.075), &black);
    for s in [-1.0, 1.0] {
        c.add(bx(0.05, 0.08, 0.06, s * 0.3, 0.535, front - 0.02), &steel_d);
    }
    c.add(bx(1.45, 0.13, 0.12, 0.0, 0.60, rear + 0.06), &black);
    for s in [-1.0, 1.0] {
        c.add(bx(0.14, 0.13, 0.12, s * 0.72, 0.60, rear + 0.09), &black);
    }
    c.add(bx(0.12, 0.10, 0.12, 0.0, 0.55, rear + 0.14), &steel_d);
    c.add(bx(0.86, 0.48, 0.04, 0.0, 0.92, wfront + 0.01), &black);
    for i in 0..6 {
        let k = c.mat(0x3a3c3e);
        c.add(bx(0.80, 0.022, 0.02, 0.0, 0.74 + i as f64 * 0.07, wfront - 0.015), &k);
    }
    for i in -5..=5 {
        let k = c.mat(0x2e3032);
        c.add(bx(0.012, 0.42, 0.02, i as f64 * 0.07, 0.92, wfront - 0.013), &k);
    }
    c.add(bx(0.30, 0.05, 0.02, 0.0, 1.12, wfront - 0.02), &chrome);
    let f_arch = arch(zf, 0.50, 0.40, 10, Some(0.60));
    let mut wing =
        vec![[wfront, 0.62], [wfront, wingy - 0.03], [wfront + 0.04, wingy], [bulk - 0.02, wingy], [bulk - 0.02, 0.60]];
    wing.extend(f_arch);
    let wing_r = extrude_x(&wing, 0.42, wx);
    let wing_l = mirror_x(&wing_r);
    c.add(wing_r, &paint);
    c.add(wing_l, &paint);
    let g = c.g;
    for s in [-1.0, 1.0] {
        c.add(tube(&arch_pts(&arch(zf, 0.51, 0.40, 12, None), s * wx, Some(0.6)), 0.014, 12, 4, false), &black);
        c.lamp(s * 0.63, 0.96, wfront - 0.005, 0.09, &lamp_w, &chrome, -1.0, 0.08);
        c.add(bx(0.08, 0.05, 0.03, s * 0.56, 0.83, wfront - 0.015), &lamp_a);
        c.add(bx(0.08, 0.05, 0.03, s * 0.70, 0.83, wfront - 0.015), &lamp_w);
        c.add(bx(0.06, 0.06, 0.03, s * 0.80, 1.08, -1.0), &lamp_a);
        let mg = wheelkit::merge(&mut [
            rod(Vector3::new(s * 0.80, wingy, -1.45), Vector3::new(s * 0.86, 1.38, -1.47), 0.018, 0.0),
            bx(0.13, 0.10, 0.02, s * 0.88, 1.42, -1.47),
        ]);
        c.md.add_mesh(g, "mirror", mg, &steel_d);
    }
    c.wheel_house(spec, 0, &black, 1.08);
    c.add(
        extrude_x(
            &[
                [wfront, wingy],
                [bulk - 0.02, wingy],
                [bulk - 0.02, bon],
                [wfront + 0.05, bon - 0.01],
                [wfront, bon - 0.06],
            ],
            -0.43,
            0.43,
        ),
        &paint,
    );
    for s in [-1.0, 1.0] {
        c.add(bx(0.02, 0.02, 1.05, s * 0.3, bon + 0.005, -1.30), &paint);
    }
    let (tm, rm) = (c.tyre_m.clone(), c.rim_m.clone());
    let spare = mk::wheel_mesh(
        &mut c.md,
        g,
        &WheelKey { r, w: t0.w, rim: Some("lr"), tread: Some("xc"), rim_r: Some(0.205), studs: Some(5) },
        1.0,
        &tm,
        &rm,
    );
    rot(&mut c.md, spare, |e| e.z = PI / 2.0);
    pos(&mut c.md, spare, 0.0, bon + 0.10, -1.28);
    c.md.graph[spare].name = "spare".into();
    c.add(bx(2.0 * wx, 0.66, 0.08, 0.0, 0.93, bulk), &paint);
    c.add(bx(2.0 * wx, 0.06, 0.16, 0.0, bon + 0.03, bulk + 0.02), &paint);
    for s in [-1.0, 1.0] {
        c.add(bx(0.55, 0.09, 0.05, s * 0.4, 1.17, bulk - 0.065), &paint);
        c.add(bx(0.52, 0.015, 0.02, s * 0.4, 1.13, bulk - 0.08), &black);
    }
    let (sw, y0, y1, z0, z1) = (2.0 * cx, bon + 0.06, 1.89, bulk + 0.02, -0.44);
    let z_at = |y: f64| z0 + (z1 - z0) * (y - y0) / (y1 - y0);
    for (x0, x1) in [(-sw / 2.0, -sw / 2.0 + 0.05), (sw / 2.0 - 0.05, sw / 2.0), (-0.025, 0.025)] {
        c.add(quad([x0, y0, z0], [x1, y0, z0], [x1, y1, z1], [x0, y1, z1]), &paint);
    }
    c.add(rod(v([-sw / 2.0, y1, z1]), v([sw / 2.0, y1, z1]), 0.03, 0.0), &paint);
    c.add(rod(v([-sw / 2.0, y0, z0]), v([sw / 2.0, y0, z0]), 0.025, 0.0), &paint);
    for (xa, xb) in [(-sw / 2.0 + 0.05, -0.025), (0.025, sw / 2.0 - 0.05)] {
        c.add(
            quad(
                [xa, y0 + 0.02, z_at(y0 + 0.02)],
                [xb, y0 + 0.02, z_at(y0 + 0.02)],
                [xb, y1 - 0.025, z_at(y1 - 0.025)],
                [xa, y1 - 0.025, z_at(y1 - 0.025)],
            ),
            &glass,
        );
    }
    for x in [-0.45, 0.35] {
        c.add(
            rod(
                v([x, y0 + 0.03, z_at(y0 + 0.03) - 0.03]),
                v([x + 0.25, y0 + 0.28, z_at(y0 + 0.28) - 0.035]),
                0.012,
                0.0,
            ),
            &black,
        );
    }
    let door1 = 0.20;
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s > 0.0 { (wx - 0.03, wx) } else { (-wx, -wx + 0.03) };
        let (c0, c1) = if s > 0.0 { (cx - 0.03, cx) } else { (-cx, -cx + 0.03) };
        c.add(extrude_x(&[[bulk, 0.53], [bulk, waist], [cabr, waist], [cabr, 0.53]], x0, x1), &paint);
        let zw = z_at(waist + 0.05);
        let polys: [&[[f64; 2]]; 8] = [
            &[[z1, roof - 0.07], [cabr, roof - 0.04], [cabr, roof - 0.11], [z1 + 0.04, roof - 0.13]],
            &[[zw, waist + 0.04], [zw + 0.05, waist + 0.04], [z1 + 0.05, roof - 0.10], [z1, roof - 0.08]],
            &[[door1 - 0.04, waist], [door1 + 0.04, waist], [door1 + 0.04, roof - 0.08], [door1 - 0.04, roof - 0.09]],
            &[[door1 + 0.04, waist], [cabr, waist], [cabr, 1.48], [door1 + 0.04, 1.48]],
            &[[door1 + 0.04, 1.48], [0.27, 1.48], [0.27, 1.80], [door1 + 0.04, 1.80]],
            &[[0.39, 1.48], [cabr, 1.48], [cabr, 1.80], [0.39, 1.80]],
            &[[door1 + 0.04, 1.80], [cabr, 1.80], [cabr, roof - 0.08], [door1 + 0.04, roof - 0.08]],
            &[[zw, waist], [door1 - 0.04, waist], [door1 - 0.04, waist + 0.06], [zw, waist + 0.06]],
        ];
        for p in polys {
            c.add(extrude_x(p, c0, c1), &paint);
        }
        c.add(bx(0.11, 0.03, cabr - bulk, s * (wx + cx) / 2.0, waist, (bulk + cabr) / 2.0), &paint);
        let xg = s * (cx + 0.002);
        c.add(
            quad(
                [xg, waist + 0.06, z_at(waist + 0.06) + 0.04],
                [xg, waist + 0.06, door1 - 0.04],
                [xg, 1.84, door1 - 0.04],
                [xg, 1.84, z_at(1.84) + 0.04],
            ),
            &glass,
        );
        c.add(quad([xg, 1.48, 0.27], [xg, 1.48, 0.39], [xg, 1.80, 0.39], [xg, 1.80, 0.27]), &glass);
        c.add(bx(0.012, 0.66, 0.012, s * (wx + 0.002), 0.92, bulk + 0.01), &black);
        c.add(bx(0.012, 0.70, 0.012, s * (wx + 0.002), 0.92, door1), &black);
        for y in [0.82, 1.18] {
            c.add(bx(0.03, 0.07, 0.06, s * (wx + 0.01), y, bulk), &steel_d);
        }
        c.add(bx(0.03, 0.03, 0.10, s * (wx + 0.012), 1.18, door1 - 0.1), &chrome);
        c.add(bx(0.06, 0.08, cabr - bulk, s * (wx - 0.02), 0.53, (bulk + cabr) / 2.0), &black);
    }
    let (trim, floor_m, roof_m) = (c.trim.clone(), c.floor_m.clone(), c.roof_m.clone());
    c.add(bx(2.0 * wx, waist - 0.6, 0.05, 0.0, (waist + 0.6) / 2.0, cabr - 0.025), &paint);
    c.add(bx(2.0 * cx, 0.13, 0.05, 0.0, roof - 0.08, cabr - 0.025), &paint);
    for s in [-1.0, 1.0] {
        c.add(
            bx(cx - 0.45, roof - 0.14 - waist, 0.05, s * (cx + 0.45) / 2.0, (roof - 0.14 + waist) / 2.0, cabr - 0.025),
            &paint,
        );
    }
    c.add(bx(0.9, 0.22, 0.05, 0.0, waist + 0.11, cabr - 0.025), &paint);
    c.add(bx(2.0 * wx - 0.08, waist - 0.62, 0.012, 0.0, (waist + 0.6) / 2.0, cabr - 0.03), &trim);
    for s in [-1.0, 1.0] {
        c.add(bx(0.012, 0.56, cabr - bulk - 0.1, s * (wx - 0.035), 0.97, (bulk + cabr) / 2.0), &trim);
        c.add(bx(0.04, 0.02, cabr - bulk - 0.1, s * (wx - 0.05), waist - 0.01, (bulk + cabr) / 2.0), &trim);
    }
    c.add(bx(2.0 * wx - 0.08, 0.50, 0.012, 0.0, 0.98, bulk + 0.045), &trim);
    c.add(bx(0.22, 0.08, 0.7, 0.0, 0.80, bulk + 0.4), &floor_m);
    c.add(
        quad(
            [-0.45, waist + 0.25, cabr - 0.028],
            [0.45, waist + 0.25, cabr - 0.028],
            [0.45, roof - 0.15, cabr - 0.028],
            [-0.45, roof - 0.15, cabr - 0.028],
        ),
        &glass,
    );
    c.add(
        extrude_x(
            &[
                [z1 - 0.02, roof - 0.07],
                [cabr, roof - 0.04],
                [cabr, roof - 0.01],
                [cabr - 0.08, roof + 0.02],
                [z1 + 0.06, roof - 0.01],
                [z1 - 0.02, roof - 0.04],
            ],
            -cx - 0.02,
            cx + 0.02,
        ),
        &roof_m,
    );
    let k = c.mat(0x2f3232);
    c.add(bx(2.0 * wx - 0.06, 0.04, cabr - bulk - 0.05, 0.0, 0.74, (bulk + cabr) / 2.0), &k);
    c.add(bx(2.0 * wx - 0.1, 0.16, 0.13, 0.0, 1.15, bulk + 0.105), &trim);
    let vinyl = c.mat(pal::VINYL);
    c.seat(0.0, 0.84, -0.03, 1.5, &vinyl, 0.5, true);
    let tb0 = cabr + 0.02;
    let mut tub = vec![[tb0, 0.63], [tb0, tuby], [rear, tuby], [rear, 0.63]];
    tub.extend(arch(zr, 0.50, 0.40, 10, Some(0.63)));
    let tub_r = extrude_x(&tub, wx - 0.035, wx);
    let tub_l = mirror_x(&tub_r);
    c.add(tub_r, &paint);
    c.add(tub_l, &paint);
    for s in [-1.0, 1.0] {
        c.add(bx(0.06, 0.035, rear - tb0, s * (wx - 0.02), tuby + 0.005, (rear + tb0) / 2.0), &paint);
        c.add(tube(&arch_pts(&arch(zr, 0.51, 0.40, 12, None), s * wx, Some(0.63)), 0.014, 12, 4, false), &black);
        c.well(bx(0.36, 0.30, 0.90, s * 0.6, 0.93, zr), &paint);
        for z in [0.8, 1.5, 2.2] {
            c.add(bx(0.03, 0.04, 0.08, s * (wx + 0.01), tuby - 0.06, z), &steel_d);
        }
        c.add(bx(0.06, 0.12, 0.05, s * 0.72, 0.95, rear + 0.03), &lamp_r);
        c.add(bx(0.06, 0.06, 0.05, s * 0.72, 0.85, rear + 0.03), &lamp_a);
    }
    let k = c.mat(0x5a5c58);
    c.add(bx(2.0 * wx - 0.06, 0.04, rear - tb0 - 0.02, 0.0, 0.80, (rear + tb0) / 2.0), &k);
    c.add(bx(2.0 * wx, tuby - 0.78, 0.04, 0.0, (tuby + 0.78) / 2.0, tb0), &paint);
    c.add(bx(2.0 * wx - 0.08, tuby - 0.66, 0.04, 0.0, (tuby + 0.66) / 2.0, rear), &paint);
    for s in [-1.0, 1.0] {
        c.add(bx(0.05, 0.06, 0.05, s * 0.74, tuby - 0.04, rear + 0.02), &steel_d);
    }
    let pf = c.plate("KXA 409F", "#f2f0e6", 0.5, 0.11);
    pos(&mut c.md, pf, 0.0, 0.535, front - 0.005);
    rot(&mut c.md, pf, |e| e.y = PI);
    let pr = c.plate("KXA 409F", "#e8c838", 0.5, 0.11);
    pos(&mut c.md, pr, -0.3, 0.94, rear + 0.025);
    let badge = c.lettering("LAND-ROVER", "#e8e6dc", 0.42, 0.06);
    pos(&mut c.md, badge, 0.0, 1.12, wfront - 0.025);
    rot(&mut c.md, badge, |e| e.y = PI);
    // the tilt
    let tilt = c.md.add_group(g, "tilt");
    let mut tb = builder(Some(wear(0.3, 0.0, 0.3, 99.0, 0.35)));
    let canvas = c.mat(0x9a8f6a);
    let canvas_d = c.mat(0x857b5a);
    let add_t = |c: &mut Ctx, tb: &mut Builder, geo: BufferGeometry, key: &str| {
        let mt = mk::bm(&c.md, key);
        tb.add(geo, mt);
    };
    for z in [tb0 + 0.15, 1.45, 2.30] {
        let pts = [
            v([-wx, tuby, z]),
            v([-wx, roof - 0.03, z]),
            v([-wx + 0.1, roof + 0.05, z]),
            v([wx - 0.1, roof + 0.05, z]),
            v([wx, roof - 0.03, z]),
            v([wx, tuby, z]),
        ];
        add_t(c, &mut tb, tube(&pts, 0.014, 14, 5, false), &steel_d);
    }
    add_t(
        c,
        &mut tb,
        extrude_x(
            &[[tb0, roof + 0.01], [rear + 0.02, roof + 0.01], [rear + 0.02, roof + 0.06], [tb0, roof + 0.06]],
            -wx - 0.01,
            wx + 0.01,
        ),
        &canvas,
    );
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s > 0.0 { (wx, wx + 0.012) } else { (-wx - 0.012, -wx) };
        add_t(
            c,
            &mut tb,
            extrude_x(&[[tb0, tuby], [tb0, roof + 0.01], [rear + 0.02, roof + 0.01], [rear + 0.02, tuby]], x0, x1),
            &canvas_d,
        );
    }
    add_t(c, &mut tb, bx(2.0 * wx, roof - tuby - 0.1, 0.012, 0.0, (roof + tuby + 0.1) / 2.0, rear + 0.02), &canvas_d);
    build(&mut c.md, &mut tb, tilt, "tiltCanvas");
    (Some(tilt), Some(spare))
}

// ------------------------------------------------------------------------------------------------ Toyota Hilux

fn build_hilux(spec: &Spec, c: &mut Ctx) {
    let (zf, zr) = (spec.wheels[0].z, spec.wheels[2].z);
    let (front, rear, wx, hood, cab0, cab1, roof, bed0) = (-2.09, 2.31, 0.82, 1.05, -0.95, 0.30, 1.70, 0.38);
    let (black, steel_d, glass, lamp_w, lamp_a, lamp_r, chrome, paint) = (
        c.black.clone(),
        c.steel_d.clone(),
        c.glass.clone(),
        c.lamp_w.clone(),
        c.lamp_a.clone(),
        c.lamp_r.clone(),
        c.chrome.clone(),
        c.paint.clone(),
    );
    let (trim, floor_m, head_m) = (c.trim.clone(), c.floor_m.clone(), c.head_m.clone());
    for s in [-1.0, 1.0] {
        c.add(bx(0.07, 0.14, 4.0, s * 0.45, 0.50, 0.15), &black);
    }
    let mut fr = vec![
        [front + 0.06, 0.53],
        [front + 0.04, 0.98],
        [front + 0.12, 1.01],
        [cab0 + 0.15, hood],
        [cab0 + 0.15, 0.53],
    ];
    fr.extend(arch(zf, 0.47, 0.38, 10, Some(0.53)));
    let xi = wx - 0.03;
    let fskin = extrude_x(&fr, xi, wx);
    let fskin_l = mirror_x(&fskin);
    c.add(fskin, &paint);
    c.add(fskin_l, &paint);
    c.add(
        extrude_x(
            &[
                [front + 0.04, 0.98],
                [front + 0.12, 1.01],
                [cab0, hood],
                [cab0, hood - 0.04],
                [front + 0.12, 0.97],
                [front + 0.04, 0.94],
            ],
            -xi,
            xi,
        ),
        &paint,
    );
    c.add(bx(2.0 * xi, 0.45, 0.03, 0.0, 0.755, front + 0.07), &paint);
    c.add(bx(2.0 * xi, 0.03, cab0 - front, 0.0, 0.53, (front + cab0) / 2.0), &black);
    for s in [-1.0, 1.0] {
        c.add(tube(&arch_pts(&arch(zf, 0.48, 0.38, 12, None), s * wx, Some(0.53)), 0.016, 12, 4, false), &black);
        c.add(bx(0.01, 0.025, 0.95, s * 0.36, hood + 0.005, -1.48), &paint);
    }
    c.add(bx(0.74, 0.012, 0.012, 0.0, hood + 0.005, cab0 + 0.04), &black);
    c.add(bx(1.46, 0.28, 0.03, 0.0, 0.81, front + 0.035), &black);
    for i in 0..4 {
        c.add(bx(0.74, 0.022, 0.02, 0.0, 0.72 + i as f64 * 0.06, front + 0.015), &chrome);
    }
    for s in [-1.0, 1.0] {
        c.add(bx(0.24, 0.24, 0.03, s * 0.57, 0.81, front + 0.02), &chrome);
        c.lamp(s * 0.57, 0.81, front + 0.005, 0.085, &lamp_w, &black, -1.0, 0.03);
        c.add(bx(0.16, 0.05, 0.03, s * 0.58, 0.64, front + 0.03), &lamp_a);
        c.add(bx(0.05, 0.05, 0.02, s * 0.81, 0.86, -1.95), &lamp_a);
    }
    let toy = c.lettering("TOYOTA", "#d8dade", 0.36, 0.05);
    pos(&mut c.md, toy, 0.0, 0.935, front + 0.012);
    rot(&mut c.md, toy, |e| e.y = PI);
    c.add(bx(1.64, 0.10, 0.10, 0.0, 0.56, front - 0.02), &chrome);
    for s in [-1.0, 1.0] {
        c.add(bx(0.04, 0.10, 0.06, s * 0.45, 0.48, front + 0.05), &black);
    }
    c.wheel_house(spec, 0, &black, 0.98);
    let cskin = extrude_x(&[[cab0 + 0.15, 0.53], [cab0 + 0.15, hood], [cab1, hood], [cab1, 0.53]], xi, wx);
    let cskin_l = mirror_x(&cskin);
    c.add(cskin, &paint);
    c.add(cskin_l, &paint);
    c.add(bx(2.0 * xi, hood - 0.53, 0.03, 0.0, (hood + 0.53) / 2.0, cab1 - 0.02), &paint);
    c.add(bx(2.0 * xi, 0.03, cab1 - cab0, 0.0, 0.625, (cab0 + cab1) / 2.0), &floor_m);
    c.add(bx(0.26, 0.10, 0.9, 0.0, 0.69, -0.45), &floor_m);
    c.add(bx(2.0 * xi, hood - 0.62, 0.03, 0.0, (hood + 0.62) / 2.0, cab0 + 0.01), &trim);
    c.add(
        extrude_x(
            &[[cab0 + 0.02, 0.78], [cab0 + 0.02, 1.055], [-0.72, 1.085], [-0.515, 1.07], [-0.515, 0.78]],
            -xi,
            xi,
        ),
        &trim,
    );
    for s in [-1.0, 1.0] {
        c.add(
            bx(
                0.012,
                hood - 0.63,
                cab1 - cab0 - 0.02,
                s * (xi - 0.006),
                (hood + 0.63) / 2.0,
                (cab0 + cab1) / 2.0 - 0.01,
            ),
            &trim,
        );
        c.add(bx(0.09, 0.025, cab1 - cab0 - 0.02, s * (xi - 0.015), hood + 0.008, (cab0 + cab1) / 2.0 - 0.01), &trim);
        let k = c.mat(0x6a6460);
        c.add(bx(0.03, 0.03, 0.18, s * (xi - 0.025), 0.90, -0.15), &k);
    }
    c.add(bx(2.0 * xi, 1.18 - 0.63, 0.012, 0.0, (1.18 + 0.63) / 2.0, cab1 - 0.05), &trim);
    for s in [-1.0, 1.0] {
        c.add(bx(0.24, roof - 1.18, 0.012, s * 0.64, (roof + 1.18) / 2.0, cab1 - 0.05), &trim);
    }
    c.add(bx(1.06, roof - 1.57, 0.012, 0.0, (roof + 1.57) / 2.0, cab1 - 0.05), &trim);
    c.add(bx(2.0 * 0.72 - 0.06, 0.01, cab1 - 0.06 + 0.46, 0.0, roof - 0.04, (cab1 - 0.06 - 0.46) / 2.0), &head_m);
    for s in [-1.0, 1.0] {
        for z in [-0.88, 0.22] {
            c.add(bx(0.012, 0.50, 0.012, s * (wx + 0.002), 0.80, z), &black);
        }
        c.add(bx(0.025, 0.025, 0.11, s * (wx + 0.01), 0.98, 0.10), &chrome);
        c.add(rod(v([s * 0.80, 1.07, -0.82]), v([s * 0.95, 1.20, -0.86]), 0.02, 0.0), &black);
        c.add(bx(0.04, 0.13, 0.11, s * 0.97, 1.22, -0.86), &black);
    }
    let (ww, wr, zws) = (0.80, 0.72, -0.48);
    for s in [-1.0, 1.0] {
        c.add(rod(v([s * ww, hood, cab0 + 0.02]), v([s * wr, roof, zws]), 0.06, 0.0), &paint);
        c.add(rod(v([s * ww, hood, cab1 - 0.04]), v([s * wr, roof, cab1 - 0.06]), 0.10, 0.0), &paint);
        c.add(
            quad(
                [s * ww, hood + 0.02, cab0 + 0.06],
                [s * ww, hood + 0.02, cab1 - 0.1],
                [s * wr, roof - 0.03, cab1 - 0.1],
                [s * wr, roof - 0.03, zws + 0.04],
            ),
            &glass,
        );
    }
    c.add(extrude_y(&[[-wr, zws], [wr, zws], [wr, cab1 - 0.04], [-wr, cab1 - 0.04]], roof - 0.03, roof + 0.01), &paint);
    c.add(
        quad(
            [-ww + 0.04, hood + 0.02, cab0 + 0.03],
            [ww - 0.04, hood + 0.02, cab0 + 0.03],
            [wr - 0.04, roof - 0.03, zws + 0.01],
            [-wr + 0.04, roof - 0.03, zws + 0.01],
        ),
        &glass,
    );
    c.add(bx(2.0 * ww, 0.05, 0.06, 0.0, hood + 0.02, cab0 + 0.02), &black);
    for x in [-0.4, 0.3] {
        c.add(rod(v([x, hood + 0.05, cab0 + 0.05]), v([x + 0.32, hood + 0.07, cab0 + 0.02]), 0.012, 0.0), &black);
    }
    c.add(bx(2.0 * ww, 1.20 - hood, 0.04, 0.0, (1.20 + hood) / 2.0, cab1 - 0.02), &paint);
    for s in [-1.0, 1.0] {
        c.add(bx(0.27, 0.37, 0.04, s * 0.625, 1.375, cab1 - 0.02), &paint);
    }
    c.add(bx(2.0 * wr, roof - 1.55, 0.04, 0.0, (roof + 1.55) / 2.0, cab1 - 0.02), &paint);
    c.add(
        quad(
            [-0.5, 1.20, cab1 + 0.004],
            [0.5, 1.20, cab1 + 0.004],
            [0.46, 1.55, cab1 + 0.004],
            [-0.46, 1.55, cab1 + 0.004],
        ),
        &glass,
    );
    let sm = c.mat(0x5a4632);
    c.seat(0.0, 0.78, -0.12, 1.45, &sm, 0.52, true);
    let mut bed = vec![[bed0, 0.62], [bed0, 1.17], [rear, 1.17], [rear, 0.62]];
    bed.extend(arch(zr, 0.47, 0.38, 10, Some(0.62)));
    let bed_r = extrude_x(&bed, wx - 0.035, wx);
    let bed_l = mirror_x(&bed_r);
    c.add(bed_r, &paint);
    c.add(bed_l, &paint);
    for s in [-1.0, 1.0] {
        c.add(bx(0.07, 0.035, rear - bed0, s * (wx - 0.02), 1.175, (rear + bed0) / 2.0), &paint);
        c.add(tube(&arch_pts(&arch(zr, 0.48, 0.38, 12, None), s * wx, Some(0.62)), 0.016, 12, 4, false), &black);
        c.add(bx(0.30, 0.26, 0.86, s * 0.62, 0.86, zr), &paint);
        c.add(bx(0.07, 0.28, 0.04, s * 0.76, 0.92, rear + 0.02), &lamp_r);
        c.add(bx(0.07, 0.07, 0.04, s * 0.76, 0.74, rear + 0.02), &lamp_w);
        c.add(bx(0.012, 0.012, 1.6, s * (wx + 0.003), 0.98, 1.3), &black);
    }
    let k = c.mat(0x3a3a38);
    c.add(bx(2.0 * wx - 0.06, 0.04, rear - bed0, 0.0, 0.80, (rear + bed0) / 2.0), &k);
    c.add(bx(2.0 * wx, 0.55, 0.04, 0.0, 0.90, bed0), &paint);
    c.add(bx(2.0 * wx - 0.08, 0.53, 0.04, 0.0, 0.90, rear), &paint);
    let tg = c.lettering("TOYOTA", "#e8e6dc", 0.9, 0.14);
    pos(&mut c.md, tg, 0.0, 1.0, rear + 0.022);
    c.add(bx(1.58, 0.11, 0.14, 0.0, 0.56, rear + 0.06), &chrome);
    let pf = c.plate("JL-62-41", "#f2f0e6", 0.48, 0.11);
    pos(&mut c.md, pf, 0.0, 0.56, front - 0.075);
    rot(&mut c.md, pf, |e| e.y = PI);
    let pr = c.plate("JL-62-41", "#f2f0e6", 0.48, 0.11);
    pos(&mut c.md, pr, 0.0, 0.74, rear + 0.025);
    let _ = steel_d;
}

// ------------------------------------------------------------------------------------------------ VW Beetle

/// `ring(z, yb, yt, w, n, N = 14)`: a superellipse ring from the right side over the roof to the left.
fn ring(z: f64, yb: f64, yt: f64, w: f64, n: f64) -> Vec<[f64; 3]> {
    let nn = 14;
    (0..=nn)
        .map(|i| {
            let a = PI * i as f64 / nn as f64;
            let (c, s) = (m::cos(a), m::sin(a));
            let sg = if c > 0.0 {
                1.0
            } else if c < 0.0 {
                -1.0
            } else {
                c
            };
            [w * sg * m::pow(c.abs(), 2.0 / n), yb + (yt - yb) * m::pow(s.abs(), 2.0 / n), z]
        })
        .collect()
}

/// `loftSplit(rings, matFn)`: each quad (a b c, a c d) into bucket 0 or 1 by its centre.
fn loft_split(rings: &[Vec<[f64; 3]>], mat_fn: impl Fn(f64, f64, f64) -> usize) -> [Option<BufferGeometry>; 2] {
    let mut buckets: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    for r in 0..rings.len() - 1 {
        for k in 0..rings[r].len() - 1 {
            let (a, b, c, d) = (rings[r][k], rings[r][k + 1], rings[r + 1][k + 1], rings[r + 1][k]);
            let cx = (a[0] + b[0] + c[0] + d[0]) / 4.0;
            let cy = (a[1] + b[1] + c[1] + d[1]) / 4.0;
            let cz = (a[2] + b[2] + c[2] + d[2]) / 4.0;
            let mm = mat_fn(cx, cy, cz);
            for q in [a, b, c, a, c, d] {
                buckets[mm].extend(q);
            }
        }
    }
    buckets.map(|arr| if arr.is_empty() { None } else { Some(soup(&arr)) })
}

/// `fanCap(R, centre)`
fn fan_cap(rr: &[[f64; 3]], centre: [f64; 3]) -> BufferGeometry {
    let mut arr = Vec::new();
    for k in 0..rr.len() - 1 {
        for q in [rr[k], rr[k + 1], centre] {
            arr.extend(q);
        }
    }
    soup(&arr)
}

fn build_beetle(spec: &Spec, c: &mut Ctx) {
    let (black, steel_d, glass, lamp_w, lamp_a, lamp_r, chrome, paint) = (
        c.black.clone(),
        c.steel_d.clone(),
        c.glass.clone(),
        c.lamp_w.clone(),
        c.lamp_a.clone(),
        c.lamp_r.clone(),
        c.chrome.clone(),
        c.paint.clone(),
    );
    let mut st0: Vec<[f64; 5]> = vec![
        [-1.96, 0.56, 0.64, 0.34, 2.2],
        [-1.88, 0.50, 0.78, 0.52, 2.5],
        [-1.70, 0.47, 0.87, 0.60, 2.8],
        [-1.48, 0.46, 0.93, 0.64, 3.0],
        [-1.28, 0.46, 0.98, 0.66, 3.0],
        [-1.06, 0.46, 1.22, 0.70, 3.0],
        [-0.82, 0.46, 1.42, 0.73, 3.2],
        [-0.55, 0.46, 1.48, 0.74, 3.2],
        [-0.20, 0.46, 1.50, 0.75, 3.2],
        [0.22, 0.46, 1.50, 0.75, 3.2],
        [0.34, 0.46, 1.49, 0.75, 3.2],
        [0.70, 0.46, 1.43, 0.74, 3.1],
        [0.95, 0.46, 1.33, 0.72, 3.0],
        [1.12, 0.46, 1.22, 0.70, 3.0],
        [1.30, 0.46, 1.09, 0.68, 3.0],
        [1.55, 0.46, 0.98, 0.66, 2.9],
        [1.80, 0.45, 0.85, 0.62, 2.6],
        [1.98, 0.44, 0.70, 0.54, 2.3],
        [2.06, 0.46, 0.58, 0.36, 2.1],
    ];
    for z in [-0.62, -0.45, -0.32, 0.6, 0.95, 1.40] {
        let k = st0.iter().position(|r| r[0] > z).unwrap();
        let (a, b) = (st0[k - 1], st0[k]);
        let t = (z - a[0]) / (b[0] - a[0]);
        let mut row = [0.0; 5];
        for i in 0..5 {
            row[i] = if i == 0 { z } else { a[i] + (b[i] - a[i]) * t };
        }
        st0.insert(k, row);
    }
    let (zf, zr) = (spec.wheels[0].z, spec.wheels[2].z);
    let arch_at = |z: f64| trace_at(beetletrace::BOTTOM, z, m::min);
    let st: Vec<[f64; 5]> = st0
        .iter()
        .map(|&[z, yb, yt, w, n]| {
            let ty = if z > -1.9 && z < 1.98 { trace_at(beetletrace::TOP, z, m::max) } else { None };
            let in_arch = (z - zf).abs() < 0.42 || (z - zr).abs() < 0.42;
            let ab = if in_arch { arch_at(z) } else { None };
            [z, ab.map_or(yb, |ab| m::max(yb, ab - 0.03)), ty.unwrap_or(yt), w, n]
        })
        .collect();
    let rings: Vec<Vec<[f64; 3]>> = st.iter().map(|&[z, yb, yt, w, n]| ring(z, yb, yt, w, n)).collect();
    let is_glass = |x: f64, y: f64, z: f64| {
        if z > -0.60 && z < -0.31 && y > 1.07 && x.abs() < 0.645 {
            return 1;
        }
        if z > -0.50
            && z < 0.93
            && y > 1.10
            && y < 1.40
            && x.abs() > 0.5
            && !(z > 0.40 && z < 0.50)
            && !(z > -0.33 && z < -0.29)
        {
            return 1;
        }
        if z > 0.98 && z < 1.34 && y > 1.12 && y < 1.40 && x.abs() < 0.40 {
            return 1;
        }
        0
    };
    let [body_g, glass_g] = loft_split(&rings, is_glass);
    c.add(body_g.unwrap(), &paint);
    if let Some(gg) = glass_g {
        c.add(gg, &glass);
    }
    c.add(fan_cap(&rings[0], [0.0, 0.56, -1.98]), &paint);
    let mut last = rings[rings.len() - 1].clone();
    last.reverse();
    c.add(fan_cap(&last, [0.0, 0.50, 2.08]), &paint);
    let k = c.mat(0x2c2c2a);
    c.well(bx(1.24, 0.06, 3.9, 0.0, 0.36, 0.05), &k);
    for s in [-1.0, 1.0] {
        c.add(bx(0.04, 0.11, 1.6, s * 0.66, 0.42, 0.02), &paint);
    }
    {
        let (trim, floor_m, head_m) = (c.trim.clone(), c.floor_m.clone(), c.head_m.clone());
        c.inner(bx(1.06, 0.50, 0.03, 0.0, 0.62, -1.0), &trim);
        c.inner(bx(0.16, 0.10, 1.85, 0.0, 0.44, -0.05), &floor_m);
        for s in [-1.0, 1.0] {
            c.inner(bx(0.012, 0.25, 0.20, s * 0.675, 0.58, -0.90), &trim);
            c.inner(bx(0.012, 0.50, 0.32, s * 0.545, 0.66, -0.86), &trim);
            c.inner(bx(0.11, 0.012, 0.32, s * 0.59, 0.76, -0.86), &trim);
            c.inner(bx(0.10, 0.36, 0.012, s * 0.585, 0.64, -0.70), &trim);
            c.inner(bx(0.012, 0.50, 0.34, s * 0.545, 0.62, 0.88), &trim);
            c.inner(bx(0.012, 0.56, 0.75, s * 0.68, 0.70, 0.05), &trim);
            c.inner(bx(0.012, 0.30, 0.20, s * 0.66, 0.60, -0.42), &trim);
            c.inner(bx(0.012, 0.50, 0.66, s * 0.66, 0.66, 0.66), &trim);
            let k = c.mat(0x6a6460);
            c.inner(bx(0.03, 0.03, 0.16, s * 0.665, 0.84, -0.3), &k);
            c.inner(bx(0.09, 0.012, 1.9, s * 0.635, 0.479, -0.05), &trim);
            c.inner(bx(0.012, 0.09, 1.9, s * 0.637, 0.43, -0.05), &trim);
        }
        c.inner(bx(1.04, 0.56, 0.03, 0.0, 0.66, 1.15), &trim);
        c.inner(bx(1.10, 0.02, 0.22, 0.0, 1.03, 1.05), &trim);
        let head: Vec<Vec<[f64; 3]>> = (0..rings.len())
            .filter(|&r| st[r][0] >= -0.45 && st[r][0] <= 0.95)
            .map(|r| rings[r][4..11].iter().map(|&[x, y, z]| [x * 0.95, 0.46 + (y - 0.46) * 0.975, z]).collect())
            .collect();
        let [hg, _] = loft_split(&head, |_, _, _| 0);
        c.add(hg.unwrap(), &head_m);
    }
    let extrude_loft = |rs: &[Vec<[f64; 3]>]| {
        let mut arr = Vec::new();
        for r in 0..rs.len() - 1 {
            for k in 0..rs[r].len() - 1 {
                let (a, b, cc, d) = (rs[r][k], rs[r][k + 1], rs[r + 1][k + 1], rs[r + 1][k]);
                for q in [a, b, cc, a, cc, d] {
                    arr.extend(q);
                }
            }
        }
        soup(&arr)
    };
    let fender = |prof: &[[f64; 2]], z0: f64, z1: f64| {
        let n = 12;
        let rs: Vec<Vec<[f64; 3]>> = (0..=n)
            .map(|i| {
                let z = z0 + (z1 - z0) * i as f64 / n as f64;
                let yt = pl(prof, z);
                let ta = arch_at(z);
                let lo = m::min(
                    yt - 0.06,
                    m::max(
                        0.40,
                        match ta {
                            Some(t) if t > 0.4 => t,
                            _ => yt - 0.24,
                        },
                    ),
                );
                vec![
                    [0.56, yt - 0.03, z],
                    [0.62, yt + 0.02, z],
                    [0.70, yt + 0.035, z],
                    [0.755, yt - 0.005, z],
                    [0.778, yt - 0.08, z],
                    [0.775, lo, z],
                ]
            })
            .collect();
        extrude_loft(&rs)
    };
    let ff = [
        [-2.0, 0.50],
        [-1.88, 0.66],
        [-1.62, 0.79],
        [-1.38, 0.84],
        [-1.2, 0.85],
        [-1.0, 0.80],
        [-0.86, 0.66],
        [-0.74, 0.43],
    ];
    let rf =
        [[0.74, 0.43], [0.88, 0.66], [1.02, 0.80], [1.2, 0.86], [1.42, 0.85], [1.65, 0.79], [1.88, 0.66], [2.02, 0.50]];
    for (prof, z0, z1) in [(&ff, -2.0, -0.74), (&rf, 0.74, 2.02)] {
        let fg = fender(prof, z0, z1);
        let fl = mirror_x(&fg);
        c.add(fg, &paint);
        c.add(fl, &paint);
    }
    for s in [-1.0, 1.0] {
        c.add(bx(0.17, 0.035, 1.6, s * 0.70, 0.29, 0.02), &black);
        let (hx, hy, hz) = (s * 0.63, 0.84, -1.62);
        c.add(cyl_z(0.095, 0.22, hx, hy - 0.02, hz + 0.05, 14.0, 0.06), &paint);
        c.add(cyl_z(0.088, 0.012, hx, hy, hz - 0.065, 14.0, 0.088), &lamp_w);
        let mut t = torus_geometry(0.09, 0.008, 4.0, 16.0, 2.0 * PI);
        t.translate(hx, hy, hz - 0.065);
        c.add(t, &chrome);
        c.add(bx(0.05, 0.04, 0.05, s * 0.50, 0.72, -1.93), &lamp_a);
        c.add(bxr(0.09, 0.15, 0.07, s * 0.66, 0.72, 1.80, -0.35), &lamp_r);
        c.add(bxr(0.09, 0.04, 0.071, s * 0.66, 0.64, 1.83, -0.35), &lamp_a);
        c.add(bx(0.012, 0.55, 0.012, s * 0.745, 0.80, -0.62), &black);
        c.add(bx(0.012, 0.55, 0.012, s * 0.745, 0.80, 0.45), &black);
        c.add(bx(0.02, 0.025, 0.10, s * 0.75, 1.0, 0.36), &chrome);
        c.add(bx(0.03, 0.02, 1.5, s * 0.735, 0.70, -0.05), &chrome);
        for z in [-2.02, 2.12] {
            c.add(bx(0.045, 0.16, 0.05, s * 0.42, 0.50, z), &chrome);
        }
    }
    for z in [-2.03, 2.13] {
        c.add(bx(1.52, 0.09, 0.05, 0.0, 0.47, z), &chrome);
        for s in [-1.0, 1.0] {
            c.add(bx(0.05, 0.05, 0.14, s * 0.45, 0.45, z + sign(z) * -0.08), &steel_d);
        }
    }
    c.add(bxr(0.03, 0.012, 0.52, 0.0, trace_at(beetletrace::TOP, -1.2, m::max).unwrap() + 0.01, -1.2, -0.12), &chrome);
    c.add(cyl_z(0.05, 0.02, 0.0, 0.78, -1.93, 16.0, 0.05), &chrome);
    for i in 0..4 {
        for s in [-1.0, 1.0] {
            c.add(bxr(0.16, 0.012, 0.03, s * 0.12, 0.98 - i as f64 * 0.035, 1.60 + i as f64 * 0.04, 0.6), &black);
        }
    }
    c.add(bx(0.12, 0.03, 0.04, 0.0, 0.82, 1.90), &chrome);
    c.add(bx(0.12, 0.04, 0.05, 0.0, 0.70, 2.0), &chrome);
    c.add(cyl_z(0.025, 0.16, 0.28, 0.40, 2.12, 8.0, 0.025), &steel_d);
    c.add(cyl_z(0.025, 0.16, -0.28, 0.40, 2.12, 8.0, 0.025), &steel_d);
    for x in [-0.35, 0.2] {
        c.add(rod(v([x, 1.08, -0.63]), v([x + 0.30, 1.10, -0.62]), 0.012, 0.0), &black);
    }
    c.add(rod(v([-0.71, 1.1, -0.52]), v([-0.82, 1.17, -0.52]), 0.02, 0.0), &chrome);
    c.add(cyl_x(0.055, 0.02, -0.84, 1.18, -0.52, 12.0, 0.055), &chrome);
    let trim = c.trim.clone();
    c.add(bx(0.90, 0.13, 0.12, 0.0, 0.925, -0.62), &trim);
    let sm = c.mat(0x3a2f28);
    c.seat(-0.33, 0.58, -0.05, 0.46, &sm, 0.55, false);
    c.seat(0.33, 0.58, -0.05, 0.46, &sm, 0.55, false);
    c.seat(0.0, 0.56, 0.74, 1.0, &sm, 0.42, true);
    let pf = c.plate("VW 1200", "#f2f0e6", 0.46, 0.10);
    pos(&mut c.md, pf, 0.0, 0.60, -2.0);
    rot(&mut c.md, pf, |e| e.y = PI);
    let pr = c.plate("DK 54-17", "#f2f0e6", 0.36, 0.13);
    pos(&mut c.md, pr, 0.0, 0.78, 2.005);
    rot(&mut c.md, pr, |e| e.x = -0.35);
}

// ------------------------------------------------------------------------------------------------ Lada 2101

fn build_lada(spec: &Spec, c: &mut Ctx) {
    let (zf, zr) = (spec.wheels[0].z, spec.wheels[2].z);
    let (front, rear, wx, belt, roof, ws, deck) = (-1.75, 2.17, 0.805, 0.93, 1.41, -0.82, 1.50);
    let (black, steel_d, glass, lamp_w, lamp_a, lamp_r, chrome, paint) = (
        c.black.clone(),
        c.steel_d.clone(),
        c.glass.clone(),
        c.lamp_w.clone(),
        c.lamp_a.clone(),
        c.lamp_r.clone(),
        c.chrome.clone(),
        c.paint.clone(),
    );
    let (trim, floor_m, head_m) = (c.trim.clone(), c.floor_m.clone(), c.head_m.clone());
    let mut body = vec![
        [front, 0.29],
        [front - 0.01, 0.74],
        [front + 0.05, 0.83],
        [ws, belt],
        [deck, belt],
        [rear - 0.08, 0.87],
        [rear, 0.80],
        [rear, 0.29],
    ];
    body.extend(arch(zr, 0.38, 0.287, 10, Some(0.27)));
    body.extend(arch(zf, 0.38, 0.287, 10, Some(0.27)));
    let skin = extrude_x(&body, wx - 0.03, wx);
    let skin_l = mirror_x(&skin);
    c.add(skin, &paint);
    c.add(skin_l, &paint);
    let xi = wx - 0.03;
    c.add(extrude_x(&[[front + 0.05, 0.83], [ws, belt], [ws, belt - 0.04], [front + 0.05, 0.79]], -xi, xi), &paint);
    c.add(extrude_x(&[[deck, belt], [rear - 0.08, 0.87], [rear - 0.08, 0.83], [deck, belt - 0.04]], -xi, xi), &paint);
    c.add(bx(2.0 * xi, 0.48, 0.03, 0.0, 0.54, front + 0.02), &paint);
    c.add(bx(2.0 * xi, 0.52, 0.03, 0.0, 0.55, rear - 0.02), &paint);
    c.add(bx(2.0 * xi, 0.03, ws - front, 0.0, 0.32, (front + ws) / 2.0), &black);
    c.add(bx(2.0 * xi, 0.03, rear - 1.22, 0.0, 0.32, (rear + 1.22) / 2.0), &black);
    c.add(bx(2.0 * xi, 0.03, 2.17, 0.0, 0.345, 0.135), &floor_m);
    c.add(bx(0.26, 0.11, 1.6, 0.0, 0.415, -0.15), &floor_m);
    c.add(bx(2.0 * xi, 0.56, 0.03, 0.0, 0.64, ws), &trim);
    c.add(
        extrude_x(
            &[[ws, 0.55], [ws, belt - 0.005], [ws + 0.17, belt + 0.035], [ws + 0.35, belt + 0.03], [ws + 0.35, 0.55]],
            -xi,
            xi,
        ),
        &trim,
    );
    c.add(bx(0.3, 0.2, 0.3, 0.0, 0.55, ws + 0.2), &trim);
    for s in [-1.0, 1.0] {
        c.add(bx(0.012, belt - 0.38, 2.14, s * (xi - 0.006), (belt + 0.38) / 2.0, 0.135), &trim);
        c.add(bx(0.04, 0.02, 2.14, s * (xi - 0.02), belt - 0.005, 0.135), &trim);
        for z in [-0.45, 0.55] {
            let k = c.mat(0x6a6460);
            c.add(bx(0.03, 0.03, 0.18, s * (xi - 0.025), 0.80, z), &k);
        }
    }
    c.add(bx(2.0 * xi, belt - 0.38, 0.03, 0.0, (belt + 0.38) / 2.0, 1.22), &trim);
    c.add(bx(2.0 * xi, 0.02, 0.4, 0.0, belt - 0.01, 1.03), &trim);
    c.add(bx(2.0 * 0.65, 0.01, 1.18, 0.0, roof - 0.03, 0.18), &head_m);
    for s in [-1.0, 1.0] {
        for zc in [zf, zr] {
            c.add(tube(&arch_pts(&arch(zc, 0.385, 0.287, 12, Some(0.27)), s * wx, None), 0.01, 12, 4, false), &black);
        }
        for z in [ws - 0.01, 0.16, 0.98] {
            c.add(bx(0.012, 0.56, 0.012, s * (wx + 0.002), 0.62, z), &black);
        }
        for z in [0.0, 0.85] {
            c.add(bx(0.022, 0.025, 0.10, s * (wx + 0.01), 0.84, z), &chrome);
        }
        c.add(bx(0.02, 0.025, 3.8, s * (wx + 0.008), 0.66, (front + rear) / 2.0), &chrome);
        c.add(bx(0.012, 0.012, deck - ws - 0.1, s * (wx + 0.002), belt - 0.01, (ws + deck) / 2.0), &black);
    }
    for s in [-1.0, 1.0] {
        c.add(bx(0.01, 0.012, ws - front - 0.1, s * 0.66, 0.89, (front + ws) / 2.0), &black);
        c.add(bx(0.01, 0.012, rear - deck - 0.12, s * 0.66, 0.91, (deck + rear) / 2.0), &black);
    }
    c.add(bx(1.32, 0.012, 0.01, 0.0, belt - 0.01, ws - 0.03), &black);
    c.add(bx(1.32, 0.012, 0.01, 0.0, belt, deck + 0.03), &black);
    c.wheel_house(spec, 0, &black, 0.80);
    c.wheel_house(spec, 1, &black, 0.80);
    let (ww, wr, za, zc) = (0.76, 0.67, -0.38, 0.95);
    for s in [-1.0, 1.0] {
        c.add(rod(v([s * ww, belt, ws]), v([s * wr, roof, za]), 0.055, 0.0), &paint);
        c.add(rod(v([s * (ww - 0.01), belt, 0.18]), v([s * wr, roof, 0.18]), 0.07, 0.0), &paint);
        c.add(rod(v([s * (ww - 0.01), belt, 1.26]), v([s * wr, roof, zc]), 0.11, 0.0), &paint);
        c.add(
            quad(
                [s * ww, belt - 0.01, ws + 0.05],
                [s * (ww - 0.01), belt - 0.01, 0.14],
                [s * wr, roof - 0.02, 0.14],
                [s * wr, roof - 0.02, za + 0.04],
            ),
            &glass,
        );
        c.add(
            quad(
                [s * (ww - 0.01), belt - 0.01, 0.22],
                [s * (ww - 0.01), belt - 0.01, 1.18],
                [s * wr, roof - 0.02, zc - 0.04],
                [s * wr, roof - 0.02, 0.22],
            ),
            &glass,
        );
        c.add(bx(0.02, 0.02, 1.25, s * wr, roof - 0.01, 0.18), &chrome);
    }
    c.add(extrude_y(&[[-wr, za], [wr, za], [wr, zc], [-wr, zc]], roof - 0.02, roof + 0.025), &paint);
    c.add(
        quad(
            [-ww + 0.04, belt + 0.01, ws - 0.01],
            [ww - 0.04, belt + 0.01, ws - 0.01],
            [wr - 0.03, roof - 0.015, za + 0.01],
            [-wr + 0.03, roof - 0.015, za + 0.01],
        ),
        &glass,
    );
    c.add(
        quad(
            [ww - 0.06, belt + 0.01, deck],
            [-ww + 0.06, belt + 0.01, deck],
            [-wr + 0.05, roof - 0.015, zc + 0.01],
            [wr - 0.05, roof - 0.015, zc + 0.01],
        ),
        &glass,
    );
    for s in [-1.0, 1.0] {
        c.add(
            quad(
                [s * (ww - 0.01), belt + 0.01, 1.26],
                [s * (ww - 0.06), belt + 0.01, deck],
                [s * (wr - 0.05), roof - 0.015, zc + 0.01],
                [s * wr, roof - 0.02, zc],
            ),
            &paint,
        );
    }
    for x in [-0.42, 0.18] {
        c.add(rod(v([x, belt + 0.02, ws - 0.04]), v([x + 0.36, belt + 0.05, ws + 0.01]), 0.012, 0.0), &black);
    }
    c.add(rod(v([-ww, 1.0, ws + 0.07]), v([-ww - 0.1, 1.06, ws + 0.07]), 0.02, 0.0), &chrome);
    c.add(bx(0.03, 0.08, 0.12, -ww - 0.12, 1.07, ws + 0.07), &chrome);
    c.add(bx(1.52, 0.26, 0.03, 0.0, 0.66, front - 0.005), &black);
    c.add(bx(1.54, 0.02, 0.02, 0.0, 0.795, front - 0.015), &chrome);
    c.add(bx(1.54, 0.02, 0.02, 0.0, 0.525, front - 0.015), &chrome);
    for i in 0..5 {
        c.add(bx(0.56, 0.012, 0.015, 0.0, 0.56 + i as f64 * 0.05, front - 0.02), &chrome);
    }
    for s in [-1.0, 1.0] {
        for x in [0.46, 0.65] {
            c.lamp(s * x, 0.66, front - 0.02, 0.078, &lamp_w, &chrome, -1.0, 0.04);
        }
    }
    let vaz = c.lettering("ЖИГУЛИ", "#d8dade", 0.3, 0.05);
    pos(&mut c.md, vaz, 0.0, 0.815, front - 0.003);
    rot(&mut c.md, vaz, |e| e.y = PI);
    for z in [front - 0.04, rear + 0.035] {
        c.add(bx(1.60, 0.07, 0.06, 0.0, 0.44, z), &chrome);
        c.add(bx(1.5, 0.02, 0.05, 0.0, 0.39, z), &black);
        for s in [-1.0, 1.0] {
            c.add(bx(0.05, 0.14, 0.07, s * 0.38, 0.45, z), &black);
        }
    }
    for s in [-1.0, 1.0] {
        c.add(bx(0.15, 0.045, 0.03, s * 0.55, 0.37, front + 0.02), &lamp_a);
    }
    for s in [-1.0, 1.0] {
        c.add(bx(0.30, 0.12, 0.03, s * 0.60, 0.70, rear + 0.005), &lamp_r);
        c.add(bx(0.10, 0.12, 0.031, s * 0.40, 0.70, rear + 0.005), &lamp_a);
        c.add(bx(0.06, 0.12, 0.032, s * 0.32, 0.70, rear + 0.006), &lamp_w);
    }
    c.add(cyl_z(0.018, 0.02, 0.0, 0.78, rear + 0.01, 8.0, 0.018), &chrome);
    c.add(cyl_z(0.022, 0.2, 0.45, 0.27, rear + 0.02, 8.0, 0.022), &steel_d);
    let pf = c.plate("Ж 41-27 ГР", "#f2f0e6", 0.48, 0.10);
    pos(&mut c.md, pf, 0.0, 0.50, front - 0.075);
    rot(&mut c.md, pf, |e| e.y = PI);
    let pr = c.plate("Ж 41-27 ГР", "#f2f0e6", 0.38, 0.13);
    pos(&mut c.md, pr, 0.0, 0.56, rear + 0.015);
    let sm = c.mat(0x6a4a34);
    c.seat(-0.35, 0.52, -0.02, 0.48, &sm, 0.58, false);
    c.seat(0.35, 0.52, -0.02, 0.48, &sm, 0.58, false);
    c.seat(0.0, 0.50, 0.82, 1.25, &sm, 0.5, true);
}
