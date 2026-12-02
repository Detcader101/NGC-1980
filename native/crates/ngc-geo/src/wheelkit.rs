//! The geometry half of `game/js/units/wheeled/modelkit.js` (the wheeled vehicles' model kit): the primitives with
//! their transforms (`box`, `cylX / Y / Z`, `sphere`, `rod`, `tube`), the profile extrusions (`extrudeX / Y / Z`), the
//! winding fix, `loft`, `mirrorX`, `merge`, the wear colours (`wear`, `plainColor`), the per-material `builder` and
//! `wheelGeo`. Materials, decals, canvases, the animation helpers and `charModel` are the renderer's.

use crate::attribute::{Array, BufferAttribute};
use crate::curves::{CatmullRomCurve3, CurveType};
use crate::extrude::{ExtrudeOptions, extrude_geometry, tube_geometry};
use crate::geometry::BufferGeometry;
use crate::path::Shape;
use crate::primitives::{
    BoxParams, CylinderParams, SphereParams, box_geometry_with, cylinder_geometry_with, lathe_geometry,
    sphere_geometry_with, torus_geometry,
};
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Matrix4, Order, Quaternion, Vector2, Vector3};
use std::f64::consts::PI;

/// `PAL`: the 1980 palette (FS 595 colours).
pub mod pal {
    pub const OD: u32 = 0x4b5233;
    pub const OD_DARK: u32 = 0x3e442b;
    pub const OD_LIGHT: u32 = 0x5d6440;
    pub const CANVAS: u32 = 0x5c5b40;
    pub const CANVAS_DARK: u32 = 0x4a4934;
    pub const SEAT: u32 = 0x3f3d2c;
    pub const BLACK: u32 = 0x1b1c1a;
    pub const RUBBER: u32 = 0x1c1c1b;
    pub const TREAD: u32 = 0x232320;
    pub const STEEL: u32 = 0x55595a;
    pub const STEEL_DARK: u32 = 0x353837;
    pub const BARE: u32 = 0x8a8c88;
    pub const RUST: u32 = 0x6b4a32;
    pub const GLASS: u32 = 0x9fb8c0;
    pub const LAMP_W: u32 = 0xf2efe0;
    pub const LAMP_A: u32 = 0xe8a020;
    pub const LAMP_R: u32 = 0xb01a10;
    pub const BLACKOUT: u32 = 0x2a2620;
    pub const WHITE: u32 = 0xe8e6dc;
    pub const WOOD: u32 = 0x6e5a3a;
    pub const DASH: u32 = 0x34372a;
    pub const GAUGE: u32 = 0x101010;
    pub const CHROME: u32 = 0xc8ccd0;
    pub const TYRE_WALL: u32 = 0x262624;
    pub const INTERIOR: u32 = 0x2c2a26;
    pub const VINYL: u32 = 0x2a2725;
}

// ------------------------------------------------------------------------------------------------ primitives

/// `box(w, h, d, x, y, z, rx, ry, rz)`: an Euler (XYZ) rotation when any angle is non-zero, then the translation.
pub fn box_(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64, rx: f64, ry: f64, rz: f64) -> BufferGeometry {
    let mut g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
    let t = |v: f64| v != 0.0 && !v.is_nan();
    if t(rx) || t(ry) || t(rz) {
        g.apply_matrix4(&Matrix4::make_rotation_from_euler(Euler::new(rx, ry, rz, Order::XYZ)));
    }
    g.translate(x, y, z);
    g
}

fn cyl(r: f64, r2: f64, len: f64, seg: f64) -> BufferGeometry {
    cylinder_geometry_with(CylinderParams {
        radius_top: r2,
        radius_bottom: r,
        height: len,
        radial_segments: seg,
        ..Default::default()
    })
}

/// `cylX(r, len, x, y, z, seg = 12, r2 = r)`: r at -x, r2 at +x.
pub fn cyl_x(r: f64, len: f64, x: f64, y: f64, z: f64, seg: f64, r2: f64) -> BufferGeometry {
    let mut g = cyl(r, r2, len, seg);
    g.rotate_z(-PI / 2.0);
    g.translate(x, y, z);
    g
}

/// `cylY(r, len, x, y, z, seg = 12, r2 = r)`.
pub fn cyl_y(r: f64, len: f64, x: f64, y: f64, z: f64, seg: f64, r2: f64) -> BufferGeometry {
    let mut g = cyl(r, r2, len, seg);
    g.translate(x, y, z);
    g
}

/// `cylZ(r, len, x, y, z, seg = 12, r2 = r)`.
pub fn cyl_z(r: f64, len: f64, x: f64, y: f64, z: f64, seg: f64, r2: f64) -> BufferGeometry {
    let mut g = cyl(r, r2, len, seg);
    g.rotate_x(PI / 2.0);
    g.translate(x, y, z);
    g
}

/// `sphere(r, x, y, z, ws = 10, hs = 7)`.
pub fn sphere(r: f64, x: f64, y: f64, z: f64, ws: f64, hs: f64) -> BufferGeometry {
    let mut g =
        sphere_geometry_with(SphereParams { radius: r, width_segments: ws, height_segments: hs, ..Default::default() });
    g.translate(x, y, z);
    g
}

/// `rod(a, b, w, seg = 0)`: a square bar (or a round one with `seg` sides) between two points.
pub fn rod(a: Vector3, b: Vector3, w: f64, seg: f64) -> BufferGeometry {
    let d = b.sub(a);
    let l = d.length();
    let mut g = if seg != 0.0 && !seg.is_nan() {
        let mut g = cyl(w / 2.0, w / 2.0, l, seg);
        g.rotate_x(PI / 2.0);
        g
    } else {
        box_geometry_with(BoxParams { width: w, height: w, depth: l, ..Default::default() })
    };
    let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), d.normalize());
    g.apply_matrix4(&Matrix4::compose(a.add(b).multiply_scalar(0.5), q, Vector3::ONE));
    g
}

/// `tube(pts, r, seg = 12, rad = 6, closed = false)`: a Catmull-Rom (tension 0.2) tube.
pub fn tube(pts: &[Vector3], r: f64, seg: usize, rad: usize, closed: bool) -> BufferGeometry {
    let c = CatmullRomCurve3::new(pts.to_vec(), closed, CurveType::CatmullRom, 0.2);
    tube_geometry(&c, seg, r, rad, closed)
}

fn extrude_plain(pts: &[[f64; 2]], depth: f64) -> BufferGeometry {
    let sh = Shape::from_points(&pts.iter().map(|p| Vector2::new(p[0], p[1])).collect::<Vec<_>>());
    extrude_geometry(&[&sh], &ExtrudeOptions { depth, bevel_enabled: false, curve_segments: 3, ..Default::default() })
}

/// `extrudeX(profile, x0, x1)`: a side profile [[z, y], ...] extruded across x.
pub fn extrude_x(profile: &[[f64; 2]], x0: f64, x1: f64) -> BufferGeometry {
    let mut g = extrude_plain(profile, x1 - x0);
    let p = g.attribute_mut("position").unwrap();
    for i in 0..p.count() {
        let (sx, sy, sz) = (p.get_x(i), p.get_y(i), p.get_z(i));
        p.set_xyz(i, x0 + sz, sy, sx);
    }
    g.compute_vertex_normals();
    fix_winding(g)
}

/// `extrudeY(outline, y0, y1)`: a plan outline [[x, z], ...] extruded up.
pub fn extrude_y(outline: &[[f64; 2]], y0: f64, y1: f64) -> BufferGeometry {
    let mut g = extrude_plain(outline, y1 - y0);
    let p = g.attribute_mut("position").unwrap();
    for i in 0..p.count() {
        let (sx, sy, sz) = (p.get_x(i), p.get_y(i), p.get_z(i));
        p.set_xyz(i, sx, y0 + sz, sy);
    }
    g.compute_vertex_normals();
    fix_winding(g)
}

/// `extrudeZ(outline, z0, z1)`: a front outline [[x, y], ...] extruded along z.
pub fn extrude_z(outline: &[[f64; 2]], z0: f64, z1: f64) -> BufferGeometry {
    let mut g = extrude_plain(outline, z1 - z0);
    g.translate(0.0, 0.0, z0);
    fix_winding(g)
}

/// `fixWinding(g)`: non-indexed, every triangle flipped when the signed volume is negative, normals recomputed.
pub fn fix_winding(g: BufferGeometry) -> BufferGeometry {
    let mut g = if g.index.is_some() { g.to_non_indexed() } else { g };
    {
        let Array::F32(p) = &mut g.attribute_mut("position").unwrap().array else {
            panic!("fixWinding: positions are not Float32")
        };
        let mut vol = 0.0;
        let f = |k: usize| p[k] as f64;
        let mut i = 0;
        while i < p.len() {
            vol += f(i) * (f(i + 4) * f(i + 8) - f(i + 5) * f(i + 7))
                - f(i + 1) * (f(i + 3) * f(i + 8) - f(i + 5) * f(i + 6))
                + f(i + 2) * (f(i + 3) * f(i + 7) - f(i + 4) * f(i + 6));
            i += 9;
        }
        if vol < 0.0 {
            let mut i = 0;
            while i < p.len() {
                for k in 0..3 {
                    p.swap(i + 3 + k, i + 6 + k);
                }
                i += 9;
            }
        }
    }
    g.compute_vertex_normals();
    g
}

/// `loft(rings, capA = false, capB = false)`.
pub fn loft(rings: &[Vec<[f64; 3]>], cap_a: bool, cap_b: bool) -> BufferGeometry {
    let mut pos: Vec<f64> = Vec::new();
    let mut put = |pts: &[[f64; 3]]| {
        for p in pts {
            pos.extend_from_slice(p);
        }
    };
    for r in 0..rings.len().saturating_sub(1) {
        for k in 0..rings[r].len().saturating_sub(1) {
            let (a, b, c, d) = (rings[r][k], rings[r][k + 1], rings[r + 1][k + 1], rings[r + 1][k]);
            put(&[a, c, b]);
            put(&[a, d, c]);
        }
    }
    let mut fan = |rr: &[[f64; 3]], front: bool| {
        let len = rr.len() as f64;
        let mut c = [0.0; 3];
        for p in rr {
            c = [c[0] + p[0] / len, c[1] + p[1] / len, c[2] + p[2] / len];
        }
        for k in 0..rr.len().saturating_sub(1) {
            if front {
                put(&[rr[k], rr[k + 1], c]);
            } else {
                put(&[rr[k], c, rr[k + 1]]);
            }
        }
    };
    if cap_a {
        fan(&rings[0], true);
    }
    if cap_b {
        fan(&rings[rings.len() - 1], false);
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.compute_vertex_normals();
    fix_winding(g)
}

/// `mirrorX(g)`: mirrored across x = 0, still facing out.
pub fn mirror_x(g: &BufferGeometry) -> BufferGeometry {
    let mut c = g.clone();
    c.apply_matrix4(&Matrix4::make_scale(-1.0, 1.0, 1.0));
    fix_winding(c)
}

// ------------------------------------------------------------------------------------------------ merge + wear

/// `toNI(g)`: non-indexed, position and normal only (normals computed when missing). A non-indexed input is changed
/// in place (its other attributes deleted), as in the JS.
fn to_ni(g: &mut BufferGeometry) -> BufferGeometry {
    let mut ni;
    let t: &mut BufferGeometry = if g.index.is_some() {
        ni = g.to_non_indexed();
        &mut ni
    } else {
        g
    };
    let names: Vec<String> = t.attributes().map(|(k, _)| k.to_string()).collect();
    for k in names {
        if k != "position" && k != "normal" {
            t.delete_attribute(&k);
        }
    }
    if !t.has_attribute("normal") {
        t.compute_vertex_normals();
    }
    t.clone()
}

/// `merge(geos)`: one geometry (Float32 positions and normals) from many.
pub fn merge(geos: &mut [BufferGeometry]) -> BufferGeometry {
    let list: Vec<BufferGeometry> = geos.iter_mut().map(to_ni).collect();
    let (mut pos, mut nor): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    for g in &list {
        pos.extend_from_slice(g.position().f32s());
        nor.extend_from_slice(g.attribute("normal").unwrap().f32s());
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f32(nor, 3));
    g
}

/// `new THREE.Color(hex)` in the linear working space: (r, g, b).
pub fn color_hex(hex: f64) -> [f64; 3] {
    let t = m::to_int32(hex.floor());
    let c = |v: i32| {
        let t = v as f64 / 255.0;
        if t < 0.04045 { 0.0773993808 * t } else { m::pow(0.9478672986 * t + 0.0521327014, 2.4) }
    };
    [c((t >> 16) & 255), c((t >> 8) & 255), c(t & 255)]
}

/// `hash3(x, y, z)`.
pub fn hash3(x: f64, y: f64, z: f64) -> f64 {
    let s = m::sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453;
    s - s.floor()
}

/// `wear`'s options (`w`), JS defaults by [`Default`].
#[derive(Clone, Copy, Debug)]
pub struct Wear {
    pub dust: f64,
    pub mud: f64,
    pub grime: f64,
    pub dust_color: f64,
    pub mud_color: f64,
    pub y_dust: f64,
    pub y_mud: f64,
}

impl Default for Wear {
    fn default() -> Self {
        Wear {
            dust: 0.5,
            mud: 0.3,
            grime: 0.25,
            dust_color: 0x9a8a68 as f64,
            mud_color: 0x4a3c2a as f64,
            y_dust: 0.9,
            y_mud: 0.35,
        }
    }
}

/// `wear(g, base, w)`: vertex colours for dust, mud and grime (a `color` attribute, Float32).
pub fn wear(g: &mut BufferGeometry, base: f64, w: &Wear) {
    let p = g.position();
    let nrm = g.attribute("normal").expect("wear: no normals");
    let n = p.count();
    let mut col = vec![0f32; n * 3];
    let bc = color_hex(base);
    let dc = color_hex(w.dust_color);
    let mc = color_hex(w.mud_color);
    let (dust, mud, grime, yd, ym) = (w.dust, w.mud, w.grime, w.y_dust, w.y_mud);
    let r = [dc[0] / m::max(0.02, bc[0]), dc[1] / m::max(0.02, bc[1]), dc[2] / m::max(0.02, bc[2])];
    let mm = [mc[0] / m::max(0.02, bc[0]), mc[1] / m::max(0.02, bc[1]), mc[2] / m::max(0.02, bc[2])];
    for i in 0..n {
        let (x, y, z, ny) = (p.get_x(i), p.get_y(i), p.get_z(i), nrm.get_y(i));
        let nz = hash3((x * 6.0).floor(), (y * 6.0).floor(), (z * 6.0).floor());
        let nz2 = hash3((x * 2.3).floor() + 7.0, (y * 2.3).floor(), (z * 2.3).floor());
        let mut kd = dust
            * m::max(m::pow(m::max(0.0, 1.0 - y / yd), 1.5), if ny > 0.7 { 0.35 * ny } else { 0.0 })
            * (0.6 + 0.6 * nz2);
        let mut km = mud * m::pow(m::max(0.0, 1.0 - y / ym), 1.2) * (0.5 + 0.8 * nz);
        kd = m::min(0.85, kd);
        km = m::min(0.9, km);
        let gr = 1.0 - grime * 0.18 * (nz - 0.5) * 2.0;
        for c in 0..3 {
            col[i * 3 + c] = (((1.0 - kd) + kd * r[c]) * ((1.0 - km) + km * mm[c]) * gr) as f32;
        }
    }
    g.set_attribute("color", BufferAttribute::from_f32(col, 3));
}

/// `plainColor(g)`: an all-ones colour attribute.
pub fn plain_color(g: &mut BufferGeometry) {
    let n = g.vertex_count();
    g.set_attribute("color", BufferAttribute::from_f32(vec![1.0; n * 3], 3));
}

/// What `builder` needs of a material: an identity, its colour, `vertexColors`, `userData.noWear`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildMat {
    pub id: usize,
    pub color: u32,
    pub vertex_colors: bool,
    pub no_wear: bool,
}

/// `builder(wearOpts)`: static parts collected per material (in first-use order), merged with wear on `build`.
#[derive(Default)]
pub struct Builder {
    map: Vec<(BuildMat, Vec<BufferGeometry>)>,
    pub wear: Option<Wear>,
}

impl Builder {
    /// `builder(wearOpts)`: `None` = `false` (no wear: plain colours).
    pub fn new(wear: Option<Wear>) -> Self {
        Builder { map: Vec::new(), wear }
    }

    /// `add(geo, m)`.
    pub fn add(&mut self, geo: BufferGeometry, mt: BuildMat) {
        if let Some(e) = self.map.iter_mut().find(|e| e.0.id == mt.id) {
            e.1.push(geo);
        } else {
            self.map.push((mt, vec![geo]));
        }
    }

    /// `build(parent, name, wo)`: one merged geometry per material, in insertion order; the map is cleared.
    pub fn build(&mut self) -> Vec<(BuildMat, BufferGeometry)> {
        let mut out = Vec::new();
        for (mt, mut geos) in std::mem::take(&mut self.map) {
            let mut g = merge(&mut geos);
            if mt.vertex_colors {
                match self.wear {
                    Some(w) if !mt.no_wear => wear(&mut g, mt.color as f64, &w),
                    _ => plain_color(&mut g),
                }
            }
            out.push((mt, g));
        }
        out
    }
}

// ------------------------------------------------------------------------------------------------ wheels

/// `wheelGeo`'s options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelOpts<'a> {
    pub r: f64,
    pub w: f64,
    /// 'mil' | 'truck' | 'car' | 'beetle' | 'lr'
    pub rim: &'a str,
    /// 'ndt' | 'road' | 'xc'
    pub tread: &'a str,
    /// default r * 0.55
    pub rim_r: Option<f64>,
    pub studs: usize,
    pub seg: f64,
}

impl Default for WheelOpts<'_> {
    fn default() -> Self {
        WheelOpts { r: 0.45, w: 0.3, rim: "mil", tread: "ndt", rim_r: None, studs: 6, seg: 22.0 }
    }
}

/// `wheelGeo({ r, w, rim, tread, rimR, studs, seg })`: (tyre, rim) at the origin, axle along x, outer face +x.
pub fn wheel_geo(o: &WheelOpts) -> (BufferGeometry, BufferGeometry) {
    let (r, w, rim, tread, seg) = (o.r, o.w, o.rim, o.tread, o.seg);
    let rim_r = o.rim_r.unwrap_or(r * 0.55);
    let mut tyre: Vec<BufferGeometry> = Vec::new();
    let mut rim_g: Vec<BufferGeometry> = Vec::new();
    let hw = w / 2.0;
    let rr = rim_r;
    let sec = [
        [rr, -hw * 0.82],
        [rr + (r - rr) * 0.35, -hw * 1.0],
        [r - 0.035, -hw * 0.98],
        [r - 0.012, -hw * 0.8],
        [r - 0.012, hw * 0.8],
        [r - 0.035, hw * 0.98],
        [rr + (r - rr) * 0.35, hw * 1.0],
        [rr, hw * 0.82],
    ];
    let prof: Vec<Vector2> = sec.iter().map(|p| Vector2::new(p[0], p[1])).collect();
    let mut lathe = lathe_geometry(&prof, seg, 0.0, 2.0 * PI);
    lathe.rotate_z(-PI / 2.0);
    tyre.push(lathe);
    let nb = if tread == "road" { 0.0 } else { m::round(seg * 1.0) };
    let depth = if tread == "ndt" { 0.022 } else { 0.016 };
    let mut i = 0.0;
    while i < nb {
        let a = (i / nb) * PI * 2.0;
        for s in [-1.0, 1.0] {
            let bw = w * 0.36;
            let bl = 2.0 * PI * r / nb * 0.42;
            let mut g = box_geometry_with(BoxParams { width: bw, height: depth, depth: bl, ..Default::default() });
            g.rotate_y(s * if tread == "ndt" { 0.5 } else { 0.25 });
            let aa = a + if s > 0.0 { PI / nb } else { 0.0 };
            g.translate(s * w * 0.22, r - 0.012 + depth / 2.0 - 0.004, 0.0);
            g.rotate_x(aa);
            tyre.push(g);
        }
        i += 1.0;
    }
    if tread == "road" {
        for s in [-0.25, 0.0, 0.25] {
            let mut t = torus_geometry(r - 0.006, 0.006, 4.0, seg, 2.0 * PI);
            t.rotate_y(PI / 2.0);
            t.translate(s * w, 0.0, 0.0);
            tyre.push(t);
        }
    }
    let dish = if rim == "truck" {
        0.07
    } else if rim == "mil" {
        0.035
    } else {
        0.02
    };
    let off = hw * 0.55;
    rim_g.push(cyl_x(rr * 1.02, w * 0.75, 0.0, 0.0, 0.0, seg, rr * 1.02));
    rim_g.push(cyl_x(rr * 0.98, 0.012, off - dish, 0.0, 0.0, seg, rr * 0.98));
    if rim == "mil" || rim == "truck" {
        let mut t = torus_geometry(rr * 0.98, 0.012, 4.0, seg, 2.0 * PI);
        t.rotate_y(PI / 2.0);
        t.translate(off, 0.0, 0.0);
        rim_g.push(t);
        rim_g.push(cyl_x(rr * 0.42, 0.06, off - dish + 0.03, 0.0, 0.0, 10.0, rr * 0.42));
        rim_g.push(cyl_x(rr * 0.22, 0.05, off - dish + 0.06, 0.0, 0.0, 8.0, rr * 0.22));
        let ns = if rim == "truck" { 10 } else { o.studs };
        for i in 0..ns {
            let a = i as f64 / ns as f64 * PI * 2.0;
            rim_g.push(cyl_x(
                0.012,
                0.03,
                off - dish + 0.025,
                m::cos(a) * rr * 0.32,
                m::sin(a) * rr * 0.32,
                6.0,
                0.012,
            ));
        }
        for i in 0..6 {
            let a = (i as f64 + 0.5) / 6.0 * PI * 2.0;
            rim_g.push(cyl_x(
                rr * 0.11,
                0.014,
                off - dish + 0.004,
                m::cos(a) * rr * 0.68,
                m::sin(a) * rr * 0.68,
                8.0,
                rr * 0.11,
            ));
        }
    } else if rim == "beetle" {
        let mut s = sphere(rr * 0.5, off - 0.04, 0.0, 0.0, 12.0, 6.0);
        s.scale(0.35, 1.0, 1.0);
        rim_g.push(s);
        for i in 0..5 {
            let a = i as f64 / 5.0 * PI * 2.0;
            rim_g.push(cyl_x(0.012, 0.02, off - 0.01, m::cos(a) * rr * 0.62, m::sin(a) * rr * 0.62, 6.0, 0.012));
        }
    } else {
        rim_g.push(cyl_x(rr * 0.45, 0.04, off - dish + 0.02, 0.0, 0.0, 12.0, rr * 0.38));
        let k = if rim == "lr" { 5 } else { 4 };
        for i in 0..k {
            let a = i as f64 / k as f64 * PI * 2.0;
            rim_g.push(cyl_x(
                0.011,
                0.025,
                off - dish + 0.015,
                m::cos(a) * rr * 0.55,
                m::sin(a) * rr * 0.55,
                6.0,
                0.011,
            ));
        }
    }
    (merge(&mut tyre), merge(&mut rim_g))
}
