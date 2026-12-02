//! `game/js/units/runaway/rwkit.js`: the RUNAWAY ground units' kit (the LCAC is built on it). A [`RwKit`] collects
//! primitives, each with one colour, and merges them into one geometry per rigid part (body) plus one of unlit seams
//! (glow); `mat`, `mergeGeos`, the shared materials `rwMats`, and the stencil decal (its texture's name
//! [`stencil_name`], its drawing [`stencil_tex`]).

use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector2, Vector3};
use ngc_geo::gamemats::{self, DETAIL_RW, DetailSpec, Opts, Rk};
use ngc_geo::path::triangulate_shape;
use ngc_geo::primitives::{
    BoxParams, CylinderParams, SphereParams, box_geometry_with, circle_geometry, cylinder_geometry_with,
    octahedron_geometry, plane_geometry, sphere_geometry_with,
};
use ngc_geo::{Array, BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `RW`: the RUNAWAY palette.
pub mod rw {
    pub const CERAMIC: u32 = 0xd4d7d1;
    pub const CERAMIC2: u32 = 0xb7bbb5;
    pub const CERAMIC_DIRT: u32 = 0x9e9a8c;
    pub const COMPOSITE: u32 = 0x2a2e33;
    pub const COMPOSITE2: u32 = 0x3a3f45;
    pub const JOINT: u32 = 0x50565c;
    pub const METAL: u32 = 0x6f757b;
    pub const LENS_DARK: u32 = 0x0d1114;
    pub const GLYPH: u32 = 0x16191c;
    pub const SEAM: u32 = 0xbff4ff;
    pub const SEAM_WARM: u32 = 0xfff4e0;
    pub const IFF: u32 = 0x56e8ff;
    // seized modern hardware
    pub const COYOTE: u32 = 0x8b7b5c;
    pub const FDE: u32 = 0x7d6e52;
    pub const BLACK: u32 = 0x1d1e1f;
    pub const OLIVE: u32 = 0x4f5440;
    pub const TAN: u32 = 0xa89770;
}

/// `mat(x, y, z, r)`: a rotation (Euler `r`, its order or XYZ) with the position set.
pub fn mat(x: f64, y: f64, z: f64, r: Option<(f64, f64, f64, Order)>) -> Matrix4 {
    let mut m = Matrix4::IDENTITY;
    if let Some((a, b, c, o)) = r {
        m = Matrix4::make_rotation_from_euler(Euler::new(a, b, c, o));
    }
    m.set_position(Vector3::new(x, y, z))
}

/// `[rx, ry, rz]` (XYZ) for [`mat`].
pub fn r3(a: f64, b: f64, c: f64) -> Option<(f64, f64, f64, Order)> {
    Some((a, b, c, Order::XYZ))
}

/// A RUNAWAY kit: body parts and glow seams, each a coloured non-indexed geometry.
#[derive(Default)]
pub struct RwKit {
    pub parts: Vec<BufferGeometry>,
    pub glow: Vec<BufferGeometry>,
}

fn add_to(list: &mut Vec<BufferGeometry>, mut geo: BufferGeometry, color: u32, m: Option<&Matrix4>) {
    if let Some(m) = m {
        geo.apply_matrix4(m);
    }
    let mut g = if geo.index.is_some() { geo.to_non_indexed() } else { geo };
    let c = Color::from_hex(color as f64);
    let n = g.position().count();
    let mut col = vec![0f32; n * 3];
    for i in 0..n {
        col[i * 3] = c.r as f32;
        col[i * 3 + 1] = c.g as f32;
        col[i * 3 + 2] = c.b as f32;
    }
    g.set_attribute("color", BufferAttribute::new(Array::F32(col), 3, false));
    if g.has_attribute("uv") {
        g.delete_attribute("uv");
    }
    list.push(g);
}

impl RwKit {
    pub fn new() -> RwKit {
        RwKit::default()
    }

    /// `add(geo, color, m)`
    pub fn add(&mut self, geo: BufferGeometry, color: u32, m: Option<&Matrix4>) -> &mut Self {
        add_to(&mut self.parts, geo, color, m);
        self
    }

    /// `seam(geo, m)`: a glow part (white: the glow material carries the colour).
    pub fn seam(&mut self, geo: BufferGeometry, m: Option<&Matrix4>) -> &mut Self {
        add_to(&mut self.glow, geo, 0xffffff, m);
        self
    }

    /// `box(w, h, d, x, y, z, color, r)`
    #[allow(clippy::too_many_arguments)]
    pub fn bx(
        &mut self,
        w: f64,
        h: f64,
        d: f64,
        x: f64,
        y: f64,
        z: f64,
        color: u32,
        r: Option<(f64, f64, f64, Order)>,
    ) -> &mut Self {
        let g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
        self.add(g, color, Some(&mat(x, y, z, r)))
    }

    /// `taper(w0, d0, w1, d1, h, x, y, z, color, r, sx = 0, sz = 0)`: a box tapering from w0 x d0 at y 0 to w1 x d1 at y h.
    #[allow(clippy::too_many_arguments)]
    pub fn taper(
        &mut self,
        w0: f64,
        d0: f64,
        w1: f64,
        d1: f64,
        h: f64,
        x: f64,
        y: f64,
        z: f64,
        color: u32,
        r: Option<(f64, f64, f64, Order)>,
        sx: f64,
        sz: f64,
    ) -> &mut Self {
        let mut g = box_geometry_with(BoxParams { width: 1.0, height: 1.0, depth: 1.0, ..Default::default() });
        g.translate(0.0, 0.5, 0.0);
        let p = g.attribute_mut("position").unwrap();
        for i in 0..p.count() {
            let t = p.get_y(i);
            let (px, pz) = (p.get_x(i), p.get_z(i));
            p.set_xyz(i, px * (w0 + (w1 - w0) * t) + sx * t, t * h, pz * (d0 + (d1 - d0) * t) + sz * t);
        }
        self.add(g, color, Some(&mat(x, y, z, r)))
    }

    /// `prism(plan, y0, h, color, topScale = 1, m)`: a vertical prism from a plan polygon.
    pub fn prism(
        &mut self,
        plan: &[[f64; 2]],
        y0: f64,
        h: f64,
        color: u32,
        top_scale: f64,
        m: Option<&Matrix4>,
    ) -> &mut Self {
        let n0 = plan.len() as f64;
        let cx = plan.iter().fold(0.0, |s, p| s + p[0]) / n0;
        let cz = plan.iter().fold(0.0, |s, p| s + p[1]) / n0;
        let mut area = 0.0;
        for (i, p) in plan.iter().enumerate() {
            let q = plan[(i + 1) % plan.len()];
            area += p[0] * q[1] - q[0] * p[1];
        }
        let pp: Vec<[f64; 2]> = if area < 0.0 { plan.iter().rev().copied().collect() } else { plan.to_vec() };
        let n = pp.len();
        let bot: Vec<[f64; 3]> = pp.iter().map(|&[x, z]| [x, y0, z]).collect();
        let top: Vec<[f64; 3]> =
            pp.iter().map(|&[x, z]| [cx + (x - cx) * top_scale, y0 + h, cz + (z - cz) * top_scale]).collect();
        let mut contour: Vec<Vector2> = pp.iter().map(|&[x, z]| Vector2::new(x, z)).collect();
        let tris = triangulate_shape(&mut contour, &mut []);
        let mut pos: Vec<f64> = Vec::new();
        let mut tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
            pos.extend_from_slice(&a);
            pos.extend_from_slice(&b);
            pos.extend_from_slice(&c);
        };
        for [a, b, c] in tris {
            tri(top[a], top[c], top[b]);
            tri(bot[a], bot[b], bot[c]);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            tri(bot[i], top[i], top[j]);
            tri(bot[i], top[j], bot[j]);
        }
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        g.compute_vertex_normals();
        self.add(g, color, m)
    }

    /// `cyl(r0, r1, len, seg, x, y, z, color, r)`: along y, r0 at -y.
    #[allow(clippy::too_many_arguments)]
    pub fn cyl(
        &mut self,
        r0: f64,
        r1: f64,
        len: f64,
        seg: f64,
        x: f64,
        y: f64,
        z: f64,
        color: u32,
        r: Option<(f64, f64, f64, Order)>,
    ) -> &mut Self {
        let g = cylinder_geometry_with(CylinderParams {
            radius_top: r1,
            radius_bottom: r0,
            height: len,
            radial_segments: seg,
            ..Default::default()
        });
        self.add(g, color, Some(&mat(x, y, z, r)))
    }

    /// `sphere(rad, x, y, z, color, sx, sy, sz, ws = 8, hs = 6)`
    #[allow(clippy::too_many_arguments)]
    pub fn sphere(
        &mut self,
        rad: f64,
        x: f64,
        y: f64,
        z: f64,
        color: u32,
        sx: f64,
        sy: f64,
        sz: f64,
        ws: f64,
        hs: f64,
    ) -> &mut Self {
        let mut g = sphere_geometry_with(SphereParams {
            radius: rad,
            width_segments: ws,
            height_segments: hs,
            ..Default::default()
        });
        g.scale(sx, sy, sz);
        self.add(g, color, Some(&mat(x, y, z, None)))
    }

    /// `oct(rad, x, y, z, color, sx, sy, sz, r)`
    #[allow(clippy::too_many_arguments)]
    pub fn oct(
        &mut self,
        rad: f64,
        x: f64,
        y: f64,
        z: f64,
        color: u32,
        sx: f64,
        sy: f64,
        sz: f64,
        r: Option<(f64, f64, f64, Order)>,
    ) -> &mut Self {
        let mut g = octahedron_geometry(rad, 0);
        g.scale(sx, sy, sz);
        self.add(g, color, Some(&mat(x, y, z, r)))
    }

    /// `strip(a, b, w = 0.012, t = 0.006)`: a glowing seam from a to b.
    pub fn strip(&mut self, a: [f64; 3], b: [f64; 3], w: f64, t: f64) -> &mut Self {
        let av = Vector3::new(a[0], a[1], a[2]);
        let bv = Vector3::new(b[0], b[1], b[2]);
        let d = bv.sub(av);
        let l = d.length();
        let m = Matrix4::compose(
            av.add(bv).multiply_scalar(0.5),
            Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize()),
            Vector3::new(1.0, 1.0, 1.0),
        );
        self.seam(box_geometry_with(BoxParams { width: w, height: l, depth: t, ..Default::default() }), Some(&m))
    }

    /// `glowBox(w, h, d, x, y, z, r)`
    #[allow(clippy::too_many_arguments)]
    pub fn glow_box(
        &mut self,
        w: f64,
        h: f64,
        d: f64,
        x: f64,
        y: f64,
        z: f64,
        r: Option<(f64, f64, f64, Order)>,
    ) -> &mut Self {
        let g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
        self.seam(g, Some(&mat(x, y, z, r)))
    }

    /// `glowDisc(rad, x, y, z, r, seg = 10)`
    pub fn glow_disc(
        &mut self,
        rad: f64,
        x: f64,
        y: f64,
        z: f64,
        r: Option<(f64, f64, f64, Order)>,
        seg: f64,
    ) -> &mut Self {
        self.seam(circle_geometry(rad, seg, 0.0, PI * 2.0), Some(&mat(x, y, z, r)))
    }

    /// `build(bodyMat, glowMat, name)`: a group named `name` with up to two meshes (`<name>Body`, `<name>Glow`) in `md`.
    pub fn build(&self, md: &mut Model, parent: ObjId, body_key: &str, glow_key: &str, name: &str) -> ObjId {
        let g = md.add_group(parent, name);
        if !self.parts.is_empty() {
            md.add_mesh(g, &format!("{name}Body"), merge_geos(&self.parts), body_key);
        }
        if !self.glow.is_empty() {
            md.add_mesh(g, &format!("{name}Glow"), merge_geos(&self.glow), glow_key);
        }
        g
    }

    /// `scaleAll(sx, sy = sx, sz = sx)`: every part and seam scaled.
    pub fn scale_all(&mut self, sx: f64, sy: f64, sz: f64) -> &mut Self {
        for g in self.parts.iter_mut().chain(self.glow.iter_mut()) {
            g.scale(sx, sy, sz);
        }
        self
    }

    /// `geometry()`
    pub fn geometry(&self) -> BufferGeometry {
        merge_geos(&self.parts)
    }
}

/// `mergeGeos(geos)`: positions and colours (white where missing) concatenated, normals recomputed.
pub fn merge_geos(geos: &[BufferGeometry]) -> BufferGeometry {
    let n: usize = geos.iter().map(|g| g.position().count()).sum();
    let mut pos = vec![0f32; n * 3];
    let mut col = vec![0f32; n * 3];
    let mut o = 0;
    for g in geos {
        let c = g.position().count();
        pos[o * 3..(o + c) * 3].copy_from_slice(g.position().f32s());
        match g.attribute("color") {
            Some(a) => col[o * 3..(o + c) * 3].copy_from_slice(a.f32s()),
            None => col[o * 3..(o + c) * 3].fill(1.0),
        }
        o += c;
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    g.set_attribute("color", BufferAttribute::from_f32(col, 3));
    g.compute_vertex_normals();
    g.compute_bounding_sphere();
    g
}

/// `rwMats()`'s materials, registered in a model under `rw.<name>` (one set shared by every RUNAWAY unit).
pub fn rw_mat(md: &mut Model, name: &str) -> String {
    let key = format!("rw.{name}");
    if md.material(&key).is_some() {
        return key;
    }
    let basic =
        |hex: u32| Material { kind: MaterialKind::Basic, color: Color::from_hex(hex as f64), ..Material::default() };
    let mut m = match name {
        "body" => gamemats::pbr(
            || unreachable!("RenderKit surface is on"),
            None,
            &Opts {
                vertex_colors: Some(true),
                flat_shading: Some(true),
                rk: Rk::Spec { role: Some("ceramic"), detail: DetailSpec::Preset(DETAIL_RW) },
                ..Opts::default()
            },
            "paint",
            None,
        ),
        "glow" => basic(rw::SEAM),
        "glowDim" => basic(0x6fb8c8),
        "glowHot" => basic(0xe8fdff),
        "glowRed" => basic(0xff5040),
        "fan" => {
            Material { transparent: true, opacity: 0.55, depth_write: false, side: Side::Double, ..basic(0x2a3036) }
        }
        "shadow" => Material { transparent: true, opacity: 0.28, depth_write: false, ..basic(0x000000) },
        // the seized modern MBTs are painted armour, not RUNAWAY ceramic
        "armor" => gamemats::pbr(
            || unreachable!("RenderKit surface is on"),
            None,
            &Opts {
                vertex_colors: Some(true),
                flat_shading: Some(true),
                rk: Rk::Spec { role: Some("armor"), detail: DetailSpec::Preset(gamemats::DETAIL_ARMOR) },
                ..Opts::default()
            },
            "paint",
            None,
        ),
        o => panic!("no rwMats().{o}"),
    };
    m.key = key.clone();
    md.add_material(m)
}

/// The name a `stencilTex(text, opts)` canvas carries (its drawing: [`stencil_tex`]).
pub fn stencil_name(text: &str, w: u32, h: u32) -> String {
    format!("rw.stencil:{text}:{w}x{h}")
}

/// `stencilTex`'s options: `{ w = 256, h = 64, color = '#e8eef0', bg = null, font = 'bold 40px monospace', bars =
/// true }`.
#[derive(Clone, Copy, Debug)]
pub struct StencilOpts<'a> {
    pub w: u32,
    pub h: u32,
    pub color: &'a str,
    /// `null` (or `''`): no background
    pub bg: Option<&'a str>,
    pub font: &'a str,
    pub bars: bool,
}

impl Default for StencilOpts<'_> {
    fn default() -> Self {
        StencilOpts { w: 256, h: 64, color: "#e8eef0", bg: None, font: "bold 40px monospace", bars: true }
    }
}

/// `stencilTex(text, opts)`'s canvas (`w` x `h`): crude machine markings over old ones, a RUNAWAY glyph string and
/// barcode bars. The JS keeps one texture per (text, w, h, color, bg, bars): the same drawing, so not kept here.
pub fn stencil_tex(text: &str, o: &StencilOpts, measure: &Measure) -> Tape {
    let mut x = Ctx2d::with_measure(o.w, o.h, measure.clone());
    draw_stencil(&mut x, text, o);
    x.into_tape()
}

/// `stencilTex`'s drawing on its `o.w` x `o.h` canvas, call for call.
pub fn draw_stencil(x: &mut Ctx2d, text: &str, o: &StencilOpts) {
    let (w, h) = (o.w as f64, o.h as f64);
    if let Some(bg) = o.bg.filter(|b| !b.is_empty()) {
        x.set_fill_style(bg);
        x.fill_rect(0.0, 0.0, w, h);
    }
    x.set_fill_style(o.color);
    x.set_font(o.font);
    x.set_text_baseline("middle");
    x.fill_text(text, 8.0, h / 2.0 + 2.0);
    if o.bars {
        let mut px = w * 0.62;
        let mut i = 0;
        while i < 14 && px < w - 6.0 {
            let bw = (2 + ((i * 7) % 5)) as f64;
            x.fill_rect(px, h * 0.18, bw, h * 0.64);
            px += bw + 2.0 + ((i * 3) % 4) as f64;
            i += 1;
        }
    }
}

/// `decal(tex, w, h, x, y, z, r, opacity = 0.9)`: a plane with RenderKit's decal material on a stencil texture.
#[allow(clippy::too_many_arguments)]
pub fn decal(
    md: &mut Model,
    parent: ObjId,
    key: &str,
    tex: &str,
    w: f64,
    h: f64,
    x: f64,
    y: f64,
    z: f64,
    r: [f64; 3],
    opacity: f64,
) -> ObjId {
    if md.material(key).is_none() {
        let mut m = gamemats::decal(Some(tex), &Opts { opacity: Some(opacity), ..Opts::default() });
        m.key = key.to_string();
        md.add_material(m);
    }
    let o = md.add_mesh(parent, "", plane_geometry(w, h, 1.0, 1.0), key);
    md.graph[o].position = Vector3::new(x, y, z);
    md.graph[o].set_rotation(Euler::xyz(r[0], r[1], r[2]));
    o
}

/// `placeSeg(obj, a, b, fwd, len)`: the object's local +Y runs from a to b (origin at a), local +Z toward `fwd`
/// (projected perpendicular); Y scaled by |b - a| / len when `len` is given, else unit scale.
pub fn place_seg(md: &mut Model, obj: ObjId, a: [f64; 3], b: [f64; 3], fwd: [f64; 3], len: Option<f64>) {
    let y = Vector3::new(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l0 = y.length();
    let l = if l0 == 0.0 || l0.is_nan() { 1e-6 } else { l0 };
    let y = y.multiply_scalar(1.0 / l);
    let mut z = Vector3::new(fwd[0], fwd[1], fwd[2]);
    z = z.add_scaled_vector(y, -z.dot(y));
    if z.length_sq() < 1e-8 {
        z = Vector3::new(0.0, 0.0, 1.0).add_scaled_vector(y, -y.z);
    }
    let z = z.normalize();
    let x = Vector3::cross_vectors(y, z);
    let m = Matrix4::make_basis(x, y, z);
    md.graph[obj].set_quaternion(Quaternion::from_rotation_matrix(&m));
    md.graph[obj].position = Vector3::new(a[0], a[1], a[2]);
    let s = match len {
        Some(len) if len != 0.0 => l / len,
        _ => 1.0,
    };
    md.graph[obj].scale = Vector3::new(1.0, s, 1.0);
}

/// `placeBasis(obj, p, f, u)`: the object at p with f along local -Z and u toward local +Y.
pub fn place_basis(md: &mut Model, obj: ObjId, p: [f64; 3], f: [f64; 3], u: [f64; 3]) {
    let z = Vector3::new(-f[0], -f[1], -f[2]).normalize();
    let mut y = Vector3::new(u[0], u[1], u[2]);
    y = y.add_scaled_vector(z, -y.dot(z)).normalize();
    let x = Vector3::cross_vectors(y, z);
    let m = Matrix4::make_basis(x, y, z);
    md.graph[obj].set_quaternion(Quaternion::from_rotation_matrix(&m));
    md.graph[obj].position = Vector3::new(p[0], p[1], p[2]);
}
