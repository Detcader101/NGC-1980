//! `game/js/units/armor/tankmodel.js`: the M60A3 TTS exterior and the running-gear kit the M113 shares: the MERDC
//! camouflage and weathering painted per vertex (`camoColor`, `weathered`), the materials (`LM`, `MAT`), road wheels,
//! sprockets and track links as geometry, the track belt round its wheels (`beltPath`, `beltAt`), a running-gear side
//! with its torsion arms, shocks and instanced links (`buildRunningGear`), and `buildM60A3Mesh` with its `animate`.
//!
//! Frame: trackfm's hull frame (origin on the ground at static ride, x right, y up, z aft; forward is -z).

use crate::armorloft::{Prof, lathe_full, loft_geo, merge_indexed, p, paint_verts, pc, rbox, tube};
use crate::mggeo::{self, GunMats};
use crate::modelkit::CanvasTex;
use crate::rot;
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector3};
use ngc_geo::attribute::BufferAttribute;
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::gamemats::{self as gm, DETAIL_ARMOR, DetailSpec, Opts, Rk};
use ngc_geo::loftkit::{BodySurface, StationParams, TAU, pl, smooth01, station_list, track};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    BoxParams, CylinderParams, box_geometry_with, cylinder_geometry_with, plane_geometry, torus_geometry,
};
use ngc_geo::{BufferGeometry, Model};
use std::f64::consts::PI;

// ------------------------------------------------------------------------------------------------ paint

/// `MERDC`: "Summer Verdant" (forest green, field drab, sand, black).
pub const MERDC_GREEN: u32 = 0x56653f;
pub const MERDC_DRAB: u32 = 0x74603f;
pub const MERDC_SAND: u32 = 0xb3a171;
pub const MERDC_BLACK: u32 = 0x2c2b26;

/// `hash(x, y, z)`
fn hash(x: f64, y: f64, z: f64) -> f64 {
    let h = m::sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453;
    h - h.floor()
}

/// `vnoise(x, y, z)`: trilinear value noise with a smoothstep fade.
pub fn vnoise(x: f64, y: f64, z: f64) -> f64 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (xf, yf, zf) = (x - xi, y - yi, z - zi);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v, w) = (s(xf), s(yf), s(zf));
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    l(
        l(
            l(hash(xi, yi, zi), hash(xi + 1.0, yi, zi), u),
            l(hash(xi, yi + 1.0, zi), hash(xi + 1.0, yi + 1.0, zi), u),
            v,
        ),
        l(
            l(hash(xi, yi, zi + 1.0), hash(xi + 1.0, yi, zi + 1.0), u),
            l(hash(xi, yi + 1.0, zi + 1.0), hash(xi + 1.0, yi + 1.0, zi + 1.0), u),
            v,
        ),
        w,
    )
}

/// `camoColor(x, y, z, seed)`: the MERDC colour at a point.
pub fn camo_color(x: f64, y: f64, z: f64, seed: f64) -> Color {
    let n = vnoise(x * 0.9 + seed, y * 0.9, z * 0.9) * 0.65 + vnoise(x * 2.1, y * 2.1 + seed, z * 2.1) * 0.35;
    let mm = vnoise(x * 1.3 + 40.0 + seed, y * 1.3, z * 1.3 + 9.0);
    let mut c = if n < 0.38 {
        MERDC_GREEN
    } else if n < 0.56 {
        MERDC_DRAB
    } else if n < 0.7 {
        MERDC_GREEN
    } else {
        MERDC_SAND
    };
    if mm > 0.78 && n > 0.45 {
        c = MERDC_BLACK;
    }
    Color::from_hex(c as f64)
}

fn dust() -> Color {
    Color::from_hex(0x8a7a5c as f64)
}

fn mud() -> Color {
    Color::from_hex(0x4a3d2c as f64)
}

/// `weathered(seed, worldOf, dirt)`: camouflage plus mud low down, dust on the tops and scuffs, in a reference frame
/// (`world_of` maps the point into the hull frame so the pattern runs on across parts).
pub fn weathered(seed: f64, world_of: Option<[f64; 3]>, dirt: f64) -> impl Fn(Vector3, Vector3) -> Color {
    move |ctr: Vector3, nrm: Vector3| {
        let w = match world_of {
            Some(o) => Vector3::new(ctr.x + o[0], ctr.y + o[1], ctr.z + o[2]),
            None => ctr,
        };
        let mut c = camo_color(w.x, w.y, w.z, seed);
        let low = m::max(0.0, m::min(1.0, 1.0 - (w.y - 0.3) / 0.9)) * 0.75 * dirt;
        let top = m::max(0.0, nrm.y) * 0.28 * dirt;
        let spot = vnoise(w.x * 6.0, w.y * 6.0, w.z * 6.0) * 0.18;
        c = c.lerp(mud(), m::min(0.8, low * (0.6 + spot)));
        c.lerp(dust(), top + spot * 0.4)
    }
}

// ------------------------------------------------------------------------------------------------ geometry kit

/// tankmodel.js `box(w, h, d, x, y, z)`
pub(crate) fn bx(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
    g.translate(x, y, z);
    g
}

fn cyl(r_top: f64, r_bot: f64, h: f64, seg: f64) -> BufferGeometry {
    cylinder_geometry_with(CylinderParams {
        radius_top: r_top,
        radius_bottom: r_bot,
        height: h,
        radial_segments: seg,
        ..Default::default()
    })
}

/// tankmodel.js `cylX(r, len, seg, x, y, z, r2 = r)`: axis along x (r at -x).
fn cyl_x(r: f64, len: f64, seg: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = cyl(r, r, len, seg);
    g.rotate_z(PI / 2.0);
    g.translate(x, y, z);
    g
}

/// tankmodel.js / m113model.js `cylY(r, h, seg, x, y, z, r2 = r)`
pub(crate) fn cyl_y(r: f64, h: f64, seg: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = cyl(r, r, h, seg);
    g.translate(x, y, z);
    g
}

/// tankmodel.js `cylZ(r, len, seg, x, y, z, r2 = r)`
fn cyl_z(r: f64, len: f64, seg: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = cyl(r, r, len, seg);
    g.rotate_x(PI / 2.0);
    g.translate(x, y, z);
    g
}

/// tankmodel.js `merge(geos)`: non-indexed positions and normals (and colours when any part has them, white where
/// a part has none).
pub fn merge(geos: Vec<BufferGeometry>) -> BufferGeometry {
    let has_col = geos.iter().any(|g| g.has_attribute("color"));
    let (mut pos, mut nor, mut col): (Vec<f64>, Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new(), Vec::new());
    for g in geos {
        let mut g = if g.index.is_some() { g.to_non_indexed() } else { g };
        if !g.has_attribute("normal") {
            g.compute_vertex_normals();
        }
        pos.extend(g.position().array.to_f64());
        nor.extend(g.attribute("normal").unwrap().array.to_f64());
        if has_col {
            match g.attribute("color") {
                Some(c) => col.extend(c.array.to_f64()),
                None => col.extend(std::iter::repeat_n(1.0, g.position().count() * 3)),
            }
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f64(&nor, 3));
    if has_col {
        g.set_attribute("color", BufferAttribute::from_f64(&col, 3));
    }
    g
}

/// `placed(g, x, y, z, rx, ry, rz, order)`: the geometry put on a matrix (position + Euler).
pub(crate) fn placed(
    mut g: BufferGeometry,
    x: f64,
    y: f64,
    z: f64,
    rx: f64,
    ry: f64,
    rz: f64,
    order: Order,
) -> BufferGeometry {
    g.apply_matrix4(&Matrix4::compose(
        Vector3::new(x, y, z),
        Quaternion::from_euler(Euler::new(rx, ry, rz, order)),
        Vector3::new(1.0, 1.0, 1.0),
    ));
    g
}

/// `latheZ(prof, segs)`: a turned part about the z axis (+y of the lathe -> -z, forward).
pub(crate) fn lathe_z(prof: &[Prof], segs: usize) -> BufferGeometry {
    let mut g = lathe_full(prof, segs);
    g.rotate_x(-PI / 2.0);
    g
}

/// `t(g, x, y, z)`: `g.translate(x, y, z)` returning the geometry.
pub(crate) fn tr(mut g: BufferGeometry, x: f64, y: f64, z: f64) -> BufferGeometry {
    g.translate(x, y, z);
    g
}

/// `hot(parent, mesh, heat)`: a part with a thermal signature (`userData.heat`, read by the TTS view): kept in the
/// model's mesh table as `Material`-independent data, see [`Tank::heat`].
fn hot(md: &mut Model, heat: &mut Vec<(ObjId, f64)>, parent: ObjId, g: BufferGeometry, key: &str, h: f64) -> ObjId {
    let o = md.add_mesh(parent, "", g, key);
    heat.push((o, h));
    o
}

// ------------------------------------------------------------------------------------------------ materials

/// `LM(color, o, rk)`: `pbr(() => Lambert, color, { flatShading: false, ...o, rk })`, registered in the model.
pub fn lm(md: &mut Model, color: Option<u32>, o: &Opts<'static>, rk: Rk<'static>) -> String {
    let mut opts = o.clone();
    if opts.flat_shading.is_none() {
        opts.flat_shading = Some(false);
    }
    opts.rk = rk;
    let mat = gm::pbr(ngc_geo::Material::default, color, &opts, "paint", None);
    md.add_material(mat)
}

/// `MAT`: the factories (each call a new material).
pub mod mat {
    use super::*;
    pub fn paint(md: &mut Model) -> String {
        lm(
            md,
            None,
            &Opts { vertex_colors: Some(true), ..Opts::default() },
            Rk::Spec { role: Some("armor"), detail: DetailSpec::Preset(DETAIL_ARMOR) },
        )
    }
    pub fn steel(md: &mut Model) -> String {
        lm(md, Some(0x3c3a36), &Opts::default(), Rk::Role("grimy"))
    }
    pub fn bright(md: &mut Model) -> String {
        lm(md, Some(0x6d6a62), &Opts::default(), Rk::Role("metal"))
    }
    pub fn rubber(md: &mut Model) -> String {
        lm(md, Some(0x1d1c1a), &Opts::default(), Rk::Role("rubber"))
    }
    pub fn glass(md: &mut Model) -> String {
        lm(md, Some(0x1f3a3e), &Opts { emissive: Some(0x0a1a1c), ..Opts::default() }, Rk::Role("lamp"))
    }
    pub fn canvas(md: &mut Model) -> String {
        lm(md, Some(0x5b5a3e), &Opts::default(), Rk::Role("fabric"))
    }
    pub fn black(md: &mut Model) -> String {
        lm(md, Some(0x141412), &Opts::default(), Rk::Role("dark"))
    }
    pub fn red(md: &mut Model) -> String {
        lm(md, Some(0x8a1a12), &Opts { emissive: Some(0x200404), ..Opts::default() }, Rk::Role("lamp"))
    }
    pub fn amber(md: &mut Model) -> String {
        lm(md, Some(0xc08a2a), &Opts { emissive: Some(0x2a1a04), ..Opts::default() }, Rk::Role("lamp"))
    }
    pub fn lamp(md: &mut Model) -> String {
        lm(md, Some(0xd8d8cc), &Opts { emissive: Some(0x000000), ..Opts::default() }, Rk::Role("lamp"))
    }
}

// ------------------------------------------------------------------------------------------------ running gear

/// `wheelDisc(r, w, holes = 10, segs = 24)`: the tyre and the dished steel disc with its bolt circle (axis +y).
fn wheel_disc(r: f64, w: f64, holes: usize, segs: usize) -> (BufferGeometry, BufferGeometry) {
    let h = w / 2.0;
    let k = m::min(1.0, r / 0.33);
    let tyre = lathe_full(
        &[
            pc(r * 0.80, -h),
            p(r * 0.955, -h),
            p(r, -h + w * 0.16),
            p(r, h - w * 0.16),
            p(r * 0.955, h),
            pc(r * 0.80, h),
        ],
        segs,
    );
    let disc = lathe_full(
        &[
            p(0.0, -h + 0.006),
            pc(r * 0.81, -h + 0.006),
            pc(r * 0.81, h - 0.004),
            p(r * 0.77, h + 0.004),
            p(r * 0.70, h - 0.004),
            p(r * 0.45, h - w * 0.28),
            pc(r * 0.36, h - w * 0.26),
            p(r * 0.33, h + 0.006 * k),
            pc(r * 0.30, h + 0.012 * k),
            pc(r * 0.19, h + 0.016 * k),
            p(r * 0.175, h + 0.035 * k),
            p(r * 0.12, h + 0.05 * k),
            p(0.0, h + 0.054 * k),
        ],
        segs,
    );
    let mut parts = vec![disc];
    for q in 0..holes {
        let a = q as f64 / holes as f64 * TAU;
        let mut b = cyl(r * 0.032, r * 0.036, 0.024 * k, 6.0);
        b.translate(m::sin(a) * r * 0.245, h + 0.018 * k, m::cos(a) * r * 0.245);
        parts.push(b);
    }
    (tyre, merge_indexed(parts))
}

/// `roadwheelGeos(r, discW = 0.1, gap = 0.08, holes = 10)`: the dual road wheel (axis x): (steel, rubber).
pub fn roadwheel_geos(r: f64, disc_w: f64, gap: f64, holes: usize) -> (BufferGeometry, BufferGeometry) {
    let (mut steel, mut rubber) = (Vec::new(), Vec::new());
    for s in [-1.0, 1.0] {
        let (mut t, mut d) = wheel_disc(r, disc_w, if holes == 0 { 6 } else { holes }, if r > 0.25 { 24 } else { 14 });
        let x = s * (gap / 2.0 + disc_w / 2.0);
        for g in [&mut t, &mut d] {
            g.rotate_z(-s * PI / 2.0);
            g.translate(x, 0.0, 0.0);
        }
        rubber.push(t);
        steel.push(d);
    }
    let mut sp = cyl(r * 0.2, r * 0.2, gap + 0.02, 14.0);
    sp.rotate_z(PI / 2.0);
    steel.push(sp);
    (merge_indexed(steel), merge_indexed(rubber))
}

/// `sprocketGeo(rp, teeth, width = 0.26)`: two toothed rings, the drum, the dished hubs and their bolts (axis x).
pub fn sprocket_geo(rp: f64, teeth: usize, width: f64) -> BufferGeometry {
    let (rt, rr) = (rp + 0.05, rp - 0.035);
    let pt = |a: f64, r: f64| (m::cos(a) * r, m::sin(a) * r);
    let ring = |x: f64| {
        let mut sh = Shape::new();
        let da = TAU / teeth as f64;
        let mut first = true;
        let mut add = |sh: &mut Shape, a: f64, r: f64| {
            let (u, v) = pt(a, r);
            if first {
                sh.move_to(u, v);
                first = false;
            } else {
                sh.line_to(u, v);
            }
        };
        for i in 0..teeth {
            let a0 = i as f64 * da;
            let (al, ar, am) = (a0 + da * 0.16, a0 + da * 0.84, a0 + da * 0.5);
            add(&mut sh, a0, rr);
            add(&mut sh, al, rr);
            for k in 1..=5 {
                let t = k as f64 / 5.0;
                add(&mut sh, al + (am - al) * t, rr + (rt - rr) * m::sin(t * PI / 2.0));
            }
            for k in 1..=5 {
                let t = k as f64 / 5.0;
                add(&mut sh, am + (ar - am) * t, rr + (rt - rr) * m::cos(t * PI / 2.0));
            }
        }
        let mut geo = extrude_geometry(
            &[&sh],
            &ExtrudeOptions {
                depth: 0.024,
                bevel_enabled: true,
                bevel_thickness: 0.008,
                bevel_size: Some(0.008),
                bevel_segments: 2,
                curve_segments: 2,
                ..Default::default()
            },
        );
        geo.rotate_y(PI / 2.0);
        geo.translate(x - 0.012, 0.0, 0.0);
        geo
    };
    let mut g = vec![ring(-width / 2.0 + 0.02), ring(width / 2.0 - 0.02)];
    let mut drum = cyl(rp * 0.76, rp * 0.76, width - 0.03, 24.0);
    drum.rotate_z(PI / 2.0);
    g.push(drum);
    for s in [-1.0, 1.0] {
        let mut hub = lathe_full(
            &[
                pc(rp * 0.76, 0.0),
                p(rp * 0.7, 0.012),
                p(rp * 0.5, 0.03),
                pc(rp * 0.44, 0.032),
                pc(rp * 0.42, 0.06),
                p(rp * 0.2, 0.07),
                p(0.0, 0.072),
            ],
            24,
        );
        hub.rotate_z(-s * PI / 2.0);
        hub.translate(s * (width / 2.0 - 0.015), 0.0, 0.0);
        g.push(hub);
        for k in 0..8 {
            let a = k as f64 / 8.0 * TAU;
            let mut b = cyl(0.02, 0.022, 0.03, 6.0);
            b.rotate_z(PI / 2.0);
            b.translate(s * (width / 2.0 + 0.05), m::cos(a) * rp * 0.31, m::sin(a) * rp * 0.31);
            g.push(b);
        }
    }
    merge_indexed(g)
}

/// `linkGeos(pitch, w, { t, pads, guide })`: one track shoe as (steel, rubber pads, bright pins and guides).
pub fn link_geos(pitch: f64, w: f64, t: f64, pads: bool) -> (BufferGeometry, Option<BufferGeometry>, BufferGeometry) {
    let (mut steel, mut rubber, mut bright) = (Vec::new(), Vec::new(), Vec::new());
    let l = pitch * 0.94;
    steel.push(bx(w * 0.98, t, pitch * 0.9, 0.0, 0.0, 0.0));
    for s in [-1.0, 1.0] {
        bright.push(bx(0.05, t * 1.3, pitch * 0.32, s * (w / 2.0 + 0.02), 0.0, pitch * 0.5));
    }
    bright.push(bx(w * 0.94, t * 0.6, pitch * 0.18, 0.0, 0.004, pitch * 0.5));
    if pads {
        for s in [-1.0, 1.0] {
            rubber.push(bx(w * 0.42, 0.022, l * 0.64, s * w * 0.24, -t / 2.0 - 0.011, 0.0));
        }
    } else {
        for k in -1..=1 {
            steel.push(bx(w * 0.96, 0.012, 0.02, 0.0, -t / 2.0 - 0.006, k as f64 * l * 0.26));
        }
    }
    bright.push(bx(0.035, 0.085, l * 0.4, -0.025, t / 2.0 + 0.042, 0.0));
    bright.push(bx(0.035, 0.085, l * 0.4, 0.025, t / 2.0 + 0.042, 0.0));
    let rubber = if rubber.is_empty() { None } else { Some(merge(rubber)) };
    (merge(steel), rubber, merge(bright))
}

/// A circle of the belt: centre (y, z), radius (the pitch line), the sag of a long unsupported span from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeltCircle {
    pub y: f64,
    pub z: f64,
    pub r: f64,
    pub sag: f64,
}

/// The belt: points [y, z, s] (s the arc length) and its length.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeltPath {
    pub pts: Vec<[f64; 3]>,
    pub len: f64,
}

/// `beltPath(circles, out, arcStep = 0.06)`: the closed belt round the circles, traversed clockwise in the (z right,
/// y up) view: straight runs on the external tangents (sagging on long top spans), arcs round each circle.
pub fn belt_path(circles: &[BeltCircle], arc_step: f64) -> BeltPath {
    let n = circles.len();
    struct Tan {
        a: [f64; 2],
        b: [f64; 2],
        ny: f64,
        nz: f64,
        sag: f64,
    }
    let mut tan = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = (circles[i], circles[(i + 1) % n]);
        let (dz, dy) = (b.z - a.z, b.y - a.y);
        let l = m::hypot(&[dz, dy]);
        let (uz, uy) = (dz / l, dy / l);
        let s = (a.r - b.r) / l;
        let c = m::max(0.0, 1.0 - s * s).sqrt();
        let nz = -uy * c + uz * s;
        let ny = uz * c + uy * s;
        let truthy = |v: f64| v != 0.0 && !v.is_nan();
        tan.push(Tan {
            a: [a.y + ny * a.r, a.z + nz * a.r],
            b: [b.y + ny * b.r, b.z + nz * b.r],
            ny,
            nz,
            sag: if truthy(a.sag) && truthy(b.sag) { m::min(a.sag, b.sag) } else { 0.0 },
        });
    }
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut s = 0.0;
    let mut last: Option<[f64; 3]> = None;
    let mut push = |pts: &mut Vec<[f64; 3]>, y: f64, z: f64| {
        if let Some(l) = last {
            s += m::hypot(&[y - l[0], z - l[1]]);
        }
        let p = [y, z, s];
        pts.push(p);
        last = Some(p);
    };
    for i in 0..n {
        let t = &tan[i];
        let span = m::hypot(&[t.b[0] - t.a[0], t.b[1] - t.a[1]]);
        let sag = if t.ny > 0.7 && span > 0.5 {
            (if t.sag != 0.0 && !t.sag.is_nan() { t.sag } else { 0.03 }) * m::min(1.0, span / 1.5)
        } else {
            0.0
        };
        let k = if sag != 0.0 { 6 } else { 1 };
        for j in 0..=k {
            let f = j as f64 / k as f64;
            push(&mut pts, t.a[0] + (t.b[0] - t.a[0]) * f - sag * 4.0 * f * (1.0 - f), t.a[1] + (t.b[1] - t.a[1]) * f);
        }
        let c = circles[(i + 1) % n];
        let nn = &tan[(i + 1) % n];
        let a0 = m::atan2(t.ny, t.nz);
        let mut sweep = ((a0 - m::atan2(nn.ny, nn.nz)) % TAU + TAU) % TAU;
        if sweep > TAU - 0.6 {
            sweep = 0.0;
        }
        let a1 = a0 - sweep;
        let steps = m::max(0.0, ((a0 - a1) * c.r / arc_step).ceil()) as usize;
        for j in 1..steps {
            let a = a0 + (a1 - a0) * j as f64 / steps as f64;
            push(&mut pts, c.y + m::sin(a) * c.r, c.z + m::cos(a) * c.r);
        }
    }
    let mut len = s;
    if let (Some(f), Some(l)) = (pts.first().copied(), pts.last().copied()) {
        len += m::hypot(&[f[0] - l[0], f[1] - l[1]]);
    }
    BeltPath { pts, len }
}

/// `beltAt(path, s)`: the point (y, z) at arc length s (wrapped) and the tangent (ty, tz).
pub fn belt_at(path: &BeltPath, s: f64) -> [f64; 4] {
    let (pp, l) = (&path.pts, path.len);
    let s = ((s % l) + l) % l;
    let (mut lo, mut hi) = (0usize, pp.len() - 1);
    while lo < hi {
        let mm = (lo + hi + 1) >> 1;
        if pp[mm][2] <= s {
            lo = mm;
        } else {
            hi = mm - 1;
        }
    }
    let a = pp[lo];
    let b = pp[(lo + 1) % pp.len()];
    let seg_l = (if lo + 1 < pp.len() { b[2] } else { l }) - a[2];
    let f = if seg_l > 1e-6 { (s - a[2]) / seg_l } else { 0.0 };
    let (ty, tz) = (b[0] - a[0], b[1] - a[1]);
    let ll = m::hypot(&[ty, tz]);
    let ll = if ll == 0.0 || ll.is_nan() { 1.0 } else { ll };
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, ty / ll, tz / ll]
}

/// `ARM_GEO`: the torsion arm, unit length along z (stretched per frame).
fn arm_geo() -> BufferGeometry {
    let mut g = cyl(0.045, 0.06, 1.0, 12.0);
    g.rotate_x(PI / 2.0);
    g.scale(1.25, 1.0, 1.0);
    g
}

/// `SHOCK_GEO`: the shock absorber, unit length along y.
fn shock_geo() -> BufferGeometry {
    lathe_full(&[p(0.0, -0.5), pc(0.05, -0.5), pc(0.05, 0.05), pc(0.03, 0.06), pc(0.03, 0.5), p(0.0, 0.5)], 12)
}

/// A running-gear side (`def` of `buildRunningGear`).
#[derive(Clone, Debug, PartialEq)]
pub struct GearDef {
    /// the track centre's x
    pub x: f64,
    /// road wheels: z, r
    pub wheels: Vec<(f64, f64)>,
    pub hub_y0: f64,
    pub arm_len: f64,
    pub arm_up: f64,
    /// +1: the pivot ahead of the wheel (trailing arm)
    pub arm_fwd: f64,
    pub housing_in: f64,
    /// support rollers: z, y, r
    pub rollers: Vec<(f64, f64, f64)>,
    /// idler: z, y, r
    pub idler: (f64, f64, f64),
    /// sprocket: z, y, r, teeth
    pub sprocket: (f64, f64, f64, usize),
    pub front_is_sprocket: bool,
    pub pitch: f64,
    pub width: f64,
    pub thick: f64,
    pub pads: bool,
    pub links: usize,
    pub shocks: Vec<usize>,
    pub disc_w: f64,
    pub disc_gap: f64,
}

/// The materials a running gear is built with.
#[derive(Clone, Debug)]
pub struct GearMats {
    pub steel_p: String,
    pub steel: String,
    pub rubber: String,
    pub track_steel: String,
    pub bright: String,
}

/// A road wheel: its pivot (moves with the travel), the spinning group, z, radius, the hub's z after the last update.
#[derive(Clone, Copy, Debug)]
pub struct GearWheel {
    pub piv: ObjId,
    pub spin: ObjId,
    pub z: f64,
    pub r: f64,
    pub hub_z: f64,
}

/// What `buildRunningGear` returns.
#[derive(Clone, Debug)]
pub struct RunningGear {
    pub group: ObjId,
    pub def: GearDef,
    pub side: f64,
    pub wheels: Vec<GearWheel>,
    pub arms: Vec<ObjId>,
    pub shocks: Vec<(usize, ObjId)>,
    pub rollers: Vec<ObjId>,
    pub idler: ObjId,
    pub sprocket: ObjId,
    /// the instanced track links (steel, bright, rubber pads): one matrix per link
    pub inst: Vec<ObjId>,
    pub path: BeltPath,
    /// the fixed bounding sphere round the whole belt (centre, radius): set on the instanced meshes
    pub belt_sphere: ([f64; 3], f64),
}

/// `buildRunningGear(def, mats, side)`: the group `runningGearL` / `R` under `parent` (the hull).
pub fn build_running_gear(md: &mut Model, parent: ObjId, def: GearDef, mats: &GearMats, side: f64) -> RunningGear {
    let g = md.graph.create();
    md.graph[g].name = if side < 0.0 { "runningGearL" } else { "runningGearR" }.into();
    let x = def.x;
    let (rw_steel, rw_rubber) = roadwheel_geos(def.wheels[0].1, def.disc_w, def.disc_gap, 10);
    let (mut wheels, mut arms, mut housings) = (Vec::new(), Vec::new(), Vec::new());
    for &(z, r) in &def.wheels {
        let piv = md.graph.create();
        md.graph[piv].name = "wheelPivot".into();
        md.graph[piv].position = Vector3::new(x, def.hub_y0, z);
        let spin = md.add_group(piv, "wheelSpin");
        md.add_mesh(spin, "", rw_steel.clone(), &mats.steel_p);
        md.add_mesh(spin, "", rw_rubber.clone(), &mats.rubber);
        md.graph.add(g, piv);
        wheels.push(GearWheel { piv, spin, z, r, hub_z: 0.0 });
        let arm = md.add_mesh(g, "arm", arm_geo(), &mats.steel_p);
        arms.push(arm);
        let (hx, hy, hz, h_in) =
            (x - side * 0.3, def.hub_y0 + def.arm_up, z + def.arm_fwd * def.arm_len, def.housing_in);
        let mut hg = lathe_full(
            &[
                p(0.0, -h_in),
                pc(0.075, -h_in),
                pc(0.075, -0.02),
                p(0.12, -0.01),
                pc(0.12, 0.02),
                pc(0.085, 0.03),
                pc(0.085, 0.07),
                p(0.06, 0.085),
                p(0.0, 0.088),
            ],
            18,
        );
        hg.rotate_z(-side * PI / 2.0);
        hg.translate(hx, hy, hz);
        housings.push(hg);
    }
    md.add_mesh(g, "", merge_indexed(housings), &mats.steel_p);
    let mut shocks = Vec::new();
    for &i in &def.shocks {
        let sh = md.add_mesh(g, "shockStrut", shock_geo(), &mats.steel);
        shocks.push((i, sh));
    }
    let mut rollers = Vec::new();
    let rr = if def.rollers.is_empty() { None } else { Some(roadwheel_geos(def.rollers[0].2, 0.07, 0.07, 0)) };
    for &(z, y, _) in &def.rollers {
        let mg = md.add_group(g, "roller");
        md.graph[mg].position = Vector3::new(x, y, z);
        let (s, r) = rr.clone().unwrap();
        md.add_mesh(mg, "", s, &mats.steel_p);
        md.add_mesh(mg, "", r, &mats.rubber);
        rollers.push(mg);
    }
    let idl = md.add_group(g, "idler");
    md.graph[idl].position = Vector3::new(x, def.idler.1, def.idler.0);
    let (is, ir) = roadwheel_geos(def.idler.2, 0.1, 0.09, 5);
    md.add_mesh(idl, "", is, &mats.steel_p);
    md.add_mesh(idl, "", ir, &mats.steel);
    let spr = md.add_group(g, "sprocket");
    md.graph[spr].position = Vector3::new(x, def.sprocket.1, def.sprocket.0);
    md.add_mesh(spr, "", sprocket_geo(def.sprocket.2, def.sprocket.3, def.width * 0.42), &mats.steel_p);
    md.add_mesh(
        g,
        "",
        cyl_x(def.sprocket.2 * 0.5, 0.3, 10.0, x - side * (def.width * 0.25 + 0.15), def.sprocket.1, def.sprocket.0),
        &mats.steel_p,
    );
    let (lk_steel, lk_rubber, lk_bright) = link_geos(def.pitch, def.width, def.thick, def.pads);
    let mut parts = vec![(lk_steel, mats.track_steel.clone()), (lk_bright, mats.bright.clone())];
    if let Some(r) = lk_rubber {
        parts.push((r, mats.rubber.clone()));
    }
    let mut zs: Vec<f64> = def.wheels.iter().map(|w| w.0).collect();
    zs.push(def.sprocket.0);
    zs.push(def.idler.0);
    let z0 = zs.iter().copied().fold(f64::INFINITY, m::min);
    let z1 = zs.iter().copied().fold(f64::NEG_INFINITY, m::max);
    let belt_sphere = ([x, def.sprocket.1, (z0 + z1) / 2.0], (z1 - z0) / 2.0 + 1.5);
    let mut inst = Vec::new();
    for (geo, key) in parts {
        let im = md.add_mesh(g, "", geo, &key);
        md.instances.push((im, vec![Matrix4::IDENTITY; def.links]));
        inst.push(im);
    }
    md.graph.add(parent, g);
    let mut rg = RunningGear {
        group: g,
        def,
        side,
        wheels,
        arms,
        shocks,
        rollers,
        idler: idl,
        sprocket: spr,
        inst,
        path: BeltPath::default(),
        belt_sphere,
    };
    rg.update(md, None, 0.0);
    rg
}

impl RunningGear {
    /// `update(travel, trackPos)`: the wheels on their arms (the hub up by the travel, the arm swinging about its
    /// pivot), spin, shocks, rollers, idler and sprocket turning, the belt round them and every link on it.
    pub fn update(&mut self, md: &mut Model, travel: Option<&[f64]>, track_pos: f64) {
        let d = &self.def;
        let (x, side) = (d.x, self.side);
        for i in 0..self.wheels.len() {
            let t = travel.map_or(0.0, |t| t[i]);
            let w = self.wheels[i];
            let (piv_y, piv_z) = (d.hub_y0 + d.arm_up, w.z + d.arm_fwd * d.arm_len);
            let hub_y = d.hub_y0 + t;
            let dy = piv_y - hub_y;
            let l = m::hypot(&[d.arm_len, d.arm_up]);
            let dz = m::max(0.01, l * l - dy * dy).sqrt();
            let hub_z = piv_z - d.arm_fwd * dz;
            md.graph[w.piv].position = Vector3::new(x, hub_y, hub_z);
            self.wheels[i].hub_z = hub_z;
            rot(md, w.spin, |e| e.x = -track_pos / w.r);
            let a = Vector3::new(x - side * 0.12, hub_y, hub_z);
            let b = Vector3::new(x - side * 0.3, piv_y, piv_z);
            let dd = b.sub(a);
            let arm = self.arms[i];
            md.graph[arm].position = a.add(b).multiply_scalar(0.5);
            md.graph[arm].scale = Vector3::new(1.0, 1.0, dd.length());
            md.graph[arm].set_quaternion(Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), dd.normalize()));
        }
        for &(i, mesh) in &self.shocks {
            let w = self.wheels[i];
            let py = md.graph[w.piv].position.y;
            let a = Vector3::new(x - side * 0.25, py + 0.05, w.hub_z + d.arm_fwd * 0.25);
            let b = Vector3::new(x - side * 0.3, d.hub_y0 + d.arm_up + 0.35, w.hub_z + d.arm_fwd * 0.5);
            let dd = b.sub(a);
            md.graph[mesh].position = a.add(b).multiply_scalar(0.5);
            md.graph[mesh].scale = Vector3::new(1.0, dd.length(), 1.0);
            md.graph[mesh].set_quaternion(Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), dd.normalize()));
        }
        for &r in &self.rollers {
            let rr = d.rollers[0].2;
            rot(md, r, |e| e.x = -track_pos / rr);
        }
        rot(md, self.idler, |e| e.x = -track_pos / d.idler.2);
        rot(md, self.sprocket, |e| e.x = -track_pos / d.sprocket.2);
        // the belt: front wheel, rollers front to back, rear wheel, road wheels back to front
        let half = d.thick / 2.0;
        let (fy, fz, ry, rz) = if d.front_is_sprocket {
            (d.sprocket.1, d.sprocket.0, d.idler.1, d.idler.0)
        } else {
            (d.idler.1, d.idler.0, d.sprocket.1, d.sprocket.0)
        };
        let (rf, rrr) =
            if d.front_is_sprocket { (d.sprocket.2 - 0.03, d.idler.2) } else { (d.idler.2, d.sprocket.2 - 0.03) };
        let mut circles = vec![BeltCircle { y: fy, z: fz, r: rf + half, sag: 0.0 }];
        for &(z, y, r) in &d.rollers {
            circles.push(BeltCircle { y, z, r: r + half, sag: 0.03 });
        }
        circles.push(BeltCircle { y: ry, z: rz, r: rrr + half, sag: 0.0 });
        for w in self.wheels.iter().rev() {
            circles.push(BeltCircle { y: md.graph[w.piv].position.y, z: w.hub_z, r: w.r + half, sag: 0.0 });
        }
        if d.rollers.is_empty() {
            let n = self.wheels.len();
            let top: Vec<BeltCircle> = self.wheels[1..n - 1]
                .iter()
                .map(|w| BeltCircle { y: md.graph[w.piv].position.y, z: w.hub_z, r: w.r + half - 0.01, sag: 0.05 })
                .collect();
            circles.splice(1..1, top);
        }
        self.path = belt_path(&circles, 0.05);
        let n = d.links;
        let pitch = self.path.len / n as f64;
        let mut mats = Vec::with_capacity(n);
        for k in 0..n {
            let tmp = belt_at(&self.path, k as f64 * pitch - track_pos);
            let (ty, tz) = (tmp[2], tmp[3]);
            let pp = Vector3::new(x, tmp[0], tmp[1]);
            let ang = m::atan2(-ty, tz);
            let q = Quaternion::from_euler(Euler::new(ang, 0.0, 0.0, Order::XYZ));
            mats.push(Matrix4::compose(pp, q, Vector3::new(1.0, 1.0, 1.0)));
        }
        for im in &self.inst {
            let e = md.instances.iter_mut().find(|(o, _)| o == im).unwrap();
            e.1 = mats.clone();
        }
    }

    /// `setTrack(on)`: the links shown (a thrown track hides them).
    pub fn set_track(&self, md: &mut Model, on: bool) {
        for &im in &self.inst {
            md.graph[im].visible = on;
        }
    }
}

// ------------------------------------------------------------------------------------------------ decals

/// tankmodel.js `stencil`'s default font.
pub const TANK_STENCIL_FONT: &str = "bold 44px \"Courier New\", monospace";

/// tankmodel.js `stencil(text, w = 256, h = 64, color = '#e8e4d4', font)`: a new canvas per call (no cache).
pub fn stencil(n: &mut usize, text: &str, w: u32, h: u32, color: &str) -> CanvasTex {
    *n += 1;
    CanvasTex {
        key: format!("tank.stencil{}:{text}", *n),
        width: w,
        height: h,
        recipe: format!("tankmodel stencil: {text:?} {color}, bold 44px Courier New, a 2 px bridge cut, 400 worn dots"),
        draw: crate::canvas::Draw::TankStencil {
            text: text.into(),
            color: color.into(),
            font: TANK_STENCIL_FONT.into(),
        },
    }
}

/// tankmodel.js `decal(tex, w, h, pos, rotY, rotX)`: a plane with its own RenderKit decal material (map only), its
/// rotation set in YXZ order, added to `parent`.
pub fn decal(
    md: &mut Model,
    canvases: &mut Vec<CanvasTex>,
    parent: ObjId,
    tex: CanvasTex,
    w: f64,
    h: f64,
    at: Vector3,
    rot_y: f64,
    rot_x: f64,
) -> ObjId {
    let mat = gm::decal(Some(&tex.key), &Opts::default());
    canvases.push(tex);
    let key = md.add_material(mat);
    let o = md.add_mesh(parent, "", plane_geometry(w, h, 1.0, 1.0), &key);
    md.graph[o].position = at;
    md.graph[o].set_rotation(Euler::new(rot_x, rot_y, 0.0, Order::YXZ));
    o
}

/// `decalOn(tex, w, h, p, n, lift = 0.006)`: a decal on a surface point facing along its normal. The JS turns it
/// with `lookAt` before it has a parent, so the target is taken in the decal's own frame here.
pub fn decal_on(
    md: &mut Model,
    canvases: &mut Vec<CanvasTex>,
    parent: ObjId,
    tex: CanvasTex,
    w: f64,
    h: f64,
    pt: Vector3,
    n: Vector3,
) -> ObjId {
    let o = decal(md, canvases, parent, tex, w, h, pt.add_scaled_vector(n, 0.006), 0.0, 0.0);
    let position = md.graph[o].position;
    let target = position.add(n);
    let up = md.graph[o].up;
    let m1 = Matrix4::IDENTITY.look_at(target, position, up);
    md.graph[o].set_quaternion(Quaternion::from_rotation_matrix(&m1));
    o
}

/// `surfAtX(S, z, x, top)`: the point and normal on a lofted surface at station z by half-width x.
pub fn surf_at_x(s: &BodySurface, z: f64, x: f64, top: bool) -> (Vector3, Vector3) {
    let ph = s.x_to_phi(z, x.abs(), top, if x < 0.0 { -1.0 } else { 1.0 });
    let (o, q) = (s.at(z, ph), s.normal(z, ph));
    (Vector3::new(o[0], o[1], o[2]), Vector3::new(q[0], q[1], q[2]))
}

/// `surfAtY(S, z, y, side)`: by height y on one side.
pub fn surf_at_y(s: &BodySurface, z: f64, y: f64, side: f64) -> (Vector3, Vector3) {
    let ph = s.y_to_phi(z, y, side);
    let (o, q) = (s.at(z, ph), s.normal(z, ph));
    (Vector3::new(o[0], o[1], o[2]), Vector3::new(q[0], q[1], q[2]))
}

// ------------------------------------------------------------------------------------------------ the M60A3

/// `DWG`: the hull stations from MS52223(AT) sheet 1 (metres, hull frame).
pub mod dwg {
    pub const HULL_FRONT: f64 = -3.443;
    pub const HULL_REAR: f64 = 3.504;
    pub const BELLY: f64 = 0.457;
    pub const ROOF: f64 = 1.754;
    pub const DECK: f64 = 1.80;
    pub const DECK_REAR_TOP: f64 = 1.43;
    pub const NOSE_Y: f64 = 1.10;
    pub const GLACIS_DEG: f64 = 65.0;
    pub const SPONSON_Y: f64 = 1.53;
    pub const HULL_HW: f64 = 1.45;
    pub const LOWER_HW: f64 = 1.10;
    pub const FENDER_Y: f64 = 1.545;
    pub const FENDER_HW: f64 = 1.816;
    pub const BOX_TOP_F: f64 = 1.70;
    pub const BOX_TOP_R: f64 = 1.84;
    pub const HEADLIGHT: [f64; 2] = [0.82, 1.44];
    pub const DRIVER_HATCH_Z: f64 = -1.86;
    pub const IDLER_Y: f64 = 1.013;
}

/// `TANK`: the turret ring, the trunnion and the muzzle distance (m60a3.js `TURRET`), the crew eye points.
pub mod tank {
    pub const DRIVER_EYE: [f64; 3] = [0.0, 1.60, -1.95];
    pub const GUNNER_EYE_T: [f64; 3] = [0.56, 0.58, -0.40];
    pub const COMMANDER_EYE_T: [f64; 3] = [0.552, 1.08, 0.635];
}

/// m60a3.js `TRACK.RETURN` (the support rollers' z, y) and `TRACK.REAR.teeth`: not in ngc-ground's track table.
pub const M60_RETURN: [(f64, f64); 3] = [(-1.91, 1.24), (0.04, 1.24), (1.465, 1.24)];
pub const M60_SPROCKET_TEETH: usize = 11;

/// What `animate(s)` reads (`s`): the suspension travel per side and wheel, the track positions, turret azimuth, gun
/// elevation, recoil, cupola azimuth, the .50's elevation, hatches 0..1, the TTS doors (default open), the
/// searchlight, the inside view, thrown tracks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TankLook {
    pub travel: Option<[Vec<f64>; 2]>,
    pub track_pos: Option<[f64; 2]>,
    pub thrown: [bool; 2],
    pub az: f64,
    pub el: f64,
    pub recoil: f64,
    pub cup_az: f64,
    pub mg_el: f64,
    pub hatch_driver: f64,
    pub hatch_loader: f64,
    pub hatch_cupola: f64,
    /// `s.tts ?? 1`
    pub tts: Option<f64>,
    pub light: f64,
    pub inside: bool,
}

/// What `buildM60A3Mesh` returns.
#[derive(Clone, Debug)]
pub struct Tank {
    pub model: Model,
    pub hull: ObjId,
    pub turret: ObjId,
    pub gun: ObjId,
    pub recoil: ObjId,
    pub cupola: ObjId,
    pub mg50: ObjId,
    pub gear: Vec<RunningGear>,
    pub shell: Vec<ObjId>,
    pub glass_in: Vec<ObjId>,
    pub hatch_driver: ObjId,
    pub hatch_loader: ObjId,
    pub hatch_cupola: ObjId,
    pub tts: [ObjId; 2],
    pub searchlight: ObjId,
    pub lens: ObjId,
    pub sl_door: ObjId,
    /// `materials`: paintM, steel, steelP, trackSteel, rubber
    pub paint_m: String,
    pub steel: String,
    pub steel_p: String,
    pub track_steel: String,
    pub rubber: String,
    pub lens_m: String,
    /// the muzzle of the M85 and of the coax (gun frames)
    pub m85_muzzle: [f64; 3],
    pub coax_muzzle: [f64; 3],
    /// `userData.heat` of the hot parts (the TTS view): exhaust grilles 1, engine deck doors 0.85
    pub heat: Vec<(ObjId, f64)>,
    pub canvases: Vec<CanvasTex>,
}

fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

/// `buildM60A3Mesh({ seed = 3.7, dirt = 1 })`
pub fn build_m60a3_mesh(seed: f64, dirt: f64) -> Tank {
    let ts = ngc_ground::armor::params::m60a3().track;
    let tu = ngc_ground::armor::m60a3::turret();
    let (ring, trunnion, muzzle_fwd) = (tu.ring, tu.trunnion, tu.muzzle_fwd);
    let mut md = Model::new();
    let root = md.root;
    md.graph[root].name = "M60A3".into();
    let mut cv: Vec<CanvasTex> = Vec::new();
    let mut heat = Vec::new();
    let mut sn = 0usize;
    let paint_m = mat::paint(&mut md);
    let steel = mat::steel(&mut md);
    let bright = mat::bright(&mut md);
    let rubber = mat::rubber(&mut md);
    let glass = mat::glass(&mut md);
    let canvas = mat::canvas(&mut md);
    let black = mat::black(&mut md);
    let steel_p = lm(&mut md, Some(0x4c4a3c), &Opts::default(), Rk::Role("armor"));
    let track_steel = lm(&mut md, Some(0x34302a), &Opts::default(), Rk::Role("grimy"));
    let w = weathered(seed, None, dirt);
    let pv = |g: BufferGeometry| paint_verts(g, &w);
    let hull = md.add_group(root, "hull");
    let mut shell = Vec::new();
    let mut glass_in = Vec::new();
    use dwg::*;
    let (f, r, sp) = (HULL_FRONT, HULL_REAR, SPONSON_Y);
    // ---- hull body: two smooth superellipse lofts
    let tg = m::tan(GLACIS_DEG * PI / 180.0);
    let glacis_top_z = f + (ROOF - NOSE_Y) * tg;
    let glacis_y = |z: f64| m::min(ROOF, NOSE_Y + (z - f) / tg);
    let top_pl = [
        [f, NOSE_Y],
        [glacis_top_z, ROOF],
        [1.30, ROOF],
        [1.45, DECK],
        [2.70, DECK],
        [3.05, 1.78],
        [3.30, 1.62],
        [r, DECK_REAR_TOP],
    ];
    let top_y = |z: f64| {
        let mut s = 0.0;
        for d in [-0.05, -0.025, 0.0, 0.025, 0.05] {
            s += pl(&top_pl, m::min(r, m::max(f, z + d)));
        }
        s / 5.0
    };
    let nose_k = |z: f64| {
        let q = m::max(0.0, 1.0 - (z - f) / 0.07);
        0.045 * (q * q)
    };
    let lower_pl = [[f, 0.98], [f + 0.747, BELLY], [2.45, BELLY], [2.70, 0.50], [3.05, 0.62], [3.30, 0.82], [r, 1.0]];
    let a_t = |z: f64| {
        let t = top_y(z);
        m::min(t - 0.015 * smooth01(sp - 0.06, sp, t), 1.62) - nose_k(z)
    };
    let a_b = |z: f64| pl(&lower_pl, z) + nose_k(z);
    let a_w = [
        [f, 0.80],
        [f + 0.06, 0.92],
        [f + 0.15, 1.0],
        [f + 0.3, 1.045],
        [f + 0.5, 1.06],
        [r - 0.3, 1.06],
        [r - 0.08, 1.02],
        [r, 0.97],
    ];
    let a_ym = [[f, 1.10], [f + 0.75, 1.10], [f + 1.5, 0.75], [r - 0.7, 0.75], [r - 0.2, 0.95], [r, 1.05]];
    let a_nt = [[f, 3.0], [f + 0.5, 5.0], [f + 1.2, 10.0], [r - 0.5, 10.0], [r, 6.0]];
    let a_nb = [[f, 2.0], [f + 0.75, 2.2], [f + 1.5, 4.0], [r - 0.7, 4.0], [r, 2.6]];
    let zs_a = station_list(
        &[[f, f + 0.3, 0.02], [f + 0.3, f + 1.4, 0.06], [f + 1.4, 2.4, 0.2], [2.4, r, 0.05]],
        &[glacis_top_z, f + 0.747],
    );
    let (hull_a, sa) = loft_geo(
        |z| {
            let (t, b) = (a_t(z), a_b(z));
            StationParams {
                t,
                b,
                w: pl(&a_w, z),
                ym: m::min(pl(&a_ym, z), b + 0.55 * (t - b)),
                n_t: pl(&a_nt, z),
                n_b: pl(&a_nb, z),
                ..Default::default()
            }
        },
        &zs_a,
        44,
        true,
        None,
    );
    let zb0 = f + (sp + 0.004 - NOSE_Y) * tg;
    let zb1 = 3.39;
    let b_nt = [[zb0, 5.0], [glacis_top_z + 0.15, 20.0], [3.0, 20.0], [zb1, 8.0]];
    let zs_b = station_list(
        &[
            [zb0, glacis_top_z + 0.12, 0.03],
            [glacis_top_z + 0.12, 1.2, 0.25],
            [1.2, 1.6, 0.04],
            [1.6, 2.9, 0.2],
            [2.9, zb1, 0.04],
        ],
        &[],
    );
    let (hull_b, _) = loft_geo(
        |z| {
            let t = m::max(sp + 0.003, top_y(z));
            StationParams {
                t,
                b: sp,
                w: HULL_HW,
                ym: m::min(sp + 0.02, (sp + t) / 2.0),
                n_t: pl(&b_nt, z),
                n_b: 12.0,
                ..Default::default()
            }
        },
        &zs_b,
        48,
        true,
        None,
    );
    let mut parts = vec![pv(hull_a), pv(hull_b)];
    // fenders, stowage boxes, headlights, tow hooks, tail lights
    let fw = FENDER_HW - HULL_HW + 0.02;
    let fx = HULL_HW + fw / 2.0 - 0.02;
    let (fz0, fz1) = (zb0 + 0.05, r - 0.25);
    for s in [-1.0, 1.0] {
        parts.push(pv(tr(rbox(fw, 0.025, fz1 - fz0, 0.008), s * fx, FENDER_Y, (fz0 + fz1) / 2.0)));
        let fw_f = FENDER_HW - 1.04;
        parts.push(pv(tr(
            rbox(fw_f, 0.025, fz0 - f - 0.03, 0.008),
            s * (1.04 + fw_f / 2.0),
            FENDER_Y,
            (fz0 + f + 0.03) / 2.0,
        )));
        parts.push(pv(placed(
            rbox(fw_f, 0.36, 0.03, 0.01),
            s * (1.04 + fw_f / 2.0),
            FENDER_Y - 0.17,
            f + 0.06,
            0.2,
            0.0,
            0.0,
            Order::XYZ,
        )));
        parts.push(pv(tr(rbox(0.02, 0.22, fz0 - f - 0.05, 0.006), s * 1.05, FENDER_Y - 0.12, (fz0 + f + 0.05) / 2.0)));
        parts.push(pv(tr(
            rbox(0.035, 0.11, fz1 - f - 0.03, 0.01),
            s * (FENDER_HW - 0.017),
            FENDER_Y - 0.04,
            (fz1 + f + 0.03) / 2.0,
        )));
        parts.push(pv(tr(rbox(0.36, 0.3, 0.015, 0.006), s * 1.63, FENDER_Y - 0.17, r - 0.2)));
        for (z0, z1, top) in [
            (-2.48, -1.98, BOX_TOP_F),
            (-1.9, -1.38, BOX_TOP_F),
            (1.40, 2.05, BOX_TOP_R),
            (2.12, 2.72, BOX_TOP_R),
            (2.80, 3.12, BOX_TOP_R - 0.04),
        ] {
            let h = top - FENDER_Y - 0.04;
            let zc = (z0 + z1) / 2.0;
            parts.push(pv(tr(rbox(0.38, h, z1 - z0, 0.025), s * 1.62, FENDER_Y + 0.012 + h / 2.0, zc)));
            parts.push(pv(tr(rbox(0.40, 0.03, z1 - z0 + 0.02, 0.012), s * 1.62, top - 0.01, zc)));
            for dz in [-0.15, 0.15] {
                parts.push(pv(tr(rbox(0.012, 0.07, 0.05, 0.005), s * 1.825, top - 0.05, zc + dz * (z1 - z0))));
            }
        }
        let [hx, hy] = HEADLIGHT;
        let hz = f + (hy - NOSE_Y) * tg - 0.06;
        parts.push(pv(tr(rbox(0.3, 0.2, 0.18, 0.04), s * hx, hy, hz)));
        md.add_mesh(
            hull,
            "",
            tr(
                lathe_z(&[p(0.0, 0.0), pc(0.07, 0.0), p(0.07, 0.03), p(0.06, 0.04), p(0.0, 0.042)], 16),
                s * (hx - 0.07),
                hy + 0.03,
                hz - 0.08,
            ),
            &glass,
        );
        let amber = mat::amber(&mut md);
        md.add_mesh(hull, "", tr(rbox(0.06, 0.05, 0.02, 0.008), s * (hx + 0.08), hy - 0.04, hz - 0.095), &amber);
        let ga = [s * (hx - 0.17), hy - 0.12, hz - 0.08];
        let gb = [s * (hx - 0.17), hy + 0.12, hz - 0.11];
        let gc = [s * (hx - 0.12), hy + 0.17, hz - 0.12];
        let gd = [s * (hx + 0.12), hy + 0.17, hz - 0.12];
        let ge = [s * (hx + 0.17), hy + 0.12, hz - 0.11];
        let gf = [s * (hx + 0.17), hy - 0.12, hz - 0.08];
        for (a, b) in [(ga, gb), (gb, gc), (gc, gd), (gd, ge), (ge, gf)] {
            parts.push(pv(tube(a, b, 0.014, 0.014, 8, true)));
        }
        let (tw, _) = surf_at_x(&sa, f + 0.16, s * 0.72, false);
        md.add_mesh(hull, "", tr(rbox(0.09, 0.15, 0.16, 0.03), tw.x, tw.y - 0.02, tw.z - 0.04), &steel_p);
        md.add_mesh(hull, "", tr(rbox(0.09, 0.16, 0.14, 0.03), s * 0.78, 1.12, r + 0.04), &steel_p);
        let red = mat::red(&mut md);
        md.add_mesh(hull, "", tr(rbox(0.14, 0.12, 0.05, 0.012), s * 0.82, DECK_REAR_TOP - 0.05, r + 0.015), &red);
    }
    {
        let (mut ex, mut gd) = (Vec::new(), Vec::new());
        for s in [-1.0, 1.0] {
            for k in 0..6 {
                ex.push(tr(rbox(0.42, 0.02, 0.03, 0.006), s * 1.0, DECK + 0.006, 2.25 + k as f64 * 0.12));
            }
        }
        for k in 0..9 {
            gd.push(tr(rbox(1.05, 0.02, 0.04, 0.007), 0.0, DECK + 0.046, 1.55 + k as f64 * 0.13));
        }
        hot(&mut md, &mut heat, hull, merge_indexed(ex), &black, 1.0);
        hot(&mut md, &mut heat, hull, merge_indexed(gd), &black, 0.85);
    }
    parts.push(pv(tr(rbox(1.2, 0.04, 1.25, 0.015), 0.0, DECK + 0.02, 2.1)));
    // driver's hatch with three M27 periscopes
    let dh = md.add_group(hull, "");
    md.graph[dh].position = Vector3::new(0.0, ROOF - 0.02, DRIVER_HATCH_Z);
    md.add_mesh(
        dh,
        "",
        pv(lathe_full(
            &[p(0.25, 0.0), pc(0.33, 0.0), p(0.335, 0.03), pc(0.32, 0.05), pc(0.25, 0.05), p(0.25, 0.0)],
            28,
        )),
        &paint_m,
    );
    for a in [-0.45, 0.0, 0.45] {
        let pe = md.add_mesh(dh, "", rbox(0.16, 0.09, 0.07, 0.015), &glass);
        md.graph[pe].position = Vector3::new(m::sin(a) * 0.22, 0.035, -m::cos(a) * 0.22);
        rot(&mut md, pe, |e| e.y = -a);
        glass_in.push(pe);
    }
    let d_hatch = md.add_group(dh, "");
    md.graph[d_hatch].position = Vector3::new(0.0, 0.03, 0.0);
    md.add_mesh(
        d_hatch,
        "",
        pv(lathe_full(&[p(0.0, 0.0), pc(0.27, 0.0), p(0.27, 0.02), p(0.22, 0.035), p(0.0, 0.04)], 28)),
        &paint_m,
    );
    md.graph[d_hatch].name = "driverHatch".into();
    // rear plate details
    parts.push(pv(tr(rbox(0.28, 0.3, 0.12, 0.02), 0.62, 1.22, r + 0.05)));
    md.add_mesh(hull, "", tr(rbox(0.12, 0.12, 0.2, 0.03), 0.0, 1.05, r + 0.08), &steel_p);
    {
        let tc: Vec<BufferGeometry> = (0..5)
            .map(|k| {
                tr(
                    torus_geometry(0.2 - k as f64 * 0.012, 0.018, 6.0, 20.0, TAU),
                    0.0,
                    1.28,
                    r + 0.03 + k as f64 * 0.012,
                )
            })
            .collect();
        md.add_mesh(hull, "", merge_indexed(tc), &steel);
    }
    {
        let blocks: Vec<BufferGeometry> = (0..3)
            .map(|k| {
                let zz = f + 0.35 + k as f64 * 0.17;
                placed(
                    rbox(0.7, 0.05, 0.16, 0.012),
                    0.0,
                    glacis_y(zz) + 0.03,
                    zz,
                    -(PI / 2.0 - GLACIS_DEG * PI / 180.0),
                    0.0,
                    0.0,
                    Order::XYZ,
                )
            })
            .collect();
        md.add_mesh(hull, "", merge_indexed(blocks), &track_steel);
    }
    let hull_mesh = md.add_mesh(hull, "hullShell", merge_indexed(parts), &paint_m);
    shell.push(hull_mesh);
    // markings
    let g_rot = -(PI / 2.0 - GLACIS_DEG * PI / 180.0);
    {
        let (ap, an) = surf_at_x(&sa, f + 0.13, -0.52, false);
        let (bp, bn) = surf_at_x(&sa, f + 0.13, 0.55, false);
        let ta = stencil(&mut sn, "3-64AR", 256, 64, "#e8e4d4");
        decal_on(&mut md, &mut cv, hull, ta, 0.5, 0.125, ap, an);
        let tb = stencil(&mut sn, "B-21", 256, 64, "#e8e4d4");
        decal_on(&mut md, &mut cv, hull, tb, 0.42, 0.105, bp, bn);
    }
    let t = stencil(&mut sn, "U.S.ARMY  9A1274", 512, 64, "#1c1c18");
    decal(&mut md, &mut cv, hull, t, 0.9, 0.11, Vector3::new(0.0, glacis_y(f + 0.95) + 0.012, f + 0.95), PI, g_rot);
    {
        let t = CanvasTex {
            key: "tank.mlc60".into(),
            width: 64,
            height: 64,
            recipe: "tankmodel bridge classification disc: #d8b21c circle r 30, black 3 px ring, '60' bold 30px Arial"
                .into(),
            draw: crate::canvas::Draw::Mlc60,
        };
        let [hx, hy] = HEADLIGHT;
        decal(&mut md, &mut cv, hull, t, 0.2, 0.2, Vector3::new(hx, hy + 0.2, f + (hy - NOSE_Y) * tg - 0.2), PI, 0.0);
    }
    let t = stencil(&mut sn, "3-64AR  B-21", 512, 64, "#e8e4d4");
    decal(&mut md, &mut cv, hull, t, 0.9, 0.11, Vector3::new(0.0, 1.12, r + 0.005), 0.0, 0.0);
    // ---- running gear
    let gear_def = |s: f64| GearDef {
        x: s * ts.gauge / 2.0,
        wheels: ts.wheels.iter().map(|&z| (z, ts.wheel_r)).collect(),
        hub_y0: ts.wheel_r + ts.thick,
        arm_len: 0.48,
        arm_up: 0.14,
        arm_fwd: -1.0,
        housing_in: 0.16,
        rollers: M60_RETURN.iter().map(|&(z, y)| (z, y, 0.15)).collect(),
        idler: (ts.front.z, IDLER_Y, ts.front.r),
        sprocket: (ts.rear.z, ts.rear.y, ts.rear.r, M60_SPROCKET_TEETH),
        front_is_sprocket: false,
        pitch: ts.pitch,
        width: ts.width,
        thick: ts.thick - 0.022,
        pads: true,
        links: ts.shoes as usize,
        shocks: vec![0, 1, 5],
        disc_w: 0.12,
        disc_gap: 0.1,
    };
    let gm_ = GearMats {
        steel_p: steel_p.clone(),
        steel: steel.clone(),
        rubber: rubber.clone(),
        track_steel: track_steel.clone(),
        bright: bright.clone(),
    };
    let gear: Vec<RunningGear> =
        [-1.0, 1.0].iter().map(|&s| build_running_gear(&mut md, hull, gear_def(s), &gm_, s)).collect();
    // ---- turret (frame: ring centre)
    let turret = md.add_group(hull, "turret");
    md.graph[turret].position = v3(ring);
    let wt = weathered(seed, Some(ring), dirt * 0.7);
    let pt = |g: BufferGeometry| paint_verts(g, &wt);
    let ts_tr = track(&[
        vec![-1.42, 0.34, 0.655, 0.42],
        vec![-1.36, 0.43, 0.70, 0.22],
        vec![-1.30, 0.50, 0.735, 0.08],
        vec![-1.21, 0.62, 0.77, 0.02],
        vec![-1.12, 0.72, 0.795, 0.0],
        vec![-0.95, 0.92, 0.812, 0.0],
        vec![-0.80, 1.05, 0.805, 0.0],
        vec![-0.65, 1.15, 0.825, 0.0],
        vec![-0.50, 1.24, 0.87, 0.0],
        vec![-0.25, 1.31, 0.945, 0.0],
        vec![0.0, 1.33, 0.965, 0.0],
        vec![1.08, 1.33, 0.965, 0.0],
        vec![1.14, 1.32, 0.965, 0.30],
        vec![1.5, 1.26, 0.955, 0.35],
        vec![1.80, 1.18, 0.93, 0.37],
        vec![1.91, 1.10, 0.90, 0.38],
        vec![1.95, 1.0, 0.86, 0.42],
    ]);
    let t_nt = [[-1.42, 2.5], [-1.1, 3.5], [-0.6, 5.0], [0.0, 6.5], [1.95, 5.5]];
    let t_nb = [[-1.42, 2.5], [-1.1, 3.5], [-0.5, 6.0], [1.08, 7.0], [1.2, 4.0], [1.95, 3.0]];
    let zs_t = station_list(&[[-1.42, -0.9, 0.025], [-0.9, 1.1, 0.07], [1.1, 1.3, 0.02], [1.3, 1.95, 0.05]], &[]);
    let (turret_geo, st) = loft_geo(
        |z| {
            let v = ts_tr.eval(z);
            let (w, t, b) = (v[0], v[1], v[2]);
            StationParams {
                t,
                b,
                w,
                ym: b + (0.40 + 0.10 * smooth01(0.0, 0.3, b)) * (t - b),
                n_t: pl(&t_nt, z),
                n_b: pl(&t_nb, z),
                lean: 0.04,
                crown: 0.01,
            }
        },
        &zs_t,
        56,
        true,
        None,
    );
    let mut tparts = vec![pt(turret_geo)];
    tparts.push(pt(lathe_full(&[p(1.06, -0.04), pc(1.15, -0.04), pc(1.15, 0.04), p(1.10, 0.06)], 48)));
    for (x, z) in [(-0.95, -0.7), (0.95, -0.7), (-1.0, 1.55), (1.0, 1.55)] {
        let (q, _) = surf_at_x(&st, z, x, true);
        let mut t = torus_geometry(0.06, 0.018, 6.0, 12.0, TAU);
        t.rotate_y(PI / 2.0);
        t.translate(q.x, q.y + 0.05, q.z);
        tparts.push(pt(t));
    }
    for s in [-1.0, 1.0] {
        tparts.push(pt(tube([s * 1.37, 0.7, -0.4], [s * 1.37, 0.7, 0.9], 0.016, 0.016, 8, true)));
        for z in [-0.35, 0.25, 0.85] {
            tparts.push(pt(tube([s * 1.30, 0.7, z], [s * 1.37, 0.7, z], 0.012, 0.012, 6, true)));
        }
    }
    for s in [-1.0, 1.0] {
        tparts.push(pt(tr(rbox(0.1, 0.24, 0.62, 0.025), s * 1.37, 0.46, 0.55)));
    }
    tparts.push(pt(tr(
        lathe_full(&[p(0.3, -0.04), pc(0.38, -0.04), p(0.385, 0.03), pc(0.37, 0.06), pc(0.3, 0.06), p(0.3, -0.04)], 28),
        -0.6,
        0.965,
        0.05,
    )));
    let l_hatch = md.add_group(turret, "");
    md.graph[l_hatch].position = Vector3::new(-0.6, 1.0, 0.05);
    md.add_mesh(
        l_hatch,
        "",
        pt(lathe_full(&[p(0.0, 0.0), pc(0.31, 0.0), p(0.31, 0.025), p(0.25, 0.045), p(0.0, 0.05)], 28)),
        &paint_m,
    );
    md.graph[l_hatch].name = "loaderHatch".into();
    tparts.push(pt(tr(rbox(0.2, 0.09, 0.16, 0.025), -0.6, 0.965, -0.4)));
    md.add_mesh(turret, "", tr(rbox(0.16, 0.07, 0.02, 0.006), -0.6, 1.03, -0.485), &glass);
    // TTS sight head with its armoured doors
    let (tz0, tz1, ty0, ty1, tx, tw) = (-0.45, -0.22, 0.80, 1.03, 0.55, 0.44);
    tparts.push(pt(tr(rbox(tw, ty1 - ty0, tz1 - tz0, 0.035), tx, (ty0 + ty1) / 2.0, (tz0 + tz1) / 2.0)));
    tparts.push(pt(tr(rbox(tw + 0.04, 0.03, tz1 - tz0 + 0.04, 0.012), tx, ty1, (tz0 + tz1) / 2.0)));
    let tts_l = md.add_group(turret, "");
    let tts_r = md.add_group(turret, "");
    md.graph[tts_l].position = Vector3::new(tx - tw / 2.0 + 0.01, 0.94, tz0 - 0.005);
    md.graph[tts_r].position = Vector3::new(tx + tw / 2.0 - 0.01, 0.94, tz0 - 0.005);
    md.add_mesh(tts_l, "", pt(tr(rbox(0.2, 0.15, 0.025, 0.008), 0.1, 0.0, -0.012)), &paint_m);
    md.add_mesh(tts_r, "", pt(tr(rbox(0.2, 0.15, 0.025, 0.008), -0.1, 0.0, -0.012)), &paint_m);
    md.add_mesh(turret, "", tr(rbox(0.34, 0.12, 0.02, 0.006), tx, 0.94, tz0 - 0.002), &glass);
    {
        let mut sm = Vec::new();
        for s in [-1.0, 1.0] {
            for rr in 0..2 {
                for c in 0..3 {
                    sm.push(placed(
                        lathe_z(
                            &[
                                p(0.0, -0.11),
                                pc(0.045, -0.11),
                                pc(0.045, 0.1),
                                p(0.05, 0.11),
                                pc(0.034, 0.11),
                                pc(0.034, 0.06),
                                p(0.0, 0.06),
                            ],
                            10,
                        ),
                        s * (1.14 + c as f64 * 0.07),
                        0.58 + rr as f64 * 0.1,
                        -0.86 + c as f64 * 0.1,
                        0.35,
                        -s * 0.5,
                        0.0,
                        Order::XYZ,
                    ));
                }
            }
        }
        md.add_mesh(turret, "", merge_indexed(sm), &steel_p);
    }
    md.add_mesh(turret, "", cyl_y(0.015, 0.5, 6.0, 0.2, 1.21, 1.6), &steel);
    md.add_mesh(turret, "", cyl_y(0.04, 0.08, 8.0, 0.2, 1.48, 1.6), &steel);
    for s in [-1.0, 1.0] {
        md.add_mesh(turret, "", cyl_y(0.05, 0.12, 10.0, s * 0.95, 0.99, 1.7), &steel_p);
        let ant = md.add_mesh(turret, "", cyl_y(0.012, 2.8, 4.0, 0.0, 1.4, 0.0), &black);
        md.graph[ant].position = Vector3::new(s * 0.95, 1.04, 1.7);
        rot(&mut md, ant, |e| e.x = 0.12);
    }
    // bustle rack and the crew's kit
    let (rz0, rz1, ry0, ry1, rx) = (1.91, 2.57, 0.38, 0.98, 1.05);
    let mut rk = Vec::new();
    for x in [-rx, rx] {
        rk.push(tube([x, ry0, rz0], [x, ry0, rz1], 0.017, 0.017, 10, true));
        rk.push(tube([x, ry0, rz1], [x, ry1, rz1], 0.017, 0.017, 10, true));
        rk.push(tube([x, ry1, rz0], [x, ry1, rz1], 0.014, 0.014, 10, true));
        rk.push(tube([x, ry0, rz0 + 0.33], [x, ry1, rz0 + 0.33], 0.012, 0.012, 10, true));
    }
    rk.push(tube([-rx, ry1, rz1], [rx, ry1, rz1], 0.017, 0.017, 10, true));
    rk.push(tube([-rx, ry0, rz1], [rx, ry0, rz1], 0.017, 0.017, 10, true));
    rk.push(tube([-rx, (ry0 + ry1) / 2.0, rz1], [rx, (ry0 + ry1) / 2.0, rz1], 0.012, 0.012, 10, true));
    for k in -3..=3 {
        rk.push(tube([k as f64 * 0.3, ry0, rz1], [k as f64 * 0.3, ry1, rz1], 0.009, 0.009, 10, true));
    }
    rk.push(tr(rbox(2.1, 0.04, rz1 - rz0, 0.01), 0.0, ry0, (rz0 + rz1) / 2.0));
    md.add_mesh(turret, "", merge_indexed(rk), &steel_p);
    let kit = lm(&mut md, Some(0x3c4630), &Opts::default(), Rk::Role("fabric"));
    let duffel = lm(&mut md, Some(0x55553a), &Opts::default(), Rk::Role("fabric"));
    {
        let br: Vec<BufferGeometry> = (0..3)
            .map(|k| {
                placed(
                    lathe_full(
                        &[p(0.0, -0.31), p(0.11, -0.31), p(0.13, -0.28), p(0.13, 0.28), p(0.11, 0.31), p(0.0, 0.31)],
                        14,
                    ),
                    -0.62 + k as f64 * 0.6,
                    ry0 + 0.16,
                    2.40,
                    0.0,
                    (k as f64 - 1.0) * 0.05,
                    PI / 2.0,
                    Order::XYZ,
                )
            })
            .collect();
        md.add_mesh(turret, "", merge_indexed(br), &canvas);
    }
    {
        let dg: Vec<BufferGeometry> = [(-0.75, 0.42), (0.55, 0.5)]
            .iter()
            .map(|&(x, w)| {
                placed(
                    lathe_full(
                        &[
                            p(0.0, -w / 2.0),
                            p(0.14, -w / 2.0),
                            p(0.17, -w / 2.0 + 0.05),
                            p(0.17, w / 2.0 - 0.05),
                            p(0.14, w / 2.0),
                            p(0.0, w / 2.0),
                        ],
                        12,
                    ),
                    x,
                    ry0 + 0.2,
                    2.15,
                    PI / 2.0,
                    0.0,
                    0.0,
                    Order::XYZ,
                )
            })
            .collect();
        md.add_mesh(turret, "", merge_indexed(dg), &duffel);
    }
    {
        let cans: Vec<BufferGeometry> =
            (0..3).map(|k| tr(rbox(0.28, 0.2, 0.15, 0.015), 0.05 + (k as f64 - 1.0) * 0.3, ry0 + 0.13, 2.05)).collect();
        md.add_mesh(turret, "", merge_indexed(cans), &kit);
    }
    let water = lm(&mut md, Some(0x3e4a2e), &Opts::default(), Rk::Role("flat"));
    md.add_mesh(turret, "", tr(rbox(0.17, 0.46, 0.33, 0.025), 0.85, ry0 + 0.26, 2.38), &water);
    {
        let mut tarp = tr(rbox(1.5, 0.12, 0.5, 0.05), -0.15, ry1 - 0.08, 2.3);
        tarp.rotate_z(0.03);
        md.add_mesh(turret, "", tarp, &canvas);
    }
    let turret_shell = md.add_mesh(turret, "turretShell", merge_indexed(tparts), &paint_m);
    shell.push(turret_shell);
    for s in [-1.0, 1.0] {
        let (qp, qn) = surf_at_y(&st, 1.3, 0.52, s);
        let t = CanvasTex {
            key: format!("tank.stencil.B21.{s}"),
            width: 256,
            height: 96,
            recipe: "tankmodel stencil: \"B21\" #e2ddc8, bold 80px Courier New".into(),
            draw: crate::canvas::Draw::TankStencil {
                text: "B21".into(),
                color: "#e2ddc8".into(),
                font: "bold 80px \"Courier New\", monospace".into(),
            },
        };
        decal_on(&mut md, &mut cv, turret, t, 0.5, 0.18, qp, qn);
    }
    // ---- M19 cupola with the M85
    let ce = tank::COMMANDER_EYE_T;
    let cupola = md.add_group(turret, "cupola");
    md.graph[cupola].position = Vector3::new(ce[0], 0.955, ce[2]);
    let mut cp = vec![pt(lathe_full(
        &[
            p(0.0, 0.0),
            pc(0.60, 0.0),
            p(0.618, 0.02),
            pc(0.618, 0.16),
            pc(0.59, 0.19),
            p(0.385, 0.38),
            p(0.36, 0.40),
            pc(0.335, 0.412),
            pc(0.30, 0.412),
            pc(0.30, 0.395),
            p(0.0, 0.395),
        ],
        40,
    ))];
    let mut vbs = Vec::new();
    for k in 0..8 {
        let a = k as f64 / 8.0 * TAU + PI / 8.0;
        let (rr, y) = (0.495, 0.28);
        cp.push(pt(placed(
            rbox(0.17, 0.1, 0.06, 0.015),
            m::sin(a) * rr,
            y,
            -m::cos(a) * rr,
            0.82,
            -a,
            0.0,
            Order::YXZ,
        )));
        vbs.push(placed(
            rbox(0.13, 0.065, 0.02, 0.005),
            m::sin(a) * (rr + 0.02),
            y + 0.022,
            -m::cos(a) * (rr + 0.02),
            0.82,
            -a,
            0.0,
            Order::YXZ,
        ));
    }
    cp.push(pt(tr(rbox(0.36, 0.1, 0.12, 0.03), 0.0, 0.43, 0.33)));
    cp.push(pt(tr(rbox(0.22, 0.17, 0.2, 0.035), 0.04, 0.48, -0.19)));
    md.add_mesh(cupola, "", merge_indexed(cp), &paint_m);
    let vbm = md.add_mesh(cupola, "", merge_indexed(vbs), &glass);
    glass_in.push(vbm);
    md.add_mesh(cupola, "", tr(rbox(0.16, 0.07, 0.02, 0.006), 0.04, 0.50, -0.291), &glass);
    let c_hatch = md.add_group(cupola, "");
    md.graph[c_hatch].position = Vector3::new(0.0, 0.42, 0.3);
    md.add_mesh(
        c_hatch,
        "",
        pt(tr(
            lathe_full(&[p(0.0, 0.0), pc(0.31, 0.0), p(0.31, 0.03), p(0.24, 0.06), p(0.0, 0.068)], 28),
            0.0,
            0.0,
            -0.3,
        )),
        &paint_m,
    );
    md.graph[c_hatch].name = "cupolaHatch".into();
    let mg50 = md.add_group(cupola, "");
    md.graph[mg50].position = Vector3::new(-0.17, 0.27, -0.52);
    md.add_mesh(mg50, "", pt(tr(rbox(0.30, 0.42, 0.36, 0.05), 0.0, -0.06, 0.02)), &paint_m);
    let m85 = mggeo::build_m85(&mut md, mg50, &GunMats { metal: black.clone(), dark: Some(steel.clone()), can: None });
    // ---- gun: shield, canvas cover, bellows boot, the M68 tube, searchlight, coax
    let gun = md.add_group(turret, "gun");
    md.graph[gun].position = Vector3::new(trunnion[0] - ring[0], trunnion[1] - ring[1], trunnion[2] - ring[2]);
    md.add_mesh(
        gun,
        "",
        merge_indexed(vec![
            pt(tr(rbox(0.84, 0.74, 0.26, 0.07), 0.0, 0.07, -0.13)),
            pt(tr(rbox(0.64, 0.52, 0.06, 0.03), 0.0, 0.1, -0.27)),
        ]),
        &paint_m,
    );
    {
        let cv_w = [[-0.35, 0.40], [-0.32, 0.46], [-0.15, 0.48], [0.30, 0.50]];
        let cv_t = [[-0.35, 0.40], [-0.32, 0.45], [-0.1, 0.47], [0.30, 0.45]];
        let cv_b = [[-0.35, -0.20], [-0.32, -0.23], [-0.1, -0.24], [0.30, -0.24]];
        let (g, _) = loft_geo(
            |z| StationParams {
                t: pl(&cv_t, z),
                b: pl(&cv_b, z),
                w: pl(&cv_w, z),
                ym: 0.06,
                n_t: 6.0,
                n_b: 5.0,
                lean: 0.06,
                crown: 0.0,
            },
            &station_list(&[[-0.35, -0.29, 0.01], [-0.29, 0.30, 0.06]], &[]),
            32,
            true,
            None,
        );
        md.add_mesh(gun, "", g, &canvas);
    }
    {
        let bp: Vec<Prof> = (0..=14)
            .map(|k| {
                let t = k as f64 / 14.0;
                p(0.215 - 0.075 * t + 0.012 * m::cos(k as f64 * PI), 0.30 * t)
            })
            .collect();
        md.add_mesh(gun, "", tr(lathe_z(&bp, 20), 0.0, 0.0, -0.30), &canvas);
    }
    let recoil = md.add_group(gun, "");
    let l = muzzle_fwd;
    {
        let mut pr: Vec<Prof> =
            vec![p(0.0, 0.55), pc(0.125, 0.55), p(0.122, 0.68), p(0.113, 1.05), pc(0.106, 1.62), pc(0.098, 1.64)];
        let band = |pr: &mut Vec<Prof>, d: f64| {
            pr.extend([pc(0.098, d - 0.03), p(0.107, d - 0.018), p(0.107, d + 0.018), pc(0.098, d + 0.03)])
        };
        band(&mut pr, 1.82);
        band(&mut pr, 2.16);
        let (e0, e1) = (l - 1.90, l - 1.20);
        pr.extend([
            pc(0.098, e0 - 0.02),
            p(0.112, e0),
            p(0.13, e0 + 0.06),
            p(0.132, (e0 + e1) / 2.0),
            p(0.13, e1 - 0.06),
            p(0.112, e1),
            pc(0.098, e1 + 0.02),
        ]);
        band(&mut pr, l - 0.85);
        band(&mut pr, l - 0.45);
        pr.extend([pc(0.098, l - 0.12), pc(0.09, l - 0.11), pc(0.088, l), pc(0.055, l), p(0.055, l - 0.2)]);
        let tube_g = paint_verts(lathe_z(&pr, 22), |c, _n| camo_color(c.x, c.y + 3.0, c.z, seed).lerp(dust(), 0.15));
        md.add_mesh(recoil, "", tube_g, &paint_m);
    }
    md.add_mesh(recoil, "", cyl_z(0.055, 0.02, 14.0, 0.0, 0.0, -l + 0.19), &black);
    let searchlight = md.add_group(gun, "");
    md.graph[searchlight].position = Vector3::new(0.0, 0.49, -0.92);
    md.add_mesh(
        searchlight,
        "",
        merge_indexed(vec![
            pt(rbox(0.46, 0.39, 0.67, 0.07)),
            pt(tr(
                lathe_z(&[p(0.17, 0.0), pc(0.215, 0.0), pc(0.215, 0.05), p(0.19, 0.06), p(0.17, 0.06)], 28),
                0.0,
                0.0,
                -0.32,
            )),
        ]),
        &paint_m,
    );
    md.add_mesh(
        searchlight,
        "",
        merge_indexed([-1.0, 1.0].iter().map(|&s| tr(rbox(0.05, 0.3, 0.34, 0.012), s * 0.17, -0.32, 0.22)).collect()),
        &steel_p,
    );
    md.add_mesh(searchlight, "", tr(rbox(0.1, 0.1, 0.12, 0.02), 0.2, 0.22, 0.2), &black);
    let lens_m = mat::lamp(&mut md);
    let lens = md.add_mesh(searchlight, "", cyl_z(0.18, 0.03, 24.0, 0.0, 0.0, -0.36), &lens_m);
    let sl_door = md.add_mesh(searchlight, "", pt(tr(rbox(0.42, 0.36, 0.03, 0.012), 0.0, 0.0, -0.385)), &paint_m);
    let coax =
        mggeo::build_coax_port(&mut md, gun, &GunMats { metal: black.clone(), dark: Some(steel.clone()), can: None });
    md.graph[coax.group].position = Vector3::new(0.28, -0.05, -0.30);
    let mut api = Tank {
        model: md,
        hull,
        turret,
        gun,
        recoil,
        cupola,
        mg50,
        gear,
        shell,
        glass_in,
        hatch_driver: d_hatch,
        hatch_loader: l_hatch,
        hatch_cupola: c_hatch,
        tts: [tts_l, tts_r],
        searchlight,
        lens,
        sl_door,
        paint_m,
        steel,
        steel_p,
        track_steel,
        rubber,
        lens_m,
        m85_muzzle: m85.muzzle,
        coax_muzzle: coax.muzzle,
        heat,
        canvases: cv,
    };
    api.animate(&TankLook::default());
    api
}

impl Tank {
    /// `setInside(v)`: the vision-device glass hidden when a crewman looks out through it.
    pub fn set_inside(&mut self, v: bool) {
        for &g in &self.glass_in {
            self.model.graph[g].visible = !v;
        }
    }

    /// `animate(s)`: both running gears (travel, track position, a thrown track hidden), turret azimuth, gun
    /// elevation and recoil, the cupola and its .50, the hatches, the TTS doors, the searchlight's shutter and lamp,
    /// the glass from inside.
    pub fn animate(&mut self, s: &TankLook) {
        let md = &mut self.model;
        for i in 0..2 {
            let tv = s.travel.as_ref().map(|t| t[i].clone());
            let tp = s.track_pos.map_or(0.0, |t| t[i]);
            self.gear[i].update(md, tv.as_deref(), tp);
            self.gear[i].set_track(md, !s.thrown[i]);
        }
        rot(md, self.turret, |e| e.y = s.az);
        rot(md, self.gun, |e| e.x = s.el);
        md.graph[self.recoil].position.z = s.recoil;
        rot(md, self.cupola, |e| e.y = s.cup_az);
        rot(md, self.mg50, |e| e.x = s.mg_el);
        md.graph[self.hatch_driver].position.x = s.hatch_driver * 0.5;
        md.graph[self.hatch_driver].position.y = 0.03 + s.hatch_driver * 0.08;
        rot(md, self.hatch_loader, |e| e.z = -s.hatch_loader * 1.9);
        rot(md, self.hatch_cupola, |e| e.x = s.hatch_cupola * 1.7);
        let tts = s.tts.unwrap_or(1.0);
        rot(md, self.tts[0], |e| e.y = -tts * 1.6);
        rot(md, self.tts[1], |e| e.y = tts * 1.6);
        #[allow(clippy::neg_cmp_op_on_partial_ord)] // !(s.light > 0): true for NaN, as in the JS
        let shut = !(s.light > 0.0);
        md.graph[self.sl_door].visible = shut;
        let e = if s.light > 0.0 { 1.0 } else { 0.0 };
        md.material_mut(&self.lens_m).unwrap().emissive = Color { r: e, g: e, b: e };
        for &g in &self.glass_in {
            md.graph[g].visible = !s.inside;
        }
    }
}
