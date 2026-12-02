//! `game/js/hueymodel.js`: the UH-1H's constants (`HUEY`) and `buildHueyMesh`, which returns the hi-fi model
//! (hueyhifi.js) with RenderKit surface on (the game's default) and the classic low-poly model otherwise.

use std::f64::consts::PI;

const D2R: f64 = PI / 180.0;

/// `HUEY`: the model's frame and the numbers the flight model and the weapons share with it (+x right, +y up, nose
/// along -z, origin at the CG, ground under the skids at y = -1.84).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Huey {
    pub ground: f64,
    pub hub: [f64; 3],
    pub mast_tilt: f64,
    /// main rotor radius (m)
    pub r: f64,
    pub chord: f64,
    /// rotor speed (rad/s): 324 rpm
    pub omega: f64,
    pub tr_hub: [f64; 3],
    pub tr_r: f64,
    pub tr_gear: f64,
    pub pods: [[f64; 3]; 2],
    /// M60 pintle (above the pod line)
    pub gun: [f64; 3],
}

pub const HUEY: Huey = Huey {
    ground: -1.84,
    hub: [0.0, 2.0, -0.12],
    mast_tilt: 5.0 * D2R,
    r: 7.32,
    chord: 0.53,
    omega: 33.93,
    tr_hub: [-0.39, 2.03, 8.70],
    tr_r: 1.295,
    tr_gear: 5.123,
    pods: [[-1.7, -0.4, -0.6], [1.7, -0.4, -0.6]],
    gun: [-1.22, -0.15, 0.25],
};

// ================================================================================================ the classic model
//
// `buildHueyClassic()`: the low-poly, flat-shaded model (the fallback with RenderKit surface off; with it on, the
// game's default, `buildHueyMesh` returns the hi-fi model). Its materials still come through gamemats' kit factory
// (`wrapFactory(Phong, 'flat', DETAIL.army)`), as the JS builds them.

use crate::hueyhifi::{BladeParts, CrewSlot, HueyHiFi, HueyLook, build_huey_hifi};
use ngc_core::jsmath as m;
use ngc_core::three::math_utils::smoothstep;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Quaternion, Vector2, Vector3};
use ngc_geo::airkit::{SlabPt, box_g, cyl_z, merge as kit_merge, slab};
use ngc_geo::curves::{CatmullRomCurve3, CurveType};
use ngc_geo::extrude::{shape_geometry, tube_geometry};
use ngc_geo::gamemats::{self as gm, Detail, GlassOpts, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    CylinderParams, circle_geometry, cone_geometry, cylinder_geometry, cylinder_geometry_with, plane_geometry,
    ring_geometry, sphere_geometry,
};
use ngc_geo::{Blending, BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};

const TAU: f64 = PI * 2.0;

/// `clamp(v, a, b)`.
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

/// `M(c, o)`: the classic kit factory (Phong legacy, flat-shaded, shininess 14; base role 'flat', DETAIL.army).
fn mk(c: u32, o: &Opts) -> Material {
    let f = gm::wrap_factory(
        |c, _o| Material {
            kind: MaterialKind::Phong,
            color: Color::from_hex(c as f64),
            flat_shading: true,
            shininess: 14.0,
            ..Material::default()
        },
        "flat",
        Some(gm::DETAIL_ARMY),
    );
    f(c, o)
}

fn rk_detail() -> Opts<'static> {
    Opts { rk: Rk::Spec { role: None, detail: gm::DetailSpec::Base }, ..Opts::default() }
}

fn basic(color: u32) -> Material {
    Material { kind: MaterialKind::Basic, color: Color::from_hex(color as f64), ..Material::default() }
}

fn basic_fx(color: u32, opacity: f64, additive: bool) -> Material {
    Material {
        transparent: true,
        opacity,
        depth_write: false,
        side: Side::Double,
        fog: false,
        blending: if additive { Blending::Additive } else { Blending::Normal },
        ..basic(color)
    }
}

/// `geom(pos, groups)`: a non-indexed geometry with computed normals.
fn geom(pos: &[f64], groups: &[(usize, usize, usize)]) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    for &(s, n, mi) in groups {
        g.add_group(s, n, mi);
    }
    g.compute_vertex_normals();
    g
}

/// `loft(rings, matFn, capA = -1, capB = -1)`: skin through rings; matFn -> material index or -1 (a hole); fans over
/// the end rings. (Not meshkit.js's loft: other winding, holes, two caps.)
fn loft(rings: &[Vec<[f64; 3]>], mat_fn: impl Fn(usize, usize) -> i32, cap_a: i32, cap_b: i32) -> BufferGeometry {
    let mut buckets: Vec<Option<Vec<f64>>> = Vec::new();
    let mut put = |mi: i32, pts: &[[f64; 3]]| {
        let mi = mi as usize;
        if buckets.len() <= mi {
            buckets.resize(mi + 1, None);
        }
        let b = buckets[mi].get_or_insert_with(Vec::new);
        for p in pts {
            b.extend_from_slice(p);
        }
    };
    for r in 0..rings.len() - 1 {
        for k in 0..rings[r].len() - 1 {
            let mi = mat_fn(r, k);
            if mi < 0 {
                continue;
            }
            let (a, b, c, d) = (rings[r][k], rings[r][k + 1], rings[r + 1][k + 1], rings[r + 1][k]);
            put(mi, &[a, c, b]);
            put(mi, &[a, d, c]);
        }
    }
    let fan = |put: &mut dyn FnMut(i32, &[[f64; 3]]), ring: &[[f64; 3]], mi: i32, front: bool| {
        let n = ring.len() as f64;
        let mut c = [0.0, 0.0, 0.0];
        for p in ring {
            c = [c[0] + p[0] / n, c[1] + p[1] / n, c[2] + p[2] / n];
        }
        for k in 0..ring.len() - 1 {
            if front {
                put(mi, &[ring[k], ring[k + 1], c]);
            } else {
                put(mi, &[ring[k], c, ring[k + 1]]);
            }
        }
    };
    if cap_a >= 0 {
        fan(&mut put, &rings[0], cap_a, true);
    }
    if cap_b >= 0 {
        fan(&mut put, &rings[rings.len() - 1], cap_b, false);
    }
    let mut pos = Vec::new();
    let mut groups = Vec::new();
    for (mi, b) in buckets.iter().enumerate() {
        if let Some(b) = b {
            groups.push((pos.len() / 3, b.len() / 3, mi));
            pos.extend_from_slice(b);
        }
    }
    geom(&pos, &groups)
}

/// `cylX(r, len, seg = 10)`.
fn cyl_x(r: f64, len: f64, seg: f64) -> BufferGeometry {
    let mut g = cylinder_geometry(r, r, len, seg);
    g.rotate_z(PI / 2.0);
    g
}

/// `rodG(a, b, w, seg = 0)`: a box (seg 0) or a cylinder of width w between two points.
fn rod_g(a: [f64; 3], b: [f64; 3], w: f64, seg: f64) -> BufferGeometry {
    rod_gv(Vector3::from_array(&a, 0), Vector3::from_array(&b, 0), w, seg)
}

fn rod_gv(a: Vector3, b: Vector3, w: f64, seg: f64) -> BufferGeometry {
    let d = b.sub(a);
    let l = d.length();
    let mut g = if seg != 0.0 {
        let mut c = cylinder_geometry(w / 2.0, w / 2.0, l, seg);
        c.rotate_x(PI / 2.0);
        c
    } else {
        ngc_geo::primitives::box_geometry(w, w, l)
    };
    let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), d.normalize());
    g.apply_matrix4(&Matrix4::compose(a.add(b).multiply_scalar(0.5), q, Vector3::new(1.0, 1.0, 1.0)));
    g
}

/// `tubeG(pts, r, seg = 16, rad = 6)`.
fn tube_g(pts: &[[f64; 3]], r: f64, seg: usize, rad: usize) -> BufferGeometry {
    let c = CatmullRomCurve3::new(
        pts.iter().map(|p| Vector3::from_array(p, 0)).collect(),
        false,
        CurveType::Centripetal,
        0.5,
    );
    tube_geometry(&c, seg, r, rad, false)
}

fn tr(mut g: BufferGeometry, x: f64, y: f64, z: f64) -> BufferGeometry {
    g.translate(x, y, z);
    g
}

const LV: [f64; 3] = [-0.45, -0.7, -0.95];

/// `rr(z, top, bot, w, rt, rb, lv)`: a rounded-rectangle half profile, 14 points top centre -> keel.
fn rr(z: f64, top: f64, bot: f64, w: f64, rt: f64, rb: f64, lv: &[f64; 3]) -> Vec<[f64; 3]> {
    let rb = m::min(m::min(rb, w), (top - bot) / 2.0);
    let rt = m::min(m::min(rt, w), top - bot - rb);
    let mut p = vec![[0.0, top], [w - rt, top]];
    let y_t = top - rt;
    let y_b = bot + rb;
    for a in [0.3927, 0.7854, 1.1781] {
        p.push([w - rt + rt * m::sin(a), y_t + rt * m::cos(a)]);
    }
    p.push([w, y_t]);
    for &y in lv {
        p.push([w, clamp(y, y_b, y_t)]);
    }
    p.push([w, y_b]);
    for a in [1.0472, 0.5236] {
        p.push([w - rb + rb * m::sin(a), y_b - rb * m::cos(a)]);
    }
    p.push([w - rb, bot]);
    p.push([0.0, bot]);
    p.into_iter().map(|[x, y]| [x, y, z]).collect()
}

/// `full(h)`: the half profile and its mirror (27 points).
fn full(h: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut v = h.to_vec();
    for p in h[..h.len() - 1].iter().rev() {
        v.push([-p[0], p[1], p[2]]);
    }
    v
}

fn qh(k: usize) -> usize {
    if k < 13 { k } else { 25 - k }
}

const CAB: [f64; 5] = [0.45, -1.15, 1.2, 0.32, 0.12];

fn fus_table() -> Vec<[f64; 6]> {
    let mut f = vec![
        [-3.80, -0.42, -0.50, 0.03, 0.03, 0.03],
        [-3.76, -0.27, -0.68, 0.44, 0.26, 0.2],
        [-3.66, -0.16, -0.86, 0.70, 0.40, 0.34],
        [-3.50, -0.03, -0.98, 0.89, 0.44, 0.32],
        [-3.25, 0.15, -1.07, 1.04, 0.44, 0.26],
        [-2.95, 0.31, -1.12, 1.12, 0.40, 0.2],
        [-2.65, 0.41, -1.15, 1.17, 0.36, 0.14],
        [-2.35, 0.45, -1.15, 1.19, 0.34, 0.12],
    ];
    for z in [-2.0, -1.6, -1.05, -0.95, 0.0, 0.95, 1.9, 2.3, 2.9] {
        f.push([z, CAB[0], CAB[1], CAB[2], CAB[3], CAB[4]]);
    }
    f.extend([
        [3.5, 0.47, -0.70, 0.92, 0.30, 0.30],
        [4.2, 0.53, -0.27, 0.50, 0.22, 0.22],
        [5.0, 0.55, -0.17, 0.43, 0.2, 0.2],
        [6.5, 0.58, 0.02, 0.32, 0.15, 0.15],
        [8.0, 0.60, 0.18, 0.22, 0.11, 0.11],
        [9.0, 0.62, 0.28, 0.16, 0.08, 0.08],
    ]);
    f
}

/// `skinMat(z0, z1, qh)`: 0 olive, 1 clear glass, 2 green roof glass, 3 anti-glare black, -1 open doorway.
fn skin_mat(z0: f64, z1: f64, qh: usize) -> i32 {
    if z0 >= -3.76 && z1 <= -3.66 && qh <= 4 {
        return 3;
    }
    if z0 >= -3.66 && z1 <= -2.35 && qh <= 5 {
        return 1;
    }
    if z0 >= -3.66 && z1 <= -2.95 && qh >= 9 {
        return 1;
    }
    if z0 >= -2.35 && z1 <= -1.6 && qh <= 2 {
        return 2;
    }
    if z0 >= -2.35 && z1 <= -1.05 && (qh == 4 || qh == 5) {
        return 1;
    }
    if z0 >= -2.35 && z1 <= -1.6 && qh == 7 {
        return 1;
    }
    if z0 >= -0.95 && z1 <= 0.95 && qh >= 4 && qh <= 8 {
        return -1;
    }
    0
}

/// The classic model's handles (`parts`) and crew places.
#[derive(Clone, Debug)]
pub struct ClassicParts {
    pub mast: ObjId,
    pub spin: ObjId,
    pub teeter: ObjId,
    pub stab: ObjId,
    pub blades: [BladeParts; 2],
    pub disc: ObjId,
    pub swash: ObjId,
    pub tail_rotor: ObjId,
    pub elevator: ObjId,
    pub gun: ObjId,
    pub gunner: ObjId,
    pub pods: [[ObjId; 7]; 2],
    pub beam: ObjId,
    pub shell: Vec<ObjId>,
    pub crew: Vec<CrewSlot>,
}

/// The textures the classic model's decals name (canvas drawings in the JS: "U.S. ARMY" and the tail number).
pub const CLASSIC_TEXTURES: [&str; 2] = ["huey.classic.army", "huey.classic.serial"];

/// `armyDecal()` / `serialDecal()`: the classic model's two decals (subdued black on olive drab), by name.
pub fn draw_classic_canvas(c: &mut ngc_canvas::Ctx2d, name: &str) -> bool {
    let (font, text, x, y) = match name {
        "huey.classic.army" => ("bold 34px sans-serif", "U.S. ARMY", 128.0, 22.0),
        "huey.classic.serial" => ("bold 50px sans-serif", "72-21509", 128.0, 34.0),
        _ => return false,
    };
    c.set_font(font);
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.set_fill_style("#121310");
    c.fill_text(text, x, y);
    true
}

/// The classic decals' canvas sizes (`huey.classic.army` 256 x 40, `.serial` 256 x 64).
const CLASSIC_SIZES: [(u32, u32); 2] = [(256, 40), (256, 64)];

impl HueyClassic {
    /// The canvas textures the classic model's materials name, in creation order.
    pub fn canvas_names(&self) -> Vec<String> {
        CLASSIC_TEXTURES.iter().map(|s| s.to_string()).collect()
    }

    /// The named decal as the JS draws it (static: drawn once, kept for the process). `None` for another name.
    pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        let (w, h) = CLASSIC_SIZES[CLASSIC_TEXTURES.iter().position(|n| *n == name)?];
        let mut c = ngc_canvas::Ctx2d::with_measure(w, h, measure.clone());
        draw_classic_canvas(&mut c, name);
        Some(c.into_tape())
    }
}

/// `buildHueyClassic()`'s result.
pub struct HueyClassic {
    pub model: Model,
    pub parts: ClassicParts,
    psi: f64,
    tpsi: f64,
    g_yaw: f64,
    g_pitch: f64,
    sw_spin: ObjId,
    gun_pitch: ObjId,
    gun_body: ObjId,
    flash: ObjId,
    tr_spin: ObjId,
    tr_blades: [ObjId; 2],
    tr_stub: ObjId,
    beacons: [ObjId; 2],
    navs: Vec<(ObjId, String)>,
}

/// Static parts per material, merged at `flush` (`bucket()`).
#[derive(Default)]
struct Bucket(Vec<(String, Vec<BufferGeometry>)>);

impl Bucket {
    fn add(&mut self, geo: BufferGeometry, mat: &str) {
        if let Some(e) = self.0.iter_mut().find(|e| e.0 == mat) {
            e.1.push(geo);
        } else {
            self.0.push((mat.to_string(), vec![geo]));
        }
    }
    fn flush(&mut self, model: &mut Model, parent: ObjId, name: &str) {
        for (mk, mut gs) in std::mem::take(&mut self.0) {
            model.add_mesh(parent, name, kit_merge(&mut gs), &mk);
        }
    }
}

fn set_rot(model: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = model.graph[o].rotation();
    f(&mut e);
    model.graph[o].set_rotation(e);
}

fn group(model: &mut Model, parent: ObjId, name: &str, x: f64, y: f64, z: f64) -> ObjId {
    let o = model.add_group(parent, name);
    model.graph[o].position = Vector3::new(x, y, z);
    o
}

/// `buildHueyClassic()`.
pub fn build_huey_classic() -> HueyClassic {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "huey".to_string();
    let add = |md: &mut Model, key: &str, mut mat: Material| {
        mat.key = key.to_string();
        md.add_material(mat)
    };
    let shin = |s: f64| Opts { shininess: Some(s), ..Opts::default() };
    let olive = add(&mut md, "olive", mk(0x4b5320, &rk_detail()));
    let olive2 = add(&mut md, "olive2", mk(0x434a1d, &rk_detail()));
    let frame = add(&mut md, "frame", mk(0x30351c, &Opts::default()));
    let black = add(&mut md, "black", mk(0x141512, &Opts { rk: Rk::Role("dark"), ..shin(6.0) }));
    let dark = add(&mut md, "dark", mk(0x23261e, &Opts::default()));
    let metal = add(&mut md, "metal", mk(0x45484a, &shin(50.0)));
    let blade_m = add(&mut md, "blade", mk(0x272927, &Opts { rk: Rk::Role("paint"), ..shin(25.0) }));
    let tip_m = add(&mut md, "tip", mk(0xe2bb1a, &Opts::default()));
    let red_m = add(&mut md, "red", mk(0xb81c16, &Opts::default()));
    let white_m = add(&mut md, "white", mk(0xe8e8e2, &Opts::default()));
    let screen = add(&mut md, "screen", mk(0x1b1d19, &Opts { rk: Rk::Role("fabric"), ..shin(4.0) }));
    let inner = add(&mut md, "inner", mk(0x353b2c, &Opts { side: Some(Side::Back), ..Opts::default() }));
    let floor = add(&mut md, "floor", mk(0x2a2d25, &Opts { rk: Rk::Role("rubber"), ..Opts::default() }));
    let glass_m =
        add(&mut md, "glass", gm::glass(&GlassOpts { color: 0x8fb5a2, opacity: 0.28, ..GlassOpts::default() }));
    let roof_glass =
        add(&mut md, "roofGlass", gm::glass(&GlassOpts { color: 0x2f7a46, opacity: 0.6, ..GlassOpts::default() }));
    let door_glass = add(&mut md, "doorGlass", mk(0x1c2a22, &Opts { rk: Rk::Role("lamp"), ..shin(90.0) }));
    let suit = add(&mut md, "suit", mk(0x5a6247, &Opts { rk: Rk::Role("fabric"), ..Opts::default() }));
    let _ = Detail::default();
    let mut body = Bucket::default();
    let mut front = Bucket::default();
    let shell_g = group(&mut md, g, "shell", 0.0, 0.0, 0.0);
    let mut crew = Vec::new();

    // ---- fuselage skin: front (nose + cockpit) and rear (cabin, tail cone, boom) lofts
    let fus = fus_table();
    let fz_v: Vec<f64> = fus.iter().map(|f| f[0]).collect();
    let fz: &[f64] = &fz_v;
    let fi = |z: f64| fz.iter().position(|&v| v == z).expect("station");
    let rings: Vec<Vec<[f64; 3]>> = fus.iter().map(|f| full(&rr(f[0], f[1], f[2], f[3], f[4], f[5], &LV))).collect();
    let fmats = [olive.as_str(), glass_m.as_str(), roof_glass.as_str(), black.as_str()];
    let i_d = fi(-0.95);
    let skin = |a: usize| move |r: usize, k: usize| skin_mat(fz[a + r], fz[a + r + 1], qh(k));
    let nose = loft(&rings[..i_d + 1], skin(0), 0, -1);
    md.add_mesh_multi(shell_g, "noseSkin", nose, &fmats);
    let fuselage = loft(&rings[i_d..], skin(i_d), -1, 0);
    md.add_mesh_multi(g, "fuselage", fuselage, &fmats);
    let lining = |a: usize| {
        move |r: usize, k: usize| {
            let mi = skin_mat(fz[a + r], fz[a + r + 1], qh(k));
            if mi == 0 || mi == 3 { 0 } else { -1 }
        }
    };
    let (i0, i_r) = (fi(-3.5), fi(2.3));
    md.add_mesh(shell_g, "cockpitLining", loft(&rings[i0..i_d + 1], lining(i0), -1, -1), &inner);
    md.add_mesh(g, "cabinLining", loft(&rings[i_d..i_r + 1], lining(i_d), -1, -1), &inner);
    {
        let h = rr(2.3, CAB[0], CAB[1], CAB[2], CAB[3], CAB[4], &LV);
        let mut pts: Vec<Vector2> = h.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        pts.extend(h[..h.len() - 1].iter().rev().map(|p| Vector2::new(-p[0], p[1])));
        let mut sg = shape_geometry(&Shape::from_points(&pts), 12);
        sg.rotate_y(PI);
        body.add(tr(sg, 0.0, 0.0, 2.3), &floor);
        body.add(box_g(2.36, 0.05, 3.25, 0.0, -1.075, 0.675), &floor);
        front.add(box_g(2.3, 0.05, 1.95, 0.0, -1.075, -1.925), &floor);
        body.add(box_g(2.2, 0.08, 0.42, 0.0, -0.62, 2.05), &suit);
        body.add(box_g(2.2, 0.55, 0.06, 0.0, -0.32, 2.25), &suit);
        for x in [-1.0, 1.0] {
            body.add(rod_g([x, -1.05, 1.95], [x, -0.62, 1.95], 0.04, 5.0), &metal);
        }
    }
    // frames: windscreen bows + centre post, roof window bows, door posts and sills, chin window posts
    let at = |z: f64| &rings[fi(z)];
    let along = |zs: &[f64], k: usize| zs.iter().map(|&z| at(z)[k]).collect::<Vec<_>>();
    let ws = [-3.66, -3.5, -3.25, -2.95, -2.65, -2.35];
    let gh = [-2.35, -2.0, -1.6];
    let pd = [-2.35, -2.0, -1.6, -1.05];
    let cd = [-0.95, 0.0, 0.95];
    let ft = |b: &mut Bucket, pts: &[[f64; 3]], r: f64| {
        let seg = m::max(2.0, ((pts.len() - 1) * 3) as f64) as usize;
        b.add(tube_g(pts, r, seg, 4), &frame);
    };
    {
        let mut v = ws.to_vec();
        v.extend([-2.0, -1.6, -1.05]);
        ft(&mut front, &along(&v, 0), 0.035);
        let cat = |z: f64, a: usize, b: usize, c: usize| {
            let r = at(z);
            let mut v = r[a..].to_vec();
            v.extend_from_slice(&r[b..c]);
            v
        };
        ft(&mut front, &cat(-3.66, 20, 1, 7), 0.028);
        ft(&mut front, &cat(-2.35, 20, 1, 7), 0.035);
        ft(&mut front, &cat(-1.6, 23, 1, 4), 0.028);
        for k in [6, 20] {
            ft(&mut front, &along(&ws, k), 0.028);
        }
        for k in [3, 23] {
            ft(&mut front, &along(&gh, k), 0.028);
        }
        for s in [0, 1] {
            let kk = |k: usize| if s == 1 { 26 - k } else { k };
            ft(&mut front, &along(&pd, kk(4)), 0.028);
            ft(&mut front, &along(&pd, kk(6)), 0.028);
            ft(&mut front, &along(&[-2.35, -2.0, -1.6], kk(7)), 0.028);
            ft(&mut front, &along(&[-2.35, -2.0, -1.6], kk(8)), 0.028);
            ft(&mut front, &[at(-1.6)[kk(7)], at(-1.6)[kk(8)]], 0.02);
            let row = |z: f64| [4, 5, 6, 7, 8, 9].iter().map(|&k| at(z)[kk(k)]).collect::<Vec<_>>();
            ft(&mut front, &row(-1.05), 0.028);
            ft(&mut body, &row(-0.95), 0.035);
            ft(&mut body, &row(0.95), 0.035);
            ft(&mut body, &along(&cd, kk(4)), 0.03);
            ft(&mut body, &along(&cd, kk(9)), 0.035);
        }
        ft(&mut front, &along(&[-3.66, -3.5, -3.25, -2.95], 13), 0.03);
        ft(&mut front, &at(-2.95)[9..18], 0.028);
    }
    // nose: landing light, wire cutters, pitot
    let lens_m = add(&mut md, "lens", basic(0x3a3a34));
    let lens = md.add_mesh(g, "landingLight", circle_geometry(0.11, 10.0, 0.0, TAU), &lens_m);
    md.graph[lens].position = Vector3::new(0.0, -1.15, -2.75);
    md.graph.look_at(lens, Vector3::new(0.0, -2.0, -3.4));
    {
        let mut c = cyl_z(0.13, 0.13, 0.08, 10.0, false);
        let (p, q) = (md.graph[lens].position, md.graph[lens].quaternion());
        c.apply_matrix4(&Matrix4::compose(p, q, Vector3::new(1.0, 1.0, 1.0)));
        body.add(tr(c, 0.0, 0.02, 0.02), &dark);
    }
    let beam_m = add(&mut md, "beam", basic_fx(0xfff2c0, 0.1, true));
    let beam = {
        let mut c = cylinder_geometry_with(CylinderParams {
            radius_top: 1.3,
            radius_bottom: 0.1,
            height: 7.0,
            radial_segments: 12.0,
            height_segments: 1.0,
            open_ended: true,
            ..CylinderParams::default()
        });
        c.translate(0.0, 3.55, 0.0);
        c.rotate_x(-PI / 2.0);
        md.add_mesh(lens, "landingBeam", c, &beam_m)
    };
    set_rot(&mut md, beam, |e| e.y = PI);
    front.add(rod_g([0.0, 0.44, -2.15], [0.0, 0.66, -2.42], 0.03, 0.0), &metal);
    let defl: Vec<[f64; 3]> =
        [-3.5, -3.25, -2.95, -2.65, -2.35].iter().map(|&z| [0.0, at(z)[0][1] + 0.03, z]).collect();
    front.add(tube_g(&defl, 0.016, 10, 4), &metal);
    body.add(rod_g([0.3, 0.44, -1.95], [0.3, 0.56, -2.05], 0.025, 0.0), &metal);
    body.add(rod_g([0.3, 0.56, -2.0], [0.3, 0.56, -2.45], 0.016, 4.0), &metal);
    front.add(rod_g([0.0, -1.12, -3.0], [0.0, -1.32, -3.25], 0.05, 0.0), &metal);
    // crew in the cockpit (places), seats, panel
    for s in [-1.0, 1.0] {
        let p = md.add_group(shell_g, "pilot");
        md.graph[p].position = Vector3::new(s * 0.5, -0.62, -1.6);
        set_rot(&mut md, p, |e| e.y = PI);
        crew.push(CrewSlot {
            obj: p,
            role: "heloPilot",
            pose: "seated",
            arms: "controls",
            seed: if s > 0.0 { 3 } else { 1 },
        });
        front.add(box_g(0.5, 0.06, 0.5, s * 0.5, -0.66, -1.62), &dark);
        front.add(box_g(0.5, 0.75, 0.08, s * 0.5, -0.25, -1.33), &dark);
        front.add(rod_g([s * 0.5, -1.05, -2.0], [s * 0.5, -0.45, -1.95], 0.035, 5.0), &black);
    }
    front.add(box_g(1.9, 0.5, 0.1, 0.0, -0.32, -2.5), &black);
    front.add(box_g(2.0, 0.05, 0.36, 0.0, -0.06, -2.42), &black);
    front.add(box_g(0.36, 0.45, 0.8, 0.0, -0.85, -2.05), &dark);
    // sliding cargo doors (slid back), rails, steps
    for s in [-1.0, 1.0] {
        body.add(box_g(0.035, 1.16, 1.9, s * 1.235, -0.44, 1.9), &olive);
        for z in [1.45, 2.3] {
            body.add(box_g(0.02, 0.42, 0.62, s * 1.255, 0.0, z), &door_glass);
        }
        body.add(box_g(0.05, 0.05, 3.9, s * 1.23, 0.2, 0.98), &frame);
        body.add(box_g(0.05, 0.05, 3.9, s * 1.23, -1.05, 0.98), &frame);
        body.add(box_g(0.025, 0.14, 0.05, s * 1.258, -0.45, 1.0), &dark);
    }
    // doghouse, intake screens, exhaust
    let dh: [[f64; 4]; 11] = [
        [-1.2, 0.42, 0.30, 0.1],
        [-1.1, 0.62, 0.50, 0.3],
        [-0.95, 0.86, 0.62, 0.38],
        [-0.7, 1.06, 0.70, 0.40],
        [-0.35, 1.18, 0.74, 0.38],
        [0.3, 1.24, 0.75, 0.36],
        [0.95, 1.24, 0.75, 0.36],
        [1.6, 1.23, 0.72, 0.34],
        [2.2, 1.18, 0.64, 0.32],
        [2.6, 1.08, 0.50, 0.28],
        [2.8, 0.95, 0.36, 0.24],
    ];
    {
        let rings: Vec<Vec<[f64; 3]>> =
            dh.iter().map(|&[z, t, w, r]| full(&rr(z, t, 0.40, w, r, 0.0, &[0.85, 0.7, 0.55]))).collect();
        let geo = loft(
            &rings,
            |r, k| if dh[r][0] >= 0.3 && dh[r + 1][0] <= 0.95 && qh(k) >= 5 && qh(k) <= 7 { 1 } else { 0 },
            -1,
            0,
        );
        md.add_mesh_multi(g, "doghouse", geo, &[&olive2, &screen]);
    }
    for s in [-1.0, 1.0] {
        body.add(box_g(0.02, 0.32, 0.66, s * 0.752, 0.7, 0.62), &frame);
    }
    let ex_g = group(&mut md, g, "exhaust", 0.0, 0.88, 2.6);
    set_rot(&mut md, ex_g, |e| e.x = -0.22);
    let pipe_m = add(&mut md, "pipe", mk(0x3a3632, &Opts { side: Some(Side::Double), ..shin(40.0) }));
    md.add_mesh(ex_g, "tailpipe", tr(cyl_z(0.25, 0.22, 0.5, 12.0, true), 0.0, 0.0, 0.2), &pipe_m);
    let heat_m = add(&mut md, "heat", basic(0x000000));
    let heat = md.add_mesh(ex_g, "exhaustGlow", circle_geometry(0.2, 12.0, 0.0, TAU), &heat_m);
    md.graph[heat].position.z = 0.25;
    body.add(rod_g([0.0, 0.55, 2.8], [0.0, 0.66, 7.6], 0.2, 0.0), &olive2);
    body.add(rod_g([0.0, 1.15, 1.6], [0.0, 1.75, 2.3], 0.02, 4.0), &black);
    body.add(rod_g([0.0, -1.15, 0.6], [0.0, -1.45, 0.9], 0.02, 4.0), &black);
    body.add(box_g(0.03, 0.25, 0.3, 0.0, -1.25, -0.6), &dark);
    for s in [-1.0, 1.0] {
        body.add(rod_g([s * 0.25, 0.6, 5.4], [s * 0.25, 0.6, 6.4], 0.02, 4.0), &black);
        body.add(rod_g([s * 0.25, 0.53, 5.4], [s * 0.25, 0.6, 5.4], 0.02, 4.0), &black);
        body.add(rod_g([s * 0.25, 0.55, 6.4], [s * 0.25, 0.6, 6.4], 0.02, 4.0), &black);
    }
    for s in [-1.0, 1.0] {
        for (p, n) in [([s * 0.88, -0.56, -3.44], [s * 0.7, 0.0, -0.7]), ([s * 0.15, 0.42, 8.96], [s * 0.6, 0.0, 0.8])]
        {
            let pv = Vector3::from_array(&p, 0);
            let nv = Vector3::from_array(&n, 0);
            let a = pv;
            let b = pv.add_scaled_vector(nv, 0.045);
            body.add(rod_gv(a, b, 0.11, 10.0), &dark);
            body.add(rod_gv(b, pv.add_scaled_vector(nv, 0.05), 0.08, 10.0), &black);
        }
    }
    // tail: fin, gearbox fairings, tail skid, elevator, markings
    let sp = |a: f64, b: f64, t: f64| SlabPt { a, b, thick: t, below: None };
    let fin = [
        sp(7.55, 0.55, 0.24),
        sp(8.85, 2.68, 0.13),
        sp(9.05, 2.76, 0.1),
        sp(9.5, 2.74, 0.08),
        sp(9.45, 2.3, 0.09),
        sp(9.35, 1.0, 0.11),
        sp(9.25, 0.3, 0.13),
        sp(9.05, 0.06, 0.15),
        sp(8.45, 0.18, 0.2),
    ];
    body.add(slab(&fin, |a, b, w| [w, b, a]), &olive);
    body.add(box_g(0.3, 0.2, 0.5, 0.0, 0.7, 7.7), &olive2);
    {
        let mut s1 = sphere_geometry(0.17, 8.0, 5.0);
        s1.scale(1.0, 0.75, 1.6);
        body.add(tr(s1, 0.0, 0.72, 7.5), &olive2);
        body.add(tr(cyl_x(0.13, 0.3, 10.0), -0.17, 2.03, 8.7), &olive2);
        let mut s2 = sphere_geometry(0.15, 8.0, 5.0);
        s2.scale(0.8, 1.0, 1.3);
        body.add(tr(s2, 0.05, 2.03, 8.75), &olive2);
    }
    body.add(rod_g([0.0, 0.2, 7.85], [0.0, -0.45, 8.45], 0.05, 5.0), &metal);
    body.add(rod_g([0.0, 0.12, 8.75], [0.0, -0.45, 8.45], 0.05, 5.0), &metal);
    body.add(tr(sphere_geometry(0.04, 5.0, 3.0), 0.0, -0.46, 8.46), &metal);
    let elev_g = group(&mut md, g, "elevator", 0.0, 0.19, 5.74);
    {
        let el = [
            sp(-1.34, -0.18, 0.05),
            sp(-1.22, -0.29, 0.07),
            sp(0.0, -0.32, 0.1),
            sp(1.22, -0.29, 0.07),
            sp(1.34, -0.18, 0.05),
            sp(1.34, 0.22, 0.03),
            sp(1.22, 0.3, 0.025),
            sp(-1.22, 0.3, 0.025),
            sp(-1.34, 0.22, 0.03),
        ];
        md.add_mesh(elev_g, "elevatorSkin", slab(&el, |a, b, w| [a, w, b]), &olive2);
    }
    for s in [-1.0, 1.0] {
        let k = add(&mut md, &format!("army{s}"), gm::decal(Some(CLASSIC_TEXTURES[0]), &Opts::default()));
        let d = md.add_mesh(g, "usArmy", plane_geometry(1.08, 0.18, 1.0, 1.0), &k);
        md.graph[d].position = Vector3::new(s * 0.462, 0.13, 4.86);
        set_rot(&mut md, d, |e| e.y = s * (PI / 2.0 - 0.085));
        let k = add(&mut md, &format!("serial{s}"), gm::decal(Some(CLASSIC_TEXTURES[1]), &Opts::default()));
        let n = md.add_mesh(g, "tailNumber", plane_geometry(0.86, 0.21, 1.0, 1.0), &k);
        md.graph[n].position = Vector3::new(s * 0.08, 1.3, 8.8);
        set_rot(&mut md, n, |e| e.y = s * PI / 2.0);
    }
    // skids
    for s in [-1.0, 1.0] {
        let pts = [
            [s * 1.3, -1.36, -2.62],
            [s * 1.3, -1.52, -2.52],
            [s * 1.3, -1.7, -2.28],
            [s * 1.3, -1.79, -1.95],
            [s * 1.3, -1.79, 0.0],
            [s * 1.3, -1.79, 2.45],
            [s * 1.3, -1.76, 2.62],
        ];
        body.add(tube_g(&pts, 0.05, 26, 6), &olive);
        body.add(tr(sphere_geometry(0.05, 6.0, 3.0), s * 1.3, -1.76, 2.62), &olive);
        body.add(box_g(0.1, 0.02, 4.3, s * 1.3, -1.835, 0.2), &dark);
        body.add(box_g(0.32, 0.03, 0.18, s * 1.28, -1.42, -1.0), &dark);
    }
    for z in [-1.0, 1.2] {
        let pts = [
            [-1.3, -1.79, z],
            [-1.29, -1.6, z],
            [-1.22, -1.33, z],
            [-1.02, -1.19, z],
            [-0.6, -1.13, z],
            [0.6, -1.13, z],
            [1.02, -1.19, z],
            [1.22, -1.33, z],
            [1.29, -1.6, z],
            [1.3, -1.79, z],
        ];
        body.add(tube_g(&pts, 0.055, 24, 6), &olive);
    }
    // weapons: XM-156 mounts with M158 7-tube pods
    let mut hex = vec![[0.0, 0.0]];
    for i in 0..6 {
        let a = i as f64 * PI / 3.0 + PI / 6.0;
        hex.push([0.135 * m::cos(a), 0.135 * m::sin(a)]);
    }
    let mut nose_g = cone_geometry(0.05, 0.12, 6.0);
    nose_g.rotate_x(-PI / 2.0);
    let nose_m = add(&mut md, "rnose", mk(0x8c8a62, &Opts::default()));
    let mut pods = Vec::new();
    for [px, py, pz] in HUEY.pods {
        let s = m::sign(px);
        let z0 = pz - 0.76;
        body.add(tr(cyl_z(0.2, 0.2, 1.42, 12.0, false), px, py, pz - 0.05), &olive2);
        body.add(tr(cyl_z(0.2, 0.1, 0.16, 12.0, false), px, py, pz + 0.74), &olive2);
        for &[hx, hy] in &hex {
            let mut c = circle_geometry(0.052, 8.0, 0.0, TAU);
            c.rotate_y(PI);
            body.add(tr(c, px + hx, py + hy, z0 - 0.002), &black);
        }
        for z in [z0 + 0.05, pz + 0.62] {
            body.add(tr(cyl_z(0.21, 0.21, 0.07, 12.0, false), px, py, z), &dark);
        }
        body.add(box_g(0.1, 0.12, 0.6, px, py + 0.25, pz), &dark);
        body.add(box_g(px.abs() - 1.1, 0.09, 0.16, s * (1.1 + px.abs()) / 2.0, py + 0.33, pz), &olive);
        body.add(rod_g([s * 1.2, -0.9, pz], [s * 1.47, py + 0.3, pz], 0.06, 6.0), &olive);
        body.add(rod_g([s * 1.2, -0.85, pz + 0.5], [s * 1.47, py + 0.3, pz], 0.05, 6.0), &olive);
        let mut noses = [ObjId(0); 7];
        for (k, &[hx, hy]) in hex.iter().enumerate() {
            let o = md.add_mesh(g, "rocket", nose_g.clone(), &nose_m);
            md.graph[o].position = Vector3::new(px + hx, py + hy, z0 + 0.03);
            noses[k] = o;
        }
        pods.push(noses);
    }
    // door gun: post, pintle arm, M60 on a yaw / pitch mount, the gunner
    let [gx, gy, gz] = HUEY.gun;
    body.add(rod_g([gx + 0.08, -1.05, gz], [gx + 0.08, 0.42, gz], 0.05, 6.0), &metal);
    body.add(rod_g([gx + 0.08, gy - 0.06, gz], [gx, gy - 0.06, gz], 0.04, 5.0), &metal);
    let gun_yaw = group(&mut md, g, "doorGun", gx, gy, gz);
    let gun_pitch = group(&mut md, gun_yaw, "gunPitch", 0.0, 0.0, 0.0);
    let gun_body = group(&mut md, gun_pitch, "m60", 0.0, 0.0, 0.0);
    let m60 = |gb: &mut Bucket| {
        gb.add(box_g(0.07, 0.11, 0.42, 0.0, 0.02, 0.0), &black);
        gb.add(box_g(0.05, 0.1, 0.25, 0.0, 0.0, 0.33), &black);
        gb.add(tr(cyl_z(0.017, 0.017, 0.56, 6.0, false), 0.0, 0.03, -0.48), &black);
        gb.add(box_g(0.03, 0.03, 0.3, 0.0, -0.01, -0.36), &black);
        gb.add(tr(cyl_z(0.026, 0.026, 0.08, 6.0, false), 0.0, 0.03, -0.8), &black);
        gb.add(box_g(0.06, 0.05, 0.18, 0.0, -0.02, -0.28), &black);
        gb.add(box_g(0.03, 0.1, 0.04, 0.0, -0.08, 0.1), &black);
        gb.add(box_g(0.1, 0.17, 0.24, 0.1, -0.1, -0.02), &olive2);
        gb.add(box_g(0.06, 0.02, 0.1, 0.05, 0.0, -0.02), &metal);
        gb.add(box_g(0.05, 0.06, 0.06, 0.0, -0.06, 0.0), &metal);
    };
    {
        let mut gb = Bucket::default();
        m60(&mut gb);
        gb.flush(&mut md, gun_body, "m60Parts");
    }
    let flash_m = add(&mut md, "flash", basic_fx(0xffc860, 0.9, true));
    let flash = {
        let mut p1 = plane_geometry(0.22, 0.5, 1.0, 1.0);
        p1.rotate_x(PI / 2.0);
        let mut p2 = plane_geometry(0.22, 0.5, 1.0, 1.0);
        p2.rotate_x(PI / 2.0);
        p2.rotate_z(PI / 2.0);
        let geo = tr(kit_merge(&mut [p1, p2]), 0.0, 0.03, -1.05);
        md.add_mesh(gun_body, "muzzleFlash", geo, &flash_m)
    };
    let gunner_g = group(&mut md, g, "gunner", gx + 0.5, -0.74, gz + 0.04);
    body.add(box_g(0.42, 0.06, 0.42, gx + 0.52, -0.77, gz + 0.06), &dark);
    body.add(rod_g([gx + 0.52, -1.05, gz + 0.06], [gx + 0.52, -0.77, gz + 0.06], 0.05, 5.0), &metal);
    {
        let p = md.add_group(gunner_g, "gunnerBody");
        set_rot(&mut md, p, |e| e.y = PI);
        crew.push(CrewSlot { obj: p, role: "heloPilot", pose: "seated", arms: "controls", seed: 4 });
    }
    {
        body.add(rod_g([-gx - 0.08, -1.05, gz], [-gx - 0.08, 0.42, gz], 0.05, 6.0), &metal);
        body.add(rod_g([-gx - 0.08, gy - 0.06, gz], [-gx, gy - 0.06, gz], 0.04, 5.0), &metal);
        let yaw_r = group(&mut md, g, "doorGunR", -gx, gy, gz);
        set_rot(&mut md, yaw_r, |e| e.y = -PI / 2.0);
        let p_r = group(&mut md, yaw_r, "gunPitchR", 0.0, 0.0, 0.0);
        set_rot(&mut md, p_r, |e| e.x = -0.35);
        let mut gb = Bucket::default();
        m60(&mut gb);
        gb.flush(&mut md, p_r, "m60RParts");
        let chief = group(&mut md, g, "crewChief", -gx - 0.5, -0.74, gz + 0.04);
        set_rot(&mut md, chief, |e| e.y = -PI / 2.0);
        body.add(box_g(0.42, 0.06, 0.42, -gx - 0.52, -0.77, gz + 0.06), &dark);
        body.add(rod_g([-gx - 0.52, -1.05, gz + 0.06], [-gx - 0.52, -0.77, gz + 0.06], 0.05, 5.0), &metal);
        let p = md.add_group(chief, "crewChiefBody");
        set_rot(&mut md, p, |e| e.y = PI);
        crew.push(CrewSlot { obj: p, role: "heloPilot", pose: "seated", arms: "controls", seed: 2 });
    }
    // main rotor: tilted mast -> swashplate -> hub -> teetering blades + stabilizer bar
    let mast = group(&mut md, g, "mast", HUEY.hub[0], HUEY.hub[1], HUEY.hub[2]);
    set_rot(&mut md, mast, |e| e.x = -HUEY.mast_tilt);
    {
        let mut mb = Bucket::default();
        mb.add(tr(cylinder_geometry(0.085, 0.095, 0.95, 10.0), 0.0, -0.4, 0.0), &metal);
        mb.add(tr(cylinder_geometry(0.16, 0.2, 0.18, 10.0), 0.0, -0.78, 0.0), &olive2);
        mb.add(tr(cylinder_geometry(0.07, 0.08, 0.2, 8.0), 0.0, 0.14, 0.0), &metal);
        mb.flush(&mut md, mast, "mastTube");
    }
    let swash = group(&mut md, mast, "swashplate", 0.0, -0.55, 0.0);
    let sw_spin = group(&mut md, swash, "swashSpin", 0.0, 0.0, 0.0);
    md.add_mesh(swash, "swashLower", cylinder_geometry(0.26, 0.26, 0.06, 12.0), &metal);
    {
        let mut sb = Bucket::default();
        sb.add(tr(cylinder_geometry(0.24, 0.24, 0.05, 12.0), 0.0, 0.055, 0.0), &dark);
        for s in [-1.0, 1.0] {
            sb.add(rod_g([s * 0.22, 0.06, s * 0.1], [s * 0.42, 0.52, s * 0.12], 0.035, 5.0), &metal);
        }
        sb.flush(&mut md, sw_spin, "swashUpper");
    }
    let spin = group(&mut md, mast, "rotorHub", 0.0, 0.0, 0.0);
    let teeter = group(&mut md, spin, "teeter", 0.0, 0.0, 0.0);
    {
        let mut hb = Bucket::default();
        hb.add(box_g(0.75, 0.14, 0.26, 0.0, 0.0, 0.0), &metal);
        hb.add(cyl_x(0.11, 0.18, 10.0), &dark);
        for s in [-1.0, 1.0] {
            hb.add(tr(cyl_x(0.085, 0.5, 8.0), s * 0.62, 0.0, 0.02), &metal);
            hb.add(box_g(0.06, 0.05, 0.18, s * 0.45, -0.02, s * 0.14), &metal);
        }
        hb.flush(&mut md, teeter, "yoke");
    }
    let blade_body =
        slab(&[sp(0.8, -0.13, 0.07), sp(6.98, -0.13, 0.06), sp(6.98, 0.4, 0.015), sp(0.8, 0.4, 0.015)], |a, b, w| {
            [a, w, b]
        });
    let blade_tip =
        slab(&[sp(6.98, -0.13, 0.06), sp(7.32, -0.13, 0.05), sp(7.32, 0.4, 0.012), sp(6.98, 0.4, 0.015)], |a, b, w| {
            [a, w, b]
        });
    let blade_root = kit_merge(&mut [box_g(0.5, 0.09, 0.42, 0.95, 0.0, 0.1)]);
    let mut blades = Vec::new();
    for k in 0..2 {
        let arm = group(&mut md, teeter, &format!("bladeArm{k}"), 0.0, 0.0, 0.0);
        set_rot(&mut md, arm, |e| e.y = k as f64 * PI);
        let flap = group(&mut md, arm, &format!("flap{k}"), 0.0, 0.0, 0.0);
        let pitch = group(&mut md, flap, &format!("pitch{k}"), 0.0, 0.0, 0.0);
        let body_o = md.add_mesh(pitch, "blade", blade_body.clone(), &blade_m);
        let tip = md.add_mesh(pitch, "bladeTip", blade_tip.clone(), &tip_m);
        md.add_mesh(pitch, "bladeRoot", blade_root.clone(), &dark);
        blades.push(BladeParts { flap, pitch, body: body_o, tip });
    }
    let stab = group(&mut md, spin, "stabBar", 0.0, 0.3, 0.0);
    {
        let mut sb = Bucket::default();
        sb.add(rod_g([0.0, 0.0, -1.3], [0.0, 0.0, 1.3], 0.04, 6.0), &metal);
        for s in [-1.0, 1.0] {
            let mut c = tr(cyl_z(0.035, 0.06, 0.42, 8.0, false), 0.0, 0.0, s * 1.1);
            c.scale(1.0, 1.0, 1.0);
            sb.add(c, &black);
            sb.add(tr(sphere_geometry(0.06, 8.0, 4.0), 0.0, 0.0, s * 1.31), &black);
        }
        sb.add(box_g(0.1, 0.12, 0.2, 0.0, 0.0, 0.0), &metal);
        sb.flush(&mut md, stab, "stabBarParts");
    }
    {
        let mut pb = Bucket::default();
        pb.add(box_g(0.06, 0.3, 0.06, 0.0, 0.15, 0.0), &metal);
        for s in [-1.0, 1.0] {
            pb.add(rod_g([0.0, 0.02, s * 0.12], [0.0, 0.26, s * 0.5], 0.03, 4.0), &metal);
        }
        pb.flush(&mut md, spin, "stabMount");
    }
    let disc_g = group(&mut md, mast, "rotorDisc", 0.0, 0.0, 0.0);
    let ring_geo = |r0: f64, r1: f64, n: usize| {
        let mut pos = Vec::new();
        for i in 0..n {
            let a0 = i as f64 / n as f64 * PI * 2.0;
            let a1 = (i + 1) as f64 / n as f64 * PI * 2.0;
            let p = |r: f64, a: f64| [r * m::cos(a), r, r * m::sin(a)];
            for q in [p(r0, a0), p(r1, a1), p(r1, a0), p(r0, a0), p(r0, a1), p(r1, a1)] {
                pos.extend_from_slice(&q);
            }
        }
        geom(&pos, &[])
    };
    let disc_m = add(&mut md, "disc", basic_fx(0x1a1c1a, 0.0, false));
    let tip_ring_m = add(&mut md, "discTips", basic_fx(0xd8b020, 0.0, false));
    let disc = md.add_mesh(disc_g, "disc", ring_geo(0.9, 6.98, 48), &disc_m);
    let tip_ring = md.add_mesh(disc_g, "discTips", ring_geo(6.98, 7.32, 48), &tip_ring_m);
    md.scene.meshes.get_mut(&disc).unwrap().render_order = 2.0;
    md.scene.meshes.get_mut(&tip_ring).unwrap().render_order = 2.0;
    // tail rotor (left side of the fin)
    let tr_g = group(&mut md, g, "tailRotor", HUEY.tr_hub[0], HUEY.tr_hub[1], HUEY.tr_hub[2]);
    let tr_spin = group(&mut md, tr_g, "trSpin", 0.0, 0.0, 0.0);
    {
        let mut tb = Bucket::default();
        tb.add(cyl_x(0.06, 0.2, 8.0), &metal);
        tb.add(box_g(0.08, 0.36, 0.12, 0.0, 0.0, 0.0), &metal);
        tb.flush(&mut md, tr_spin, "trHub");
    }
    let mut tr_blades = Vec::new();
    for k in 0..2 {
        let arm = group(&mut md, tr_spin, &format!("trArm{k}"), 0.0, 0.0, 0.0);
        set_rot(&mut md, arm, |e| e.x = k as f64 * PI);
        let p = group(&mut md, arm, &format!("trPitch{k}"), 0.0, 0.0, 0.0);
        let r = HUEY.tr_r;
        for (r0, r1, mt, n) in [
            (0.1, r - 0.36, &blade_m, "trBlade"),
            (r - 0.36, r - 0.2, &white_m, "trWhite"),
            (r - 0.2, r, &red_m, "trRed"),
        ] {
            md.add_mesh(p, n, box_g(0.03, r1 - r0, 0.21, 0.0, (r0 + r1) / 2.0, 0.03), mt);
        }
        tr_blades.push(p);
    }
    let tr_disc_m = add(&mut md, "trDisc", basic_fx(0x2a2a2a, 0.0, false));
    let mut rg = ring_geometry(0.15, HUEY.tr_r, 24.0, 1.0, 0.0, TAU);
    rg.rotate_y(PI / 2.0);
    let tr_disc = md.add_mesh(tr_g, "trDisc", rg, &tr_disc_m);
    md.graph[tr_disc].position.x = -0.02;
    let stub = {
        let a = tr(cyl_x(0.05, 0.16, 6.0), -0.05, 0.0, 0.0);
        let mut b = box_g(0.05, 0.3, 0.1, -0.1, 0.08, 0.0);
        b.rotate_x(0.5);
        kit_merge(&mut [a, b])
    };
    let tr_stub = md.add_mesh(g, "trStub", stub, &dark);
    md.graph[tr_stub].position = md.graph[tr_g].position;
    md.graph[tr_stub].visible = false;
    // lights
    add(&mut md, "beaconOn", basic(0xff2414));
    let beacon_off = add(&mut md, "beaconOff", mk(0x5a120e, &Opts::default()));
    let nav_r = add(&mut md, "navR", basic(0xff2a1a));
    let nav_g = add(&mut md, "navG", basic(0x2aff5a));
    let nav_off = add(&mut md, "navOff", mk(0x333333, &Opts::default()));
    let mut beacons = Vec::new();
    for p in [[0.0, 1.27, 1.9], [0.0, -1.2, 1.6]] {
        let hh = md.add_mesh(g, "beacon", sphere_geometry(0.075, 8.0, 4.0), &beacon_off);
        md.graph[hh].position = Vector3::from_array(&p, 0);
        beacons.push(hh);
    }
    let nav_w = add(&mut md, "navW", basic(0xffffff));
    let mut navs = Vec::new();
    for (p, mm) in [
        ([-1.14, 0.45, -0.75], &nav_r),
        ([1.14, 0.45, -0.75], &nav_g),
        ([-1.21, -1.0, -1.5], &nav_r),
        ([1.21, -1.0, -1.5], &nav_g),
        ([0.0, 0.72, 9.42], &nav_w),
    ] {
        let o = md.add_mesh(g, "navLight", sphere_geometry(0.045, 6.0, 3.0), &nav_off);
        md.graph[o].position = Vector3::from_array(&p, 0);
        navs.push((o, mm.clone()));
    }
    body.flush(&mut md, g, "airframe");
    front.flush(&mut md, shell_g, "cockpitExterior");

    let parts = ClassicParts {
        mast,
        spin,
        teeter,
        stab,
        blades: [blades[0], blades[1]],
        disc: disc_g,
        swash,
        tail_rotor: tr_g,
        elevator: elev_g,
        gun: gun_yaw,
        gunner: gunner_g,
        pods: [pods[0], pods[1]],
        beam,
        shell: vec![shell_g],
        crew,
    };
    let mut hc = HueyClassic {
        model: md,
        parts,
        psi: 0.0,
        tpsi: 0.0,
        g_yaw: PI / 2.0,
        g_pitch: -0.2,
        sw_spin,
        gun_pitch,
        gun_body,
        flash,
        tr_spin,
        tr_blades: [tr_blades[0], tr_blades[1]],
        tr_stub,
        beacons: [beacons[0], beacons[1]],
        navs,
    };
    hc.animate(&HueyLook::default(), 0.0, 0.0, false);
    hc
}

impl HueyClassic {
    fn rot(&mut self, o: ObjId, f: impl FnOnce(&mut Euler)) {
        set_rot(&mut self.model, o, f);
    }

    fn mat(&mut self, key: &str) -> &mut Material {
        self.model.material_mut(key).expect("material")
    }

    /// `animate(S, dt, time, inside)` of the classic model.
    pub fn animate(&mut self, s0: &HueyLook, dt: f64, time: f64, inside: bool) {
        let or0 = |v: f64| if v.is_nan() { 0.0 } else { v };
        let p = self.parts.clone();
        let (nr, tx, ty, coll) = (or0(s0.nr), or0(s0.tx), or0(s0.ty), or0(s0.coll));
        self.psi = (self.psi + nr * HUEY.omega * dt) % (PI * 2.0);
        let psi = self.psi;
        self.rot(p.spin, |e| e.y = psi);
        self.rot(self.sw_spin, |e| e.y = psi);
        let (s, c) = (m::sin(psi), m::cos(psi));
        let kr = smoothstep(nr, 0.15, 0.75);
        let droop = -0.045;
        let cone = droop + (s0.cone.unwrap_or(0.05) - droop) * kr;
        self.rot(p.teeter, |e| e.z = -tx * s - ty * c);
        self.rot(p.stab, |e| e.x = -(tx * c - ty * s) * 0.85);
        let broken = s0.rotor_hp.unwrap_or(1.0) <= 0.0;
        let pitch = 0.03 + coll * 0.2;
        for b in p.blades {
            self.rot(b.flap, |e| e.z = cone);
            self.rot(b.pitch, |e| e.x = pitch);
            self.model.graph[b.body].scale.x = if broken { 0.32 } else { 1.0 };
            self.model.graph[b.tip].visible = !broken;
        }
        self.rot(p.swash, |e| {
            e.x = -tx * 0.9;
            e.y = 0.0;
            e.z = -ty * 0.9;
        });
        self.model.graph[p.swash].position.y = -0.58 + coll * 0.07;
        self.rot(p.disc, |e| {
            e.x = -tx;
            e.y = 0.0;
            e.z = -ty;
        });
        self.model.graph[p.disc].scale.y = cone;
        let dk = if broken { 0.0 } else { smoothstep(nr, 0.35, 0.9) };
        self.mat("disc").opacity = (if inside { 0.06 } else { 0.16 }) * dk;
        self.mat("discTips").opacity = (if inside { 0.07 } else { 0.16 }) * dk;
        self.model.graph[p.disc].visible = dk > 0.01;
        let lost = s0.tail_lost;
        self.model.graph[p.tail_rotor].visible = !lost;
        self.model.graph[self.tr_stub].visible = lost;
        self.tpsi = (self.tpsi + nr * HUEY.omega * HUEY.tr_gear * dt) % (PI * 2.0);
        let tpsi = self.tpsi;
        self.rot(self.tr_spin, |e| e.x = -tpsi);
        let ped = or0(s0.ped);
        for b in self.tr_blades {
            self.rot(b, |e| e.y = 0.08 - ped * 0.22);
        }
        self.mat("trDisc").opacity = 0.07 * smoothstep(nr, 0.3, 0.8);
        self.rot(p.elevator, |e| e.x = -clamp(tx * 1.5, -0.15, 0.15));
        let (mut y_t, mut p_t) = (PI / 2.0, -0.3);
        if let Some(aim) = s0.aim
            && aim.length_sq() > 0.5
        {
            let q_w = self.model.graph.get_world_quaternion(self.model.root);
            let va = aim.apply_quaternion(q_w.invert());
            if va.x < 0.1 {
                y_t = clamp(m::atan2(-va.x, -va.z), 0.35, PI - 0.25);
                p_t = clamp(m::asin(clamp(va.y, -1.0, 1.0)), -1.0, 0.55);
            }
        }
        let kg = 1.0 - m::exp(-12.0 * dt);
        self.g_yaw += (y_t - self.g_yaw) * kg;
        self.g_pitch += (p_t - self.g_pitch) * kg;
        let (gy, gp) = (self.g_yaw, self.g_pitch);
        self.rot(p.gun, |e| e.y = gy);
        self.rot(self.gun_pitch, |e| e.x = gp);
        self.rot(p.gunner, |e| e.y = PI / 2.0 + (gy - PI / 2.0) * 0.55);
        let fire = s0.firing;
        let fv = fire && ((time * 37.0) % 1.0) < 0.6;
        let flash = self.flash;
        self.model.graph[flash].visible = fv;
        if fv {
            self.rot(flash, |e| e.z = time * 97.0 % 6.28);
            let k = 0.7 + ((time * 53.0) % 1.0) * 0.6;
            self.model.graph[flash].scale = Vector3::new(k, k, k);
        }
        self.model.graph[self.gun_body].position.z = if fire { 0.025 * m::sin(time * 70.0).abs() } else { 0.0 };
        let rk = m::round(s0.rockets.unwrap_or(16.0));
        let (left, right) = (m::min(7.0, (rk / 2.0).ceil()), m::min(7.0, (rk / 2.0).floor()));
        for i in 0..7 {
            self.model.graph[p.pods[0][i]].visible = (i as f64) < left;
            self.model.graph[p.pods[1][i]].visible = (i as f64) < right;
        }
        self.mat("lens").color = Color::from_hex(if s0.light { 0xfff6d8 } else { 0x3a3a34 } as f64);
        self.model.graph[p.beam].visible = s0.light;
        self.mat("beam").opacity = if inside { 0.04 } else { 0.1 };
        let live = s0.run || nr > 0.05;
        let fl = live && (time % 1.0) < 0.1;
        for b in self.beacons {
            self.model.scene.meshes.get_mut(&b).unwrap().material =
                (if fl { "beaconOn" } else { "beaconOff" }).to_string();
            let k = if fl { 1.6 } else { 1.0 };
            self.model.graph[b].scale = Vector3::new(k, k, k);
        }
        for i in 0..self.navs.len() {
            let (o, k) = self.navs[i].clone();
            self.model.scene.meshes.get_mut(&o).unwrap().material = if live { k } else { "navOff".to_string() };
        }
        let hh = clamp((or0(s0.n1) - 0.45) / 0.55, 0.0, 1.0);
        self.mat("heat").color = Color::rgb(0.08 + 0.55 * hh, 0.03 + 0.16 * hh, 0.02 + 0.03 * hh);
        for o in &p.shell {
            self.model.graph[*o].visible = !inside;
        }
    }
}

/// `buildHueyMesh(opts)`: the hi-fi model (RenderKit surface on, the game's default) unless `classic`.
pub enum HueyMesh {
    HiFi(Box<HueyHiFi>),
    Classic(Box<HueyClassic>),
}

/// `buildHueyMesh({ classic })`.
pub fn build_huey_mesh(classic: bool) -> HueyMesh {
    if classic {
        HueyMesh::Classic(Box::new(build_huey_classic()))
    } else {
        HueyMesh::HiFi(Box::new(build_huey_hifi(&HUEY)))
    }
}

impl HueyMesh {
    pub fn model(&self) -> &Model {
        match self {
            HueyMesh::HiFi(h) => &h.model,
            HueyMesh::Classic(h) => &h.model,
        }
    }
    /// `animate(S, dt, time, inside)`.
    pub fn animate(&mut self, s: &HueyLook, dt: f64, time: f64, inside: bool) {
        match self {
            HueyMesh::HiFi(h) => h.animate(s, dt, time, inside),
            HueyMesh::Classic(h) => h.animate(s, dt, time, inside),
        }
    }
}
