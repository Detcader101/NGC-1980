//! `game/js/world/structures.js`: the faction structures on the islands and the site dressing. RenderKit surface on
//! (`RKS` / `HI`, the game's default): the fine models near, the classic ones as the far level of detail past 220 m
//! (`coarse`). Ported so far: the shared kit (filled sandbags, pipes, floodlights, framed cabins, the normal
//! smoothing), the materials, and the site dressing life.js builds (`buildPadDressing`, `buildShaftCollar`,
//! `buildRWPylon`). `buildFactionStructure`, `buildAASite` and the fences are not ported yet (findings).
//!
//! Module state kept: `FINE` (true while a fine model is built; `coarse(f)` builds the classic one) is a per-thread
//! flag here.

use std::cell::Cell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

use ngc_core::jsmath as m;
use ngc_core::three::{Color, ObjId};
use ngc_geo::gamemats::{self, Opts as GmOpts, Rk};
use ngc_geo::worldkit::{Col, Geo, GeoBuild, SURF, col, mixc, shade, surf};
use ngc_geo::{Material, MaterialKind, Model, Side};

use crate::Rng;
use crate::gfx::{WorldMat, geo_from, world_material};

type P3 = [f64; 3];

/// `LOD_FAR`: where the classic model takes over (m).
pub const LOD_FAR: f64 = 220.0;

thread_local! {
    static FINE: Cell<bool> = const { Cell::new(true) };
}
/// `FINE`.
pub fn fine() -> bool {
    FINE.with(|f| f.get())
}
/// `coarse(f)`: build with the classic recipes.
pub fn coarse<R>(f: impl FnOnce() -> R) -> R {
    let was = fine();
    FINE.with(|x| x.set(false));
    let r = f();
    FINE.with(|x| x.set(was));
    r
}

/// The structures' palette (RKS on: the sand is the weathered one).
pub struct Sc {
    pub sand: Col,
    pub sand2: Col,
    pub conc: Col,
    pub conc2: Col,
    pub steel: Col,
    pub dark: Col,
    pub white: Col,
    pub comp: Col,
    pub comp2: Col,
    pub cer: Col,
    pub cer2: Col,
    pub glass_c: Col,
    pub glass_c2: Col,
}

pub static S: LazyLock<Sc> = LazyLock::new(|| {
    let c = |h: u32| col(h, 1.0);
    Sc {
        sand: c(0x9c9070),
        sand2: c(0x8a8064),
        conc: c(0x9a978e),
        conc2: c(0x86847c),
        steel: c(0x6c7276),
        dark: c(0x2a2c2e),
        white: c(0xe8e8e2),
        comp: c(0x2a2e33),
        comp2: c(0x3a3f45),
        cer: c(0xd9dcd6),
        cer2: c(0xc4c8c4),
        glass_c: c(0x2b3846),
        glass_c2: c(0x3d4e5c),
    }
});

/// `triO(g, A, B, C, c, O)`: a world triangle wound to face away from O.
pub fn tri_o(g: &mut Geo, a: P3, b: P3, c: P3, cc: Col, o: P3) {
    let (e1x, e1y, e1z) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let (e2x, e2y, e2z) = (c[0] - a[0], c[1] - a[1], c[2] - a[2]);
    let nx = e1y * e2z - e1z * e2y;
    let ny = e1z * e2x - e1x * e2z;
    let nz = e1x * e2y - e1y * e2x;
    let dx = (a[0] + b[0] + c[0]) / 3.0 - o[0];
    let dy = (a[1] + b[1] + c[1]) / 3.0 - o[1];
    let dz = (a[2] + b[2] + c[2]) / 3.0 - o[2];
    if nx * dx + ny * dy + nz * dz >= 0.0 {
        g.tri_w(a, b, c, cc);
    } else {
        g.tri_w(a, c, b, cc);
    }
}

/// `quadO`.
pub fn quad_o(g: &mut Geo, a: P3, b: P3, c: P3, d: P3, cc: Col, o: P3) {
    tri_o(g, a, b, c, cc, o);
    tri_o(g, a, c, d, cc, o);
}

const BAG_X: [[f64; 2]; 6] = [[-0.44, 0.0], [0.44, 0.0], [0.5, 0.42], [0.3, 1.0], [-0.3, 1.0], [-0.5, 0.42]];

/// `bag(g, L, W, H, c, r)`: one filled sandbag along x, its bottom on y = 0 (42 triangles).
pub fn bag(g: &mut Geo, l: f64, w: f64, h: f64, c: Col, r: &mut Rng) {
    let cy = h * 0.42;
    let sl = r.f() * 0.1;
    let rings = [[-l / 2.0, 0.7, 0.8], [-l * 0.32, 1.0, 1.0], [l * 0.32, 1.0, 1.0], [l / 2.0, 0.7, 0.8]];
    let mut rr = [[[0.0; 3]; 6]; 4];
    for (i, [x, sz, sy]) in rings.into_iter().enumerate() {
        for (k, [pz, py]) in BAG_X.into_iter().enumerate() {
            let top = k == 3 || k == 4;
            let mid = i == 1 || i == 2;
            let y = cy + (py * h - cy) * sy - if top && mid { h * sl } else { 0.0 };
            let z = pz * w * sz * if k == 2 || k == 5 { 1.0 + (r.f() - 0.5) * 0.08 } else { 1.0 };
            rr[i][k] = g.at(x, y, z);
        }
    }
    let o = g.at(0.0, cy, 0.0);
    for i in 0..3 {
        for k in 1..6 {
            let k1 = (k + 1) % 6;
            quad_o(g, rr[i][k], rr[i][k1], rr[i + 1][k1], rr[i + 1][k], c, o);
        }
    }
    for (i, e) in [(0usize, -1.0), (3, 1.0)] {
        let p = g.at(e * (l / 2.0 + l * 0.035), cy * 0.95, 0.0);
        for k in 0..6 {
            tri_o(g, rr[i][k], rr[i][(k + 1) % 6], p, c, o);
        }
    }
}

/// `bagCols()`: hessian / poly bags, a few muddy, a few sun-bleached (canvas class).
pub fn bag_cols() -> [Col; 12] {
    let mut out = [S.sand; 12];
    for (j, k) in [0.86, 0.93, 1.0, 1.06, 1.12].into_iter().enumerate() {
        out[j * 2] = surf(shade(S.sand, k), SURF::CANVAS);
        out[j * 2 + 1] = surf(shade(S.sand2, k), SURF::CANVAS);
    }
    out[10] = surf(col(0x7a7058, 1.0), SURF::CANVAS);
    out[11] = surf(col(0xa89a78, 1.0), SURF::CANVAS);
    out
}

/// `bagWall(g, x0, z0, x1, z1, h, r, W = 0.36)`: a wall of filled bags in 0.15 m courses, stretcher bond.
pub fn bag_wall(g: &mut Geo, x0: f64, z0: f64, x1: f64, z1: f64, h: f64, r: &mut Rng, w: f64) {
    let l = m::hypot2(x1 - x0, z1 - z0);
    let bl0 = 0.56;
    let n = m::max(1.0, m::round(l / bl0));
    let bl = l / n;
    let yaw = m::atan2(-(z1 - z0), x1 - x0);
    let cs = bag_cols();
    let courses = m::max(1.0, m::round(h / 0.15)) as usize;
    g.push(x0, 0.0, z0, yaw, 0.0, 0.0, 1.0);
    for k in 0..courses {
        let odd = (k % 2) as f64;
        let mm = n - odd + if odd != 0.0 && n == 1.0 { 1.0 } else { 0.0 };
        let top = k == courses - 1;
        let mut i = 0.0;
        while i < mm {
            let x = (if odd != 0.0 { bl } else { bl / 2.0 }) + i * bl;
            let px = x + (r.f() - 0.5) * 0.04;
            let pz = (r.f() - 0.5) * 0.05;
            let yw = (r.f() - 0.5) * 0.1;
            let rl = (r.f() - 0.5) * 0.05;
            g.push(px, k as f64 * 0.148, pz, yw, 0.0, rl, 1.0);
            let cc = cs[m::to_int32(r.f() * cs.len() as f64) as usize];
            bag(g, bl * 1.02, w, if top { 0.15 } else { 0.165 }, cc, r);
            g.pop();
            i += 1.0;
        }
    }
    g.pop();
}

// ------------------------------------------------------------------------------------------- the classic kit

/// `sandbags(g, x0, z0, x1, z1, rows = 3, r)`: a wall of bags (filled bags while FINE, boxes otherwise).
pub fn sandbags(g: &mut Geo, x0: f64, z0: f64, x1: f64, z1: f64, rows: usize, r: &mut Rng) {
    if fine() {
        return bag_wall(g, x0, z0, x1, z1, rows as f64 * 0.3, r, 0.36);
    }
    let l = m::hypot2(x1 - x0, z1 - z0);
    let n = m::max(1.0, m::round(l / 0.62)) as usize;
    let yaw = m::atan2(-(z1 - z0), x1 - x0);
    g.push(x0, 0.0, z0, yaw, 0.0, 0.0, 1.0);
    for k in 0..rows {
        for i in 0..n - (k % 2) {
            g.box_(
                0.31 + i as f64 * l / n as f64 + (k % 2) as f64 * 0.31,
                k as f64 * 0.3,
                0.0,
                0.58,
                0.3,
                0.4,
                if (i + k) % 3 != 0 { S.sand } else { S.sand2 },
                1,
                None,
            );
        }
    }
    g.pop();
}

/// `floodlightF` / `floodlight`: a lamp mast.
pub fn floodlight(g: &mut Geo, x: f64, z: f64) {
    if fine() {
        g.box_(x, 0.0, z, 0.5, 0.04, 0.5, S.steel, 1, None);
        g.cyl(x, 0.0, z, 0.08, 6.0, 8, S.steel, 0, 0.055, None);
        g.box_(x, 1.0, z + 0.08, 0.22, 0.3, 0.1, S.dark, 1, None);
        g.box_(x, 5.95, z, 1.3, 0.06, 0.08, S.steel, 0, None);
        for u in [-0.42, 0.42] {
            g.push(x + u, 6.0, z + 0.05, 0.0, -0.35, 0.0, 1.0);
            g.box_(0.0, 0.0, 0.0, 0.42, 0.34, 0.3, S.dark, 1, None);
            g.box_(0.0, 0.02, 0.15, 0.46, 0.38, 0.03, shade(S.dark, 1.3), 0, None);
            g.box_(0.0, 0.05, 0.165, 0.36, 0.28, 0.01, col(0xf0eccc, 1.0), 0, None);
            g.pop();
        }
        return;
    }
    g.strut([x, 0.0, z], [x, 6.0, z], 0.12, S.steel);
    g.box_(x, 6.0, z, 1.2, 0.5, 0.4, S.dark, 0, None);
    for u in [-0.35, 0.35] {
        g.box_(x + u, 6.1, z + 0.21, 0.3, 0.3, 0.02, col(0xf0eccc, 1.0), 0, None);
    }
}

/// `pipe(g, a, b, rad, seg, c, caps = 0)`: a cylinder between two points.
pub fn pipe(g: &mut Geo, a: P3, b: P3, rad: f64, seg: usize, c: Col, caps: u32) {
    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l = m::hypot3(dx, dy, dz);
    if l < 1e-4 {
        return;
    }
    g.push(a[0], a[1], a[2], m::atan2(-dz, dx), 0.0, m::atan2(dy, m::hypot2(dx, dz)) - PI / 2.0, 1.0);
    g.cyl(0.0, 0.0, 0.0, rad, l, seg, c, caps, rad, None);
    g.pop();
}

/// `seam(gl, a, b, w = 0.07)`: a glowing seam.
pub fn seam(gl: &mut Geo, a: P3, b: P3, w: f64) {
    gl.strut(a, b, w, S.white);
}

/// `windowF(g, cx, y0, zf, w, h, frame, bars, sill)`.
pub fn window_f(g: &mut Geo, cx: f64, y0: f64, zf: f64, w: f64, h: f64, frame: Col, bars: usize, sill: Col) {
    let gc = if m::to_int32(cx * 7.0) % 2 != 0 { S.glass_c } else { S.glass_c2 };
    g.quad(
        [cx - w / 2.0, y0, zf + 0.012],
        [cx + w / 2.0, y0, zf + 0.012],
        [cx + w / 2.0, y0 + h, zf + 0.012],
        [cx - w / 2.0, y0 + h, zf + 0.012],
        gc,
    );
    let f = 0.06;
    g.box_(cx, y0 + h, zf, w + 2.0 * f, f, 0.07, frame, 1, None);
    g.box_(cx - w / 2.0 - f / 2.0, y0, zf, f, h, 0.07, frame, 1, None);
    g.box_(cx + w / 2.0 + f / 2.0, y0, zf, f, h, 0.07, frame, 1, None);
    g.box_(cx, y0 - 0.06, zf + 0.03, w + 0.24, 0.06, 0.14, sill, 0, None);
    for i in 1..=bars {
        g.box_(cx - w / 2.0 + w * i as f64 / (bars + 1) as f64, y0, zf + 0.012, 0.035, h, 0.04, frame, 3, None);
    }
    g.box_(cx, y0 + h * 0.5, zf + 0.012, w, 0.035, 0.045, frame, 3, None);
}

/// `doorF(g, cx, zf, w, h, leaf, frame, step)`.
pub fn door_f(g: &mut Geo, cx: f64, zf: f64, w: f64, h: f64, leaf: Col, frame: Col, step: f64) {
    let f = 0.08;
    g.box_(cx, h, zf, w + 2.0 * f, f, 0.08, frame, 1, None);
    g.box_(cx - w / 2.0 - f / 2.0, 0.0, zf, f, h, 0.08, frame, 1, None);
    g.box_(cx + w / 2.0 + f / 2.0, 0.0, zf, f, h, 0.08, frame, 1, None);
    g.box_(cx, 0.0, zf, w, h, 0.04, leaf, 1, None);
    for (y, hh) in [(0.2, h * 0.38), (h * 0.52, h * 0.38)] {
        g.box_(cx, y, zf + 0.025, w - 0.24, hh, 0.02, shade(leaf, 0.86), 1, None);
    }
    g.box_(cx + w / 2.0 - 0.12, 1.0, zf + 0.06, 0.03, 0.03, 0.1, S.steel, 0, None);
    g.box_(cx + w / 2.0 - 0.12, 0.98, zf + 0.1, 0.03, 0.07, 0.03, S.steel, 0, None);
    if step != 0.0 {
        g.box_(cx, -step, zf + 0.35, w + 0.5, step, 0.7, S.conc, 1, None);
    }
}

/// cabinF's openings: `door: [x, w]`, `wins` / `backWins: [[x, w, y0 = 0.95, h = 0.9]]`, `doorC`.
#[derive(Clone, Debug, Default)]
pub struct CabinOpts {
    pub door: Option<[f64; 2]>,
    pub wins: Vec<[f64; 4]>,
    pub back_wins: Vec<[f64; 4]>,
    pub door_c: Option<Col>,
}

/// `cabinF(g, w, H, d, c, o)`: a prefab cabin centred at the origin, front +z.
pub fn cabin_f(g: &mut Geo, w: f64, hh: f64, d: f64, c: Col, o: &CabinOpts) {
    g.box_(0.0, -0.12, 0.0, w + 0.06, 0.14, d + 0.06, S.conc2, 1, None);
    g.box_(0.0, 0.0, 0.0, w, hh, d, c, 1, None);
    let bat = shade(c, 0.9);
    let mut x = -w / 2.0 + 1.2;
    while x < w / 2.0 - 0.3 {
        for s in [1.0, -1.0] {
            g.box_(x, 0.02, s * (d / 2.0 + 0.015), 0.07, hh - 0.04, 0.03, bat, 3, None);
        }
        x += 1.2;
    }
    let mut z = -d / 2.0 + 1.2;
    while z < d / 2.0 - 0.3 {
        for s in [1.0, -1.0] {
            g.box_(s * (w / 2.0 + 0.015), 0.02, z, 0.03, hh - 0.04, 0.07, bat, 3, None);
        }
        z += 1.2;
    }
    for [sx, sz] in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]] {
        g.box_(sx * w / 2.0, 0.0, sz * d / 2.0, 0.1, hh, 0.1, bat, 1, None);
    }
    g.box_(0.0, hh, 0.0, w + 0.3, 0.12, d + 0.3, S.dark, 1, None);
    g.box_(0.0, hh - 0.06, d / 2.0 + 0.15, w + 0.34, 0.2, 0.04, shade(c, 0.75), 0, None);
    g.box_(0.0, hh - 0.06, -d / 2.0 - 0.15, w + 0.34, 0.2, 0.04, shade(c, 0.75), 0, None);
    for s in [1.0, -1.0] {
        g.box_(s * (w / 2.0 + 0.15), hh - 0.06, 0.0, 0.04, 0.2, d + 0.34, shade(c, 0.75), 0, None);
    }
    if let Some([dx, dw]) = o.door {
        door_f(g, dx, d / 2.0, dw, 2.0, o.door_c.unwrap_or(col(0x3a3e36, 1.0)), shade(c, 0.8), 0.0);
    }
    for &[x, ww, y0, h] in &o.wins {
        window_f(g, x, y0, d / 2.0, ww, h, shade(c, 0.8), 1, shade(c, 0.85));
    }
    if !o.back_wins.is_empty() {
        g.push(0.0, 0.0, 0.0, PI, 0.0, 0.0, 1.0);
        for &[x, ww, y0, h] in &o.back_wins {
            window_f(g, x, y0, d / 2.0, ww, h, shade(c, 0.8), 1, shade(c, 0.85));
        }
        g.pop();
    }
}

// ------------------------------------------------------------------------------------------- meshes and materials

/// `smoothData(d, crease = 72)`: normals of coincident vertices averaged where their faces meet under `crease`
/// degrees (on the build output, in place; positions keyed by `Math.round(p * 500)`).
pub fn smooth_data(d: &mut GeoBuild, crease: f64) {
    let n = d.pos.len() / 3;
    let ct = m::cos(crease * PI / 180.0);
    let mut map: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    let mut order: Vec<(i64, i64, i64)> = Vec::new();
    let mut f = vec![0f32; n * 3];
    for v in 0..n {
        let o = v * 3;
        for q in 0..3 {
            f[o + q] = (d.nrm[o + q] as f64 / 127.0) as f32;
        }
        let k = (
            m::round(d.pos[o] as f64 * 500.0) as i64,
            m::round(d.pos[o + 1] as f64 * 500.0) as i64,
            m::round(d.pos[o + 2] as f64 * 500.0) as i64,
        );
        map.entry(k)
            .or_insert_with(|| {
                order.push(k);
                Vec::new()
            })
            .push(v);
    }
    for k in &order {
        let a = &map[k];
        if a.len() < 2 {
            continue;
        }
        for &v in a {
            let o = v * 3;
            let (mut x, mut y, mut z) = (0.0f64, 0.0f64, 0.0f64);
            for &u in a {
                let q = u * 3;
                if f[o] as f64 * f[q] as f64 + f[o + 1] as f64 * f[q + 1] as f64 + f[o + 2] as f64 * f[q + 2] as f64
                    >= ct
                {
                    x += f[q] as f64;
                    y += f[q + 1] as f64;
                    z += f[q + 2] as f64;
                }
            }
            let l = crate::or(m::hypot3(x, y, z), 1.0);
            d.nrm[o] = m::to_int32(m::round(x / l * 127.0)) as i8;
            d.nrm[o + 1] = m::to_int32(m::round(y / l * 127.0)) as i8;
            d.nrm[o + 2] = m::to_int32(m::round(z / l * 127.0)) as i8;
        }
    }
}

/// The structures' shared materials (`mats()`) and the ones each builder makes.
pub fn solid_material() -> Material {
    Material { key: "solid".into(), ..gamemats::world_surface(Side::Front, "concrete", true) }
}
/// `MAT.glow` (cloned per structure: its colour pulses) / `MAT.glowDead`.
pub fn glow_material(key: &str, dead: bool) -> Material {
    Material {
        key: key.into(),
        kind: MaterialKind::Basic,
        color: Color::from_hex(if dead { 0x1c2224 } else { 0x8ff4ff } as f64),
        ..Material::default()
    }
}
/// `MAT.flagW`: the flag's white canton stripe (fabric, double sided).
pub fn flag_white_material() -> Material {
    let o = GmOpts { side: Some(Side::Double), rk: Rk::Role("fabric"), ..GmOpts::default() };
    Material { key: "flagW".into(), ..gamemats::pbr(Material::default, Some(0xf2f2ea), &o, "flat", None) }
}

/// A kit build as a mesh under `parent` (`mesh(g, m)`, smoothed first for `meshS`).
pub fn add_geo(md: &mut Model, parent: ObjId, name: &str, mut d: GeoBuild, mat: &str, smooth: bool) -> ObjId {
    if smooth {
        smooth_data(&mut d, 72.0);
    }
    md.add_mesh(parent, name, geo_from(&d), mat)
}

/// `lodMesh(near, far, m, smooth = true)`: the near build (smoothed with RK on), and with a far build a THREE.LOD
/// whose second level (the classic model) shows past LOD_FAR. Returns the object added under `parent`.
pub fn lod_mesh(
    md: &mut Model,
    parent: ObjId,
    near: GeoBuild,
    far: Option<GeoBuild>,
    mat: &str,
    smooth: bool,
) -> ObjId {
    match far {
        None => add_geo(md, parent, "", near, mat, smooth),
        Some(f) => {
            let l = md.add_group(parent, "");
            let a = add_geo(md, l, "", near, mat, smooth);
            let b = add_geo(md, l, "", f, mat, false);
            md.lods.push((l, vec![(a, 0.0), (b, LOD_FAR)]));
            l
        }
    }
}

// ------------------------------------------------------------------------------------------- site dressing

/// What buildPadDressing returns: the model and its handles (`userData.sock`, `.sm`).
pub struct PadDressing {
    pub model: Model,
    /// the windsock's pivot (swings to the wind) and its mesh (fills with it)
    pub sock: ObjId,
    pub sm: ObjId,
}

/// `buildPadDressing(r0 = 8.5)`: the helipad's edge lights, windsock and ops shack.
pub fn build_pad_dressing(r0: f64) -> PadDressing {
    let mut md = Model::new();
    let mut g = Geo::new();
    for i in 0..12 {
        let a = i as f64 / 12.0 * PI * 2.0;
        let (x, z) = (m::cos(a) * (r0 + 1.2), m::sin(a) * (r0 + 1.2));
        g.box_(x, 0.0, z, 0.42, 0.06, 0.42, S.conc2, 1, None);
        g.box_(x, 0.06, z, 0.2, 0.16, 0.2, col(0x3a3c3e, 1.0), 1, None);
        g.cyl(
            x,
            0.22,
            z,
            0.07,
            0.09,
            6,
            if i % 3 != 0 { col(0xc9a646, 1.0) } else { col(0x4f8a58, 1.0) },
            2,
            0.07,
            None,
        );
    }
    if fine() {
        g.box_(r0 + 6.0, -0.1, 0.0, 0.9, 0.22, 0.9, S.conc, 1, None);
        g.box_(r0 + 6.0, 0.12, 0.0, 0.3, 0.08, 0.3, S.steel, 1, None);
        g.cyl(r0 + 6.0, 0.2, 0.0, 0.07, 5.2, 8, col(0xd8d8d0, 1.0), 0, 0.05, None);
        for k in 0..4 {
            g.cyl(r0 + 6.0, 1.2 + k as f64 * 1.1, 0.0, 0.072, 0.5, 8, col(0xb02a22, 1.0), 0, 0.071, None);
        }
        g.cyl(r0 + 6.0, 5.45, 0.0, 0.09, 0.14, 8, col(0xc9a646, 1.0), 2, 0.09, None);
        g.box_(r0 + 6.2, 0.9, 0.0, 0.12, 0.12, 0.05, S.steel, 0, None);
        g.push(r0 + 9.0, 0.0, 4.0, 0.0, 0.0, 0.0, 1.0);
        cabin_f(
            &mut g,
            3.2,
            2.5,
            2.4,
            col(0xc8c4b0, 1.0),
            &CabinOpts {
                door: Some([0.8, 0.85]),
                wins: vec![[-0.7, 1.0, 0.95, 0.9]],
                back_wins: vec![[0.0, 1.2, 0.95, 0.9]],
                door_c: Some(col(0x2f5a3a, 1.0)),
            },
        );
        g.box_(0.8, -0.05, 1.55, 1.1, 0.12, 0.7, S.conc, 1, None);
        pipe(&mut g, [-1.4, 2.6, -0.9], [-1.4, 6.5, -0.9], 0.02, 4, S.dark, 0);
        g.box_(-1.4, 2.6, -1.0, 0.1, 0.2, 0.1, S.dark, 0, None);
        g.box_(1.8, 0.0, -0.4, 0.5, 1.0, 0.3, col(0xa8281e, 1.0), 1, None);
        g.pop();
    } else {
        g.cyl(r0 + 6.0, 0.0, 0.0, 0.07, 5.5, 5, col(0xd8d8d0, 1.0), 0, 0.07, None);
        g.box_(r0 + 6.0, 0.0, 0.0, 0.8, 0.12, 0.8, S.conc, 1, None);
        g.push(r0 + 9.0, 0.0, 4.0, 0.0, 0.0, 0.0, 1.0);
        g.box_(0.0, 0.0, 0.0, 3.2, 2.5, 2.4, col(0xc8c4b0, 1.0), 1, None);
        g.box_(0.0, 2.5, 0.0, 3.4, 0.12, 2.6, S.dark, 0, None);
        g.pop();
    }
    let solid = md.add_material(solid_material());
    let root = md.root;
    add_geo(&mut md, root, "", g.build(), &solid, true);
    let sock = md.add_group(root, "");
    md.graph[sock].position = ngc_core::three::Vector3::new(r0 + 6.0, 5.3, 0.0);
    let mut s = Geo::new();
    for k in 0..4 {
        let kf = k as f64;
        s.push(0.0, 0.0, 0.0, 0.0, 0.0, -PI / 2.0, 1.0);
        s.cyl(
            0.0,
            kf * 0.55,
            0.0,
            0.42 - kf * 0.07,
            0.55,
            8,
            if k % 2 == 1 { col(0xf0f0ea, 1.0) } else { col(0xe8641e, 1.0) },
            0,
            0.35 - kf * 0.07,
            None,
        );
        s.pop();
    }
    let wm = md.add_material(Material {
        key: "sock".into(),
        ..world_material(&WorldMat { side: Side::Double, ..WorldMat::default() })
    });
    let sm = add_geo(&mut md, sock, "", s.build(), &wm, false);
    PadDressing { model: md, sock, sm }
}

/// What buildShaftCollar returns (`userData`: rw, hu, glowMat, setSide).
pub struct ShaftCollar {
    pub model: Model,
    /// the machine fortress and our sandbagged shaft head
    pub rw: ObjId,
    pub hu: ObjId,
    /// the glow material's key (its colour is the fortress's to animate)
    pub glow: String,
}

impl ShaftCollar {
    /// `setSide(side)`: the fortress for the machines (2), the shaft head for us (1), neither for the islanders.
    pub fn set_side(&mut self, side: u8) {
        self.model.graph[self.rw].visible = side == 2;
        self.model.graph[self.hu].visible = side == 1;
    }
}

/// `buildShaftCollar(holeR = 9)`: the collar over a cave shaft.
pub fn build_shaft_collar(hole_r: f64) -> ShaftCollar {
    let mut rwg = Geo::new();
    let mut gl = Geo::new();
    let mut hu = Geo::new();
    let mut r = Rng::new(4242.0);
    for i in 0..12 {
        let a0 = i as f64 / 12.0 * PI * 2.0;
        let a1 = (i + 1) as f64 / 12.0 * PI * 2.0;
        let (r0, r1) = (hole_r + 2.2, hole_r + 5.0);
        rwg.quad(
            [m::cos(a1) * r0, 1.4, -m::sin(a1) * r0],
            [m::cos(a0) * r0, 1.4, -m::sin(a0) * r0],
            [m::cos(a0) * r1, 0.0, -m::sin(a0) * r1],
            [m::cos(a1) * r1, 0.0, -m::sin(a1) * r1],
            if i % 2 == 1 { S.comp } else { S.comp2 },
        );
        rwg.quad(
            [m::cos(a0) * r0, 1.4, -m::sin(a0) * r0],
            [m::cos(a1) * r0, 1.4, -m::sin(a1) * r0],
            [m::cos(a1) * r0, -1.0, -m::sin(a1) * r0],
            [m::cos(a0) * r0, -1.0, -m::sin(a0) * r0],
            S.comp,
        );
    }
    for k in 0..4 {
        let a = k as f64 * PI / 2.0 + PI / 4.0;
        let (x, z) = (m::cos(a) * (hole_r + 4.0), m::sin(a) * (hole_r + 4.0));
        rwg.push(x, 0.0, z, -a + PI / 2.0, 0.0, 0.0, 1.0);
        rwg.push(0.0, 0.0, 0.0, 0.0, -0.32, 0.0, 1.0);
        rwg.pyramid(0.0, 0.0, 0.0, 1.6, 1.1, 12.0, S.cer);
        rwg.pop();
        rwg.pop();
        gl.push(x, 0.0, z, -a + PI / 2.0, 0.0, 0.0, 1.0);
        gl.push(0.0, 0.0, 0.0, 0.0, -0.32, 0.0, 1.0);
        gl.box_(0.0, 10.6, 0.1, 0.25, 1.2, 0.25, S.white, 0, None);
        gl.pop();
        gl.pop();
    }
    for i in 0..24 {
        let a0 = i as f64 / 24.0 * PI * 2.0;
        let a1 = (i + 1) as f64 / 24.0 * PI * 2.0;
        let r0 = hole_r + 2.25;
        seam(&mut gl, [m::cos(a0) * r0, 1.45, -m::sin(a0) * r0], [m::cos(a1) * r0, 1.45, -m::sin(a1) * r0], 0.12);
    }
    let hu_build = |hu: &mut Geo, r: &mut Rng| {
        for k in 0..6 {
            let a0 = k as f64 / 6.0 * PI * 2.0 + 0.15;
            let a1 = a0 + 0.75;
            let rr = hole_r + 3.0;
            sandbags(hu, m::cos(a0) * rr, m::sin(a0) * rr, m::cos(a1) * rr, m::sin(a1) * rr, 2, r);
        }
        for a in [0.6, 2.2, 3.8, 5.4] {
            floodlight(hu, m::cos(a) * (hole_r + 6.0), m::sin(a) * (hole_r + 6.0));
        }
    };
    hu_build(&mut hu, &mut r);
    let huf = coarse(|| {
        let mut g2 = Geo::new();
        hu_build(&mut g2, &mut Rng::new(4242.0));
        g2
    });
    let mut md = Model::new();
    let solid = md.add_material(solid_material());
    let glow = md.add_material(glow_material("glow", false));
    let root = md.root;
    let rw = md.add_group(root, "");
    add_geo(&mut md, rw, "", rwg.build(), &solid, false);
    add_geo(&mut md, rw, "", gl.build(), &glow, false);
    let hu_o = lod_mesh(&mut md, root, hu.build(), Some(huf.build()), &solid, true);
    ShaftCollar { model: md, rw, hu: hu_o, glow }
}

/// What buildRWPylon returns (`userData`: glowMat, tops: the cable points).
pub struct RwPylon {
    pub model: Model,
    pub glow: String,
    pub tops: [P3; 2],
}

/// `buildRWPylon()`: a RUNAWAY power pylon.
pub fn build_rw_pylon() -> RwPylon {
    let mut s = Geo::new();
    let mut g = Geo::new();
    s.cyl(0.0, -0.5, 0.0, 0.9, 1.0, 6, S.comp, 2, 0.9, None);
    s.cyl(0.0, 0.5, 0.0, 0.55, 11.0, 6, S.cer2, 0, 0.25, None);
    s.box_(0.0, 10.6, 0.0, 3.2, 0.3, 0.4, S.comp, 0, None);
    for x in [-1.4, 1.4] {
        g.cyl(x, 9.9, 0.0, 0.16, 0.7, 6, S.white, 2, 0.16, None);
    }
    g.cyl(0.0, 4.0, 0.0, 0.5, 0.12, 6, S.white, 0, 0.48, None);
    let mut md = Model::new();
    let solid = md.add_material(solid_material());
    let glow = md.add_material(glow_material("glow", false));
    let root = md.root;
    add_geo(&mut md, root, "", s.build(), &solid, false);
    add_geo(&mut md, root, "", g.build(), &glow, false);
    RwPylon { model: md, glow, tops: [[-1.4, 10.4, 0.0], [1.4, 10.4, 0.0]] }
}

// ------------------------------------------------------------------------------------------- the 1980 kit

/// The rest of the palette (`OD`, `OD2`, `EARTH`, `GRASS`, `BLACK`, `RUST`, `WOODC`, `CHAR`, `CHAR2`, `ASH`,
/// `DEADC`).
pub struct Sp {
    pub od: Col,
    pub od2: Col,
    pub earth: Col,
    pub grass: Col,
    pub black: Col,
    pub rust: Col,
    pub woodc: Col,
    pub char_: Col,
    pub char2: Col,
    pub ash: Col,
    pub deadc: Col,
}

pub static P2: LazyLock<Sp> = LazyLock::new(|| {
    let c = |h: u32| col(h, 1.0);
    Sp {
        od: c(0x4b5320),
        od2: c(0x5d6532),
        earth: c(0x6a6644),
        grass: c(0x55753a),
        black: c(0x18191a),
        rust: c(0x7a4a32),
        woodc: c(0x8a6a3a),
        char_: c(0x2e2b28),
        char2: c(0x45403a),
        ash: c(0x5a5650),
        deadc: c(0x5c5e5c),
    }
});

#[inline]
fn c(h: u32) -> Col {
    col(h, 1.0)
}

/// The local quad / triangle helpers of the fine vehicles: `Q(A, B, C, D, c, o = [0, 0.8, 0])`, `T(A, B, C, c, o = [0,
/// 0.8, -1])` (points in g's frame, wound away from o).
fn q_l(g: &mut Geo, a: P3, b: P3, cc: P3, d: P3, col_: Col, o: P3) {
    let (pa, pb, pc, pd, po) = (
        g.at(a[0], a[1], a[2]),
        g.at(b[0], b[1], b[2]),
        g.at(cc[0], cc[1], cc[2]),
        g.at(d[0], d[1], d[2]),
        g.at(o[0], o[1], o[2]),
    );
    quad_o(g, pa, pb, pc, pd, col_, po);
}
fn t_l(g: &mut Geo, a: P3, b: P3, cc: P3, col_: Col, o: P3) {
    let (pa, pb, pc, po) =
        (g.at(a[0], a[1], a[2]), g.at(b[0], b[1], b[2]), g.at(cc[0], cc[1], cc[2]), g.at(o[0], o[1], o[2]));
    tri_o(g, pa, pb, pc, col_, po);
}
const QO: P3 = [0.0, 0.8, 0.0];
const TO: P3 = [0.0, 0.8, -1.0];

/// `tyre(g, x, y, z, R, w, s = 1)`.
fn tyre(g: &mut Geo, x: f64, y: f64, z: f64, r: f64, w: f64, s: f64) {
    g.push(x, y, z, 0.0, 0.0, PI / 2.0, 1.0);
    g.cyl(0.0, -w / 2.0, 0.0, r, w, 12, P2.black, 3, r, Some(c(0x222324)));
    g.pop();
    g.push(x + s * (w / 2.0 + 0.005), y, z, 0.0, 0.0, PI / 2.0, 1.0);
    g.cyl(0.0, -0.01, 0.0, r * 0.6, 0.02, 10, P2.od2, 3, r * 0.6, None);
    g.cyl(0.0, 0.01, 0.0, r * 0.2, 0.05, 6, S.dark, 2, r * 0.2, None);
    g.pop();
}

/// `jeep(g, x, z, yaw)`: the M151 (fine: jeepF).
pub fn jeep(g: &mut Geo, x: f64, z: f64, yaw: f64) {
    g.push(x, 0.0, z, yaw, 0.0, 0.0, 1.0);
    if fine() {
        let (b, b2, gl) = (P2.od, shade(P2.od, 0.9), c(0x3a4a50));
        g.box_(0.0, 0.42, -0.35, 1.58, 0.62, 2.0, b, 1, None);
        q_l(g, [-0.79, 1.04, 0.65], [0.79, 1.04, 0.65], [0.72, 0.98, 1.62], [-0.72, 0.98, 1.62], b, QO);
        q_l(g, [-0.72, 0.98, 1.62], [0.72, 0.98, 1.62], [0.72, 0.42, 1.66], [-0.72, 0.42, 1.66], b2, QO);
        for s in [-1.0, 1.0] {
            q_l(
                g,
                [s * 0.79, 0.42, 0.65],
                [s * 0.79, 0.42, 1.62],
                [s * 0.72, 0.98, 1.62],
                [s * 0.79, 1.04, 0.65],
                b,
                QO,
            );
            g.box_(s * 0.78, 0.82, 1.15, 0.36, 0.04, 1.0, b2, 0, None);
        }
        for i in 0..7 {
            g.box_(-0.42 + i as f64 * 0.14, 0.5, 1.665, 0.06, 0.4, 0.02, S.dark, 0, None);
        }
        for s in [-1.0, 1.0] {
            g.cyl(s * 0.5, 0.82, 1.66, 0.08, 0.04, 8, c(0xd8d4c0), 3, 0.08, None);
        }
        g.push(0.0, 1.04, 0.62, 0.0, -0.18, 0.0, 1.0);
        g.box_(0.0, 0.0, 0.0, 1.5, 0.04, 0.04, S.dark, 0, None);
        for s in [-1.0, 1.0] {
            g.box_(s * 0.73, 0.0, 0.0, 0.04, 0.48, 0.04, S.dark, 0, None);
        }
        g.box_(0.0, 0.46, 0.0, 1.5, 0.04, 0.04, S.dark, 0, None);
        q_l(g, [-0.7, 0.04, 0.005], [0.7, 0.04, 0.005], [0.7, 0.44, 0.005], [-0.7, 0.44, 0.005], gl, [0.0, 0.25, -1.0]);
        g.pop();
        for s in [-1.0, 1.0] {
            g.box_(s * 0.38, 0.75, 0.05, 0.5, 0.12, 0.5, S.dark, 1, None);
            g.box_(s * 0.38, 0.87, -0.2, 0.5, 0.5, 0.08, S.dark, 1, None);
        }
        g.box_(0.0, 0.75, -0.95, 1.3, 0.12, 0.5, S.dark, 1, None);
        for [wx, wz] in [[0.74, 1.1], [-0.74, 1.1], [0.74, -1.05], [-0.74, -1.05]] {
            tyre(g, wx, 0.38, wz, 0.38, 0.24, m::sign(wx));
        }
        g.push(0.0, 0.78, -1.42, 0.0, PI / 2.0, 0.0, 1.0);
        g.cyl(0.0, -0.1, 0.0, 0.36, 0.2, 12, P2.black, 3, 0.36, None);
        g.pop();
        g.box_(0.6, 0.45, -1.42, 0.16, 0.46, 0.34, P2.od2, 1, None);
        g.cyl(-0.68, 0.85, -1.3, 0.03, 2.3, 5, S.dark, 0, 0.01, None);
        g.box_(-0.68, 0.7, -1.3, 0.1, 0.15, 0.1, S.dark, 1, None);
        g.pop();
        return;
    }
    g.box_(0.0, 0.45, 0.0, 1.6, 0.55, 3.35, P2.od, 1, None);
    g.box_(0.0, 1.0, 0.55, 1.5, 0.08, 1.2, P2.od2, 0, None);
    g.box_(0.0, 1.0, 0.1, 1.45, 0.45, 0.06, c(0x3a4a50), 0, None);
    for [wx, wz] in [[0.72, 1.1], [-0.72, 1.1], [0.72, -1.05], [-0.72, -1.05]] {
        g.push(wx, 0.38, wz, 0.0, 0.0, PI / 2.0, 1.0);
        g.cyl(0.0, -0.12, 0.0, 0.38, 0.24, 7, P2.black, 0, 0.38, None);
        g.pop();
    }
    g.push(0.0, 0.85, -1.75, 0.0, PI / 2.0, 0.0, 1.0);
    g.cyl(0.0, -0.1, 0.0, 0.36, 0.2, 7, P2.black, 2, 0.36, None);
    g.pop();
    g.cyl(-0.6, 1.0, -1.4, 0.03, 2.2, 4, S.dark, 0, 0.03, None);
    g.pop();
}

/// `deuce(g, x, z, yaw, canvas = true)`: the M35A2 (fine: deuceF).
pub fn deuce(g: &mut Geo, x: f64, z: f64, yaw: f64, canvas: bool) {
    g.push(x, 0.0, z, yaw, 0.0, 0.0, 1.0);
    if fine() {
        let (b, b2, cv, gl) = (P2.od, shade(P2.od, 0.88), c(0x5a5a38), c(0x3a4a50));
        g.box_(0.0, 0.75, 2.5, 1.0, 0.95, 1.5, b, 1, None);
        g.box_(0.0, 0.75, 3.27, 1.05, 0.95, 0.06, S.dark, 0, None);
        for i in 0..5 {
            g.box_(-0.4 + i as f64 * 0.2, 0.8, 3.31, 0.05, 0.85, 0.03, b2, 0, None);
        }
        for s in [-1.0, 1.0] {
            g.box_(s * 0.82, 0.95, 2.6, 0.62, 0.06, 1.4, b, 0, None);
            q_l(g, [s * 1.13, 0.95, 3.3], [s * 1.13, 0.95, 1.9], [s * 1.13, 0.55, 1.9], [s * 1.13, 0.55, 3.3], b, QO);
            g.cyl(s * 0.8, 1.02, 3.0, 0.11, 0.06, 8, c(0xd8d4c0), 3, 0.11, None);
        }
        g.box_(0.0, 0.6, 1.25, 2.2, 1.0, 1.1, b, 1, None);
        g.push(0.0, 1.6, 1.78, 0.0, -0.08, 0.0, 1.0);
        g.box_(0.0, 0.0, 0.0, 2.1, 0.06, 0.05, S.dark, 0, None);
        g.box_(0.0, 0.62, 0.0, 2.1, 0.06, 0.05, S.dark, 0, None);
        for s in [-1.0, 0.0, 1.0] {
            g.box_(s * 1.02, 0.0, 0.0, 0.06, 0.62, 0.05, S.dark, 0, None);
        }
        q_l(g, [-1.0, 0.06, 0.03], [1.0, 0.06, 0.03], [1.0, 0.6, 0.03], [-1.0, 0.6, 0.03], gl, [0.0, 0.3, -1.0]);
        g.pop();
        g.box_(0.0, 2.22, 1.2, 2.2, 0.06, 1.25, cv, 0, None);
        g.box_(0.0, 1.0, -1.05, 2.4, 0.12, 4.6, b2, 1, None);
        for s in [-1.0, 1.0] {
            g.box_(s * 1.17, 1.12, -1.05, 0.06, 0.55, 4.6, b, 0, None);
        }
        g.box_(0.0, 1.12, -3.32, 2.4, 0.55, 0.06, b, 0, None);
        if canvas {
            g.push(0.0, 1.62, -1.05, 0.0, 0.0, 0.0, 1.0);
            let pp = |a: f64| [m::cos(a) * 1.2, m::sin(a) * 0.55 + 0.75, 0.0];
            for i in 0..8 {
                let (a0, a1) = (i as f64 / 8.0 * PI, (i + 1) as f64 / 8.0 * PI);
                q_l(
                    g,
                    [pp(a0)[0], pp(a0)[1], 2.28],
                    [pp(a1)[0], pp(a1)[1], 2.28],
                    [pp(a1)[0], pp(a1)[1], -2.28],
                    [pp(a0)[0], pp(a0)[1], -2.28],
                    if i % 2 == 1 { cv } else { shade(cv, 0.95) },
                    QO,
                );
            }
            for s in [-1.0, 1.0] {
                q_l(
                    g,
                    [s * 1.2, 0.0, -2.28],
                    [s * 1.2, 0.0, 2.28],
                    [s * 1.2, 0.75, 2.28],
                    [s * 1.2, 0.75, -2.28],
                    cv,
                    QO,
                );
            }
            g.push(0.0, 0.0, 2.28, 0.0, 0.0, 0.0, 1.0);
            for i in 0..8 {
                let (a0, a1) = (i as f64 / 8.0 * PI, (i + 1) as f64 / 8.0 * PI);
                t_l(
                    g,
                    [0.0, 0.75, 0.0],
                    [m::cos(a1) * 1.2, m::sin(a1) * 0.55 + 0.75, 0.0],
                    [m::cos(a0) * 1.2, m::sin(a0) * 0.55 + 0.75, 0.0],
                    cv,
                    TO,
                );
            }
            q_l(g, [-1.2, 0.0, 0.0], [1.2, 0.0, 0.0], [1.2, 0.75, 0.0], [-1.2, 0.75, 0.0], cv, [0.0, 0.8, -1.0]);
            g.pop();
            g.pop();
        }
        g.box_(0.0, 0.45, -1.05, 0.25, 0.2, 5.8, S.dark, 1, None);
        for s in [-1.0, 1.0] {
            tyre(g, s * 1.0, 0.5, 2.5, 0.5, 0.36, s);
            for wz in [-0.5, -1.85] {
                tyre(g, s * 0.95, 0.5, wz, 0.5, 0.3, s);
            }
            g.box_(s * 1.0, 1.0, -1.2, 0.5, 0.05, 2.6, b2, 0, None);
        }
        g.pop();
        return;
    }
    g.box_(0.0, 0.6, 2.4, 2.2, 1.2, 1.6, P2.od, 1, None);
    g.box_(0.0, 1.8, 2.0, 2.1, 0.9, 1.1, P2.od, 1, None);
    g.box_(0.0, 1.85, 2.56, 1.9, 0.5, 0.04, c(0x3a4a50), 0, None);
    g.box_(0.0, 1.0, -1.0, 2.4, 0.5, 4.6, P2.od2, 1, None);
    if canvas {
        g.box_(0.0, 1.5, -1.0, 2.35, 1.4, 4.5, c(0x5a5a38), 1, None);
        g.push(0.0, 2.9, -1.0, PI / 2.0, 0.0, 0.0, 1.0);
        g.gable(0.0, 0.0, 0.0, 4.5, 2.35, 0.3, c(0x55553a), Some(c(0x5a5a38)), 0.02);
        g.pop();
    }
    for wz in [2.4, -0.4, -1.8] {
        for s in [-1.0, 1.0] {
            g.push(s * 1.0, 0.5, wz, 0.0, 0.0, PI / 2.0, 1.0);
            g.cyl(0.0, -0.2, 0.0, 0.5, 0.4, 8, P2.black, 0, 0.5, None);
            g.pop();
        }
    }
    g.pop();
}

/// `landRover(g, x, z, yaw)`: the islanders' white Land Rover (fine: landRoverF).
pub fn land_rover(g: &mut Geo, x: f64, z: f64, yaw: f64) {
    g.push(x, 0.0, z, yaw, 0.0, 0.0, 1.0);
    if fine() {
        let (w, w2, gl) = (c(0xe6e4dc), shade(c(0xe6e4dc), 0.9), c(0x3a4a50));
        g.box_(0.0, 0.5, -0.35, 1.68, 0.95, 3.0, w, 1, None);
        g.box_(0.0, 0.5, 1.6, 1.5, 0.75, 0.9, w, 1, None);
        g.box_(0.0, 0.5, 2.06, 1.52, 0.6, 0.04, c(0x3a3c3e), 0, None);
        for s in [-1.0, 1.0] {
            g.box_(s * 0.72, 1.18, 1.55, 0.26, 0.06, 1.0, w2, 0, None);
            g.cyl(s * 0.55, 0.9, 2.07, 0.09, 0.03, 8, c(0xe8e4c8), 3, 0.09, None);
        }
        g.push(0.0, 1.27, 1.6, 0.0, PI / 2.0 - 0.05, 0.0, 1.0);
        g.cyl(0.0, -0.1, 0.0, 0.36, 0.2, 12, P2.black, 3, 0.36, None);
        g.pop();
        g.box_(0.0, 1.45, -0.5, 1.66, 0.62, 2.4, w, 1, None);
        g.box_(0.0, 2.07, -0.5, 1.7, 0.05, 2.45, w2, 0, None);
        g.push(0.0, 1.47, 0.72, 0.0, -0.1, 0.0, 1.0);
        q_l(g, [-0.78, 0.0, 0.0], [0.78, 0.0, 0.0], [0.78, 0.55, 0.0], [-0.78, 0.55, 0.0], gl, [0.0, 0.3, -1.0]);
        g.pop();
        for s in [-1.0, 1.0] {
            for zz in [0.1, -0.9] {
                let p = s > 0.0;
                q_l(
                    g,
                    if p { [0.835, 1.55, zz + 0.4] } else { [-0.835, 1.55, zz - 0.4] },
                    if p { [0.835, 1.55, zz - 0.4] } else { [-0.835, 1.55, zz + 0.4] },
                    if p { [0.835, 1.98, zz - 0.4] } else { [-0.835, 1.98, zz + 0.4] },
                    if p { [0.835, 1.98, zz + 0.4] } else { [-0.835, 1.98, zz - 0.4] },
                    gl,
                    QO,
                );
            }
        }
        for [wx, wz] in [[0.78, 1.25], [-0.78, 1.25], [0.78, -1.2], [-0.78, -1.2]] {
            tyre(g, wx, 0.4, wz, 0.4, 0.24, m::sign(wx));
        }
        g.box_(0.0, 2.1, -0.3, 0.9, 0.12, 0.25, c(0x2a5ad0), 0, None);
        g.pop();
        return;
    }
    g.box_(0.0, 0.45, 0.0, 1.7, 1.0, 3.9, c(0xe6e4dc), 1, None);
    g.box_(0.0, 1.45, -0.3, 1.66, 0.55, 2.6, c(0xe6e4dc), 1, None);
    g.box_(0.0, 1.45, 1.02, 1.6, 0.45, 0.05, c(0x3a4a50), 0, None);
    for [wx, wz] in [[0.78, 1.2], [-0.78, 1.2], [0.78, -1.2], [-0.78, -1.2]] {
        g.push(wx, 0.4, wz, 0.0, 0.0, PI / 2.0, 1.0);
        g.cyl(0.0, -0.12, 0.0, 0.4, 0.24, 7, P2.black, 0, 0.4, None);
        g.pop();
    }
    g.box_(0.0, 2.0, -0.3, 0.9, 0.12, 0.25, c(0x2a5ad0), 0, None);
    g.pop();
}

/// `drums(g, x, z, n, r, c = OD)`: 55-gallon drums (fine: drumsF).
pub fn drums(g: &mut Geo, x: f64, z: f64, n: usize, r: &mut Rng, cc: Col) {
    if fine() {
        for i in 0..n {
            let col_ = if i % 4 == 3 { c(0x8a2a1a) } else { shade(cc, 0.92 + r.f() * 0.16) };
            let px = x + (i % 3) as f64 * 0.62 + (r.f() - 0.5) * 0.05;
            let pz = z + (i / 3) as f64 * 0.62 + (r.f() - 0.5) * 0.05;
            g.cyl(px, 0.0, pz, 0.29, 0.88, 12, col_, 2, 0.29, Some(shade(col_, 0.8)));
            for y in [0.29, 0.59] {
                g.cyl(px, y - 0.015, pz, 0.3, 0.03, 12, shade(col_, 0.85), 0, 0.3, None);
            }
            g.cyl(px, 0.88, pz, 0.29, 0.02, 12, shade(col_, 0.75), 2, 0.29, None);
            g.cyl(px + 0.17, 0.9, pz, 0.035, 0.03, 6, S.steel, 2, 0.035, None);
        }
        return;
    }
    for i in 0..n {
        g.cyl(
            x + (i % 3) as f64 * 0.62,
            0.0,
            z + (i / 3) as f64 * 0.62,
            0.29,
            0.88,
            8,
            if i % 4 == 3 { c(0x8a2a1a) } else { cc },
            2,
            0.29,
            Some(shade(cc, 0.8)),
        );
    }
}

/// `crates(g, x, z, r, n = 6)` (fine: cratesF).
pub fn crates(g: &mut Geo, x: f64, z: f64, r: &mut Rng, n: usize) {
    for i in 0..n {
        let big = r.f() < 0.5;
        if fine() {
            let col_ = if r.f() < 0.5 { P2.woodc } else { P2.od };
            let (w, h) = (if big { 1.2 } else { 1.0 }, if big { 0.9 } else { 0.6 });
            let (px, py, pz) = (x + (i % 3) as f64 * 1.25, (i / 6) as f64 * 0.9, z + ((i / 3) % 2) as f64 * 1.1);
            let yaw = (r.f() - 0.5) * 0.08;
            g.push(px, py, pz, yaw, 0.0, 0.0, 1.0);
            g.box_(0.0, 0.0, 0.0, w - 0.04, h - 0.04, 0.96, col_, 1, None);
            let bt = shade(col_, 0.82);
            for s in [-1.0, 1.0] {
                g.box_(s * (w / 2.0 - 0.05), 0.0, 0.0, 0.1, h, 1.0, bt, 1, None);
                g.box_(0.0, h / 2.0 - 0.05, s * 0.48, w, 0.1, 0.04, bt, 3, None);
            }
            g.box_(0.0, h - 0.06, 0.0, w, 0.06, 1.0, bt, 1, None);
            g.box_(0.0, h * 0.45, 0.5, 0.5, 0.18, 0.012, c(0xd8d0b0), 0, None);
            g.pop();
        } else {
            let (px, py, pz) = (x + (i % 3) as f64 * 1.25, (i / 6) as f64 * 0.9, z + ((i / 3) % 2) as f64 * 1.1);
            let (w, h) = (if big { 1.2 } else { 1.0 }, if big { 0.9 } else { 0.6 });
            let col_ = if r.f() < 0.5 { P2.woodc } else { P2.od };
            g.box_(px, py, pz, w, h, 1.0, col_, 1, None);
        }
    }
}

/// `camoNet(g, x, z, w, d, h, r)`: a sagging net over poles.
pub fn camo_net(g: &mut Geo, x: f64, z: f64, w: f64, d: f64, h: f64, r: &mut Rng) {
    if fine() {
        let n = 8usize;
        let cc = [c(0x3e4a2a), c(0x5a5034), c(0x4a5230), c(0x34402a)];
        let mut hy: Vec<P3> = Vec::with_capacity((n + 1) * (n + 1));
        for j in 0..=n {
            for i in 0..=n {
                let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
                let edge = m::min(m::min(u, 1.0 - u), m::min(v, 1.0 - v));
                let pole = ((u - 0.5).abs() < 0.07 && (v - 0.5).abs() < 0.07)
                    || ((u < 0.07 || u > 0.93) && (v < 0.07 || v > 0.93));
                let px = x - w / 2.0 + u * w + (r.f() - 0.5) * 0.12;
                let sag = 0.35 * m::pow(m::sin(u * PI * 2.0), 2.0) * m::sin(v * PI);
                let hang = if edge < 0.01 { 1.2 + r.f() * 0.4 } else { 0.0 };
                let lift = if pole { -0.15 } else { r.f() * 0.08 };
                let py = h - sag - hang - lift;
                let pz = z - d / 2.0 + v * d + (r.f() - 0.5) * 0.12;
                hy.push([px, py, pz]);
            }
        }
        let jj = |i: usize, j: usize| hy[j * (n + 1) + i];
        for j in 0..n {
            for i in 0..n {
                let col_ = cc[m::to_int32(r.f() * 4.0) as usize];
                g.quad(jj(i, j), jj(i, j + 1), jj(i + 1, j + 1), jj(i + 1, j), col_);
                g.quad(jj(i + 1, j), jj(i + 1, j + 1), jj(i, j + 1), jj(i, j), shade(col_, 0.65));
            }
        }
        for [px, pz] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            g.cyl(x + px * (w / 2.0 - 0.3), 0.0, z + pz * (d / 2.0 - 0.3), 0.05, h - 0.1, 5, P2.woodc, 0, 0.035, None);
        }
        g.cyl(x, 0.0, z, 0.05, h + 0.1, 5, P2.woodc, 0, 0.035, None);
        return;
    }
    let (nx, nz) = (4.0, 4.0);
    let pp = |i: f64, j: f64| -> P3 {
        [
            x - w / 2.0 + i * w / nx,
            h - (m::sin(i / nx * PI) * m::sin(j / nz * PI)) * -0.2
                - ((i % 2.0) + (j % 2.0)) * 0.15
                - if i == 0.0 || i == nx || j == 0.0 || j == nz { 0.5 } else { 0.0 },
            z - d / 2.0 + j * d / nz,
        ]
    };
    for j in 0..4 {
        for i in 0..4 {
            let (fi, fj) = (i as f64, j as f64);
            let col_ = if r.f() < 0.5 { c(0x3e4a2a) } else { c(0x5a5034) };
            g.quad(pp(fi, fj), pp(fi, fj + 1.0), pp(fi + 1.0, fj + 1.0), pp(fi + 1.0, fj), col_);
            g.quad(pp(fi + 1.0, fj), pp(fi + 1.0, fj + 1.0), pp(fi, fj + 1.0), pp(fi, fj), shade(col_, 0.7));
        }
    }
    for [px, pz] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
        g.cyl(x + px * w / 2.0, 0.0, z + pz * d / 2.0, 0.06, h - 0.4, 4, P2.woodc, 0, 0.06, None);
    }
}

/// `generator(g, x, z, yaw)`: a trailer-mounted set (fine: generatorF).
pub fn generator(g: &mut Geo, x: f64, z: f64, yaw: f64) {
    g.push(x, 0.0, z, yaw, 0.0, 0.0, 1.0);
    if fine() {
        g.box_(0.0, 0.32, 0.0, 1.4, 0.1, 2.4, S.dark, 1, None);
        g.box_(0.0, 0.42, 0.0, 1.3, 1.0, 2.1, P2.od, 1, None);
        g.box_(0.0, 1.42, 0.0, 1.36, 0.05, 2.16, shade(P2.od, 0.9), 0, None);
        for s in [-1.0, 1.0] {
            for i in 0..6 {
                g.box_(s * 0.655, 0.62 + i as f64 * 0.1, -0.55, 0.01, 0.04, 0.7, S.dark, 0, None);
            }
        }
        g.box_(0.0, 0.6, 1.06, 0.8, 0.6, 0.02, c(0x3a3e36), 0, None);
        for i in 0..3 {
            g.cyl(-0.25 + i as f64 * 0.25, 0.95, 1.075, 0.05, 0.01, 8, c(0xd8d4c0), 0, 0.05, None);
        }
        g.cyl(0.4, 1.42, -0.6, 0.05, 0.45, 6, S.dark, 2, 0.05, None);
        g.cyl(0.4, 1.87, -0.6, 0.07, 0.04, 6, S.dark, 3, 0.07, None);
        for s in [-1.0, 1.0] {
            tyre(g, s * 0.78, 0.32, -0.2, 0.32, 0.18, s);
        }
        g.strut([-0.4, 0.35, 1.2], [0.0, 0.35, 1.9], 0.06, S.dark);
        g.strut([0.4, 0.35, 1.2], [0.0, 0.35, 1.9], 0.06, S.dark);
        g.cyl(0.0, 0.0, 1.9, 0.04, 0.35, 6, S.dark, 2, 0.04, None);
        g.cyl(0.8, 0.0, 1.4, 0.015, 0.5, 4, c(0xb07040), 2, 0.015, None);
        g.pop();
        return;
    }
    g.box_(0.0, 0.4, 0.0, 1.4, 1.1, 2.2, P2.od, 1, None);
    g.box_(0.0, 1.5, 0.5, 0.15, 0.4, 0.15, P2.black, 0, None);
    for s in [-1.0, 1.0] {
        g.push(s * 0.75, 0.32, -0.5, 0.0, 0.0, PI / 2.0, 1.0);
        g.cyl(0.0, -0.1, 0.0, 0.32, 0.2, 6, P2.black, 0, 0.32, None);
        g.pop();
    }
    g.cyl(0.0, 0.0, 1.4, 0.05, 0.6, 4, S.dark, 0, 0.05, None);
    g.pop();
}

/// `stripe(g, x, y, z, w, h, d, c)`.
pub fn stripe(g: &mut Geo, x: f64, y: f64, z: f64, w: f64, h: f64, d: f64, cc: Col) {
    g.box_(x, y, z, w, h, d, cc, 1, None);
}

/// `berm(g, x, z, w0, d0, w1, d1, y0, y1, side = EARTH, top = GRASS)`: a truncated pyramid of earth.
pub fn berm(g: &mut Geo, x: f64, z: f64, w0: f64, d0: f64, w1: f64, d1: f64, y0: f64, y1: f64, side: Col, top: Col) {
    let a = [[-w0 / 2.0, -d0 / 2.0], [w0 / 2.0, -d0 / 2.0], [w0 / 2.0, d0 / 2.0], [-w0 / 2.0, d0 / 2.0]];
    let b = [[-w1 / 2.0, -d1 / 2.0], [w1 / 2.0, -d1 / 2.0], [w1 / 2.0, d1 / 2.0], [-w1 / 2.0, d1 / 2.0]];
    for i in 0..4 {
        let j = (i + 1) % 4;
        g.quad(
            [x + a[j][0], y0, z + a[j][1]],
            [x + a[i][0], y0, z + a[i][1]],
            [x + b[i][0], y1, z + b[i][1]],
            [x + b[j][0], y1, z + b[j][1]],
            side,
        );
    }
    g.quad(
        [x + b[3][0], y1, z + b[3][1]],
        [x + b[2][0], y1, z + b[2][1]],
        [x + b[1][0], y1, z + b[1][1]],
        [x + b[0][0], y1, z + b[0][1]],
        top,
    );
}

/// `slab(g, x, z, w, d, h, sx, sz, k, c, top)`: a slanted ceramic slab (fine: chamfered, panelled).
pub fn slab(g: &mut Geo, x: f64, z: f64, w: f64, d: f64, h: f64, sx: f64, sz: f64, k: f64, cc: Col, top: Option<Col>) {
    let b = [[-w / 2.0, -d / 2.0], [w / 2.0, -d / 2.0], [w / 2.0, d / 2.0], [-w / 2.0, d / 2.0]];
    let t = b.map(|[u, v]| [u * k + sx, v * k + sz]);
    if fine() {
        let ch = m::min(0.35, h * 0.08);
        let l = |p: [f64; 2], q: [f64; 2], f: f64| [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
        let (cx, cz) = (sx / 2.0, sz / 2.0);
        let mid: [[f64; 2]; 4] = std::array::from_fn(|i| l(b[i], t[i], (h - ch) / h));
        let tc = [
            (((0.0 + t[0][0]) + t[1][0]) + t[2][0] + t[3][0]) / 4.0,
            (((0.0 + t[0][1]) + t[1][1]) + t[2][1] + t[3][1]) / 4.0,
        ];
        let tp: [[f64; 2]; 4] =
            std::array::from_fn(|i| l(t[i], tc, ch / m::max(0.5, m::hypot2(t[i][0] - tc[0], t[i][1] - tc[1]))));
        let o = g.at(x + cx, h * 0.45, z + cz);
        let pp = |g: &Geo, p: [f64; 2], y: f64| g.at(x + p[0], y, z + p[1]);
        let (g2, ft) = (shade(cc, 0.55), shade(cc, 0.8));
        for i in 0..4 {
            let j = (i + 1) % 4;
            let fc = if i % 2 == 1 { cc } else { shade(cc, 0.9) };
            let (q0, q1, q2, q3) = (pp(g, b[i], 0.0), pp(g, b[j], 0.0), pp(g, mid[j], h - ch), pp(g, mid[i], h - ch));
            quad_o(g, q0, q1, q2, q3, fc, o);
            let (q0, q1, q2, q3) = (pp(g, mid[i], h - ch), pp(g, mid[j], h - ch), pp(g, tp[j], h), pp(g, tp[i], h));
            quad_o(g, q0, q1, q2, q3, shade(fc, 1.08), o);
            let fx = (b[i][0] + b[j][0]) / 2.0 - cx;
            let fz = (b[i][1] + b[j][1]) / 2.0 - cz;
            let fl = crate::or(m::hypot2(fx, fz), 1.0);
            let (ox, oz) = (fx / fl * 0.015, fz / fl * 0.015);
            let e = |p: [f64; 2], q: [f64; 2], y: f64| {
                let f = y / h;
                let a = l(p, q, f);
                [a[0] + ox, a[1] + oz]
            };
            let band = |g: &mut Geo, y: f64, hh: f64, col_: Col| {
                let (q0, q1, q2, q3) = (
                    pp(g, e(b[i], t[i], y), y),
                    pp(g, e(b[j], t[j], y), y),
                    pp(g, e(b[j], t[j], y + hh), y + hh),
                    pp(g, e(b[i], t[i], y + hh), y + hh),
                );
                quad_o(g, q0, q1, q2, q3, col_, o);
            };
            band(g, 0.0, m::min(0.5, h * 0.12), ft);
            let mut y = 1.6;
            while y < h - ch - 0.5 {
                band(g, y, 0.05, g2);
                y += 1.6;
            }
            let w2 = 0.03 / m::max(0.5, m::hypot2(b[j][0] - b[i][0], b[j][1] - b[i][1]));
            let (ma, mb, na, nb) = (
                l(b[i], b[j], 0.5 - w2),
                l(b[i], b[j], 0.5 + w2),
                l(mid[i], mid[j], 0.5 - w2),
                l(mid[i], mid[j], 0.5 + w2),
            );
            let (q0, q1, q2, q3) = (
                pp(g, [ma[0] + ox, ma[1] + oz], 0.5),
                pp(g, [mb[0] + ox, mb[1] + oz], 0.5),
                pp(g, [nb[0] + ox, nb[1] + oz], h - ch),
                pp(g, [na[0] + ox, na[1] + oz], h - ch),
            );
            quad_o(g, q0, q1, q2, q3, g2, o);
        }
        let (q0, q1, q2, q3) = (pp(g, tp[0], h), pp(g, tp[1], h), pp(g, tp[2], h), pp(g, tp[3], h));
        quad_o(g, q0, q1, q2, q3, top.unwrap_or_else(|| shade(cc, 1.05)), o);
        return;
    }
    for i in 0..4 {
        let j = (i + 1) % 4;
        g.quad(
            [x + b[j][0], 0.0, z + b[j][1]],
            [x + b[i][0], 0.0, z + b[i][1]],
            [x + t[i][0], h, z + t[i][1]],
            [x + t[j][0], h, z + t[j][1]],
            if i % 2 == 1 { cc } else { shade(cc, 0.9) },
        );
    }
    g.quad(
        [x + t[3][0], h, z + t[3][1]],
        [x + t[2][0], h, z + t[2][1]],
        [x + t[1][0], h, z + t[1][1]],
        [x + t[0][0], h, z + t[0][1]],
        top.unwrap_or_else(|| shade(cc, 1.05)),
    );
}

/// `hexPlinth(g, x, z, r, h, c)`.
pub fn hex_plinth(g: &mut Geo, x: f64, z: f64, r: f64, h: f64, cc: Col) {
    if fine() {
        g.cyl(x, -1.5, z, r, 1.5 + h * 0.55, 6, cc, 0, r, None);
        g.cyl(x, h * 0.55, z, r * 0.985, 0.06, 6, shade(cc, 0.5), 0, r * 0.985, None);
        g.cyl(x, h * 0.55 + 0.06, z, r * 0.99, h * 0.45 - 0.16, 6, shade(cc, 1.04), 0, r * 0.99, None);
        g.cyl(x, h - 0.1, z, r * 0.99, 0.1, 6, shade(cc, 1.1), 2, r * 0.94, Some(shade(cc, 1.1)));
        for k in 0..6 {
            let a = (k as f64 + 0.5) / 6.0 * PI * 2.0;
            let rr = r * m::cos(PI / 6.0) + 0.01;
            g.push(x + m::cos(a) * rr, 0.0, z - m::sin(a) * rr, a + PI / 2.0, 0.0, 0.0, 1.0);
            for i in 0..5 {
                g.box_(-0.6 + i as f64 * 0.3, h * 0.12, 0.0, 0.12, h * 0.3, 0.03, shade(cc, 0.6), 0, None);
            }
            g.pop();
        }
        return;
    }
    g.cyl(x, -1.5, z, r, h + 1.5, 6, cc, 2, r * 0.94, Some(shade(cc, 1.1)));
}

/// `shard(g, x, z, h, w, lean, yaw, c)`: a broken RUNAWAY plate.
pub fn shard(g: &mut Geo, x: f64, z: f64, h: f64, w: f64, lean: f64, yaw: f64, cc: Col) {
    g.push(x, 0.0, z, yaw, lean, 0.0, 1.0);
    g.pyramid(0.0, -0.3, 0.0, w, w * 0.5, h, cc);
    g.pop();
}

/// `sphere(g, x, y, z, R, seg, rings, c, lat0 = -PI / 2, c2 = null)`: a (part) sphere wound outward.
pub fn sphere(
    g: &mut Geo,
    x: f64,
    y: f64,
    z: f64,
    r: f64,
    seg: usize,
    rings: usize,
    cc: Col,
    lat0: f64,
    c2: Option<Col>,
) {
    let p = |i: usize, j: usize| -> P3 {
        let la = lat0 + (PI / 2.0 - lat0) * j as f64 / rings as f64;
        let lo = i as f64 / seg as f64 * PI * 2.0;
        [x + m::cos(la) * m::cos(lo) * r, y + m::sin(la) * r, z - m::cos(la) * m::sin(lo) * r]
    };
    let o = g.at(x, y, z);
    for j in 0..rings {
        for i in 0..seg {
            let at = |g: &Geo, q: P3| g.at(q[0], q[1], q[2]);
            let (a, b, c3, d) = (at(g, p(i, j)), at(g, p(i + 1, j)), at(g, p(i + 1, j + 1)), at(g, p(i, j + 1)));
            let col_ = match c2 {
                Some(c2) if (j + i) % 2 == 1 => c2,
                _ => cc,
            };
            if j == rings - 1 {
                tri_o(g, a, b, c3, col_, o);
            } else {
                quad_o(g, a, b, c3, d, col_, o);
            }
        }
    }
}

/// `bermFine(g, x, z, w0, d0, w1, d1, y0, y1, r, side = EARTH, top = GRASS)`: an earth berm as a soft mound.
pub fn berm_fine(
    g: &mut Geo,
    x: f64,
    z: f64,
    w0: f64,
    d0: f64,
    w1: f64,
    d1: f64,
    y0: f64,
    y1: f64,
    r: &mut Rng,
    side: Col,
    top: Col,
) {
    let mut rr = |a: f64, b: f64, rc: f64, y: f64, jit: f64, out: f64| -> Vec<P3> {
        let mut pts = Vec::with_capacity(12);
        for (sx, sz, a0) in [(1.0, 1.0, 0.0), (-1.0, 1.0, PI / 2.0), (-1.0, -1.0, PI), (1.0, -1.0, PI * 1.5)] {
            for k in 0..3 {
                let an = a0 + k as f64 * PI / 4.0;
                let (cx, cz) = (sx * (a - rc), sz * (b - rc));
                let px = x + cx + m::cos(an) * rc + (r.f() - 0.5) * jit + m::cos(an) * out;
                let py = y + (r.f() - 0.5) * jit * 0.6;
                let pz = z + cz + m::sin(an) * rc + (r.f() - 0.5) * jit + m::sin(an) * out;
                pts.push([px, py, pz]);
            }
        }
        pts
    };
    let t = [0.0, 0.38, 0.78, 1.0];
    let hy = y1 - y0;
    let mut rings: Vec<Vec<P3>> = Vec::with_capacity(4);
    for (i, &f) in t.iter().enumerate() {
        rings.push(rr(
            w0 / 2.0 + (w1 - w0) / 2.0 * f,
            d0 / 2.0 + (d1 - d0) / 2.0 * f,
            1.4 + (0.8 - 1.4) * f,
            y0 + hy * if i == 2 { 0.86 } else { f },
            if i == 1 || i == 2 { 0.35 } else { 0.0 },
            if i == 1 {
                0.25
            } else if i == 2 {
                0.2
            } else {
                0.0
            },
        ));
    }
    let ga = g.at(x, y0 + hy * 0.2, z);
    for i in 0..3 {
        for k in 0..12 {
            let k1 = (k + 1) % 12;
            let col_ = if i == 0 {
                side
            } else if i == 1 {
                mixc(side, top, 0.35 + r.f() * 0.3)
            } else {
                top
            };
            let at = |g: &Geo, q: P3| g.at(q[0], q[1], q[2]);
            let (a, b, c3, d) =
                (at(g, rings[i][k]), at(g, rings[i][k1]), at(g, rings[i + 1][k1]), at(g, rings[i + 1][k]));
            quad_o(g, a, b, c3, d, col_, ga);
        }
    }
    let cc = g.at(x, y1, z);
    for k in 0..12 {
        let (a, b) = (rings[3][(k + 1) % 12], rings[3][k]);
        let (pa, pb) = (g.at(a[0], a[1], a[2]), g.at(b[0], b[1], b[2]));
        g.tri_w(cc, pa, pb, top);
    }
}

/// `wedgeWall(g, xa, za, xb, zb, y0, ya, yb, t, c)`: a wall with a trapezoid elevation.
pub fn wedge_wall(g: &mut Geo, xa: f64, za: f64, xb: f64, zb: f64, y0: f64, ya: f64, yb: f64, t: f64, cc: Col) {
    let (dx, dz) = (xb - xa, zb - za);
    let l = m::hypot2(dx, dz);
    let (nx, nz) = (-dz / l * t / 2.0, dx / l * t / 2.0);
    let (a, b, a2, b2) =
        ([xa + nx, y0, za + nz], [xb + nx, y0, zb + nz], [xa - nx, y0, za - nz], [xb - nx, y0, zb - nz]);
    let (at_, bt, a2t, b2t) = ([a[0], ya, a[2]], [b[0], yb, b[2]], [a2[0], ya, a2[2]], [b2[0], yb, b2[2]]);
    let o = g.at((xa + xb) / 2.0, (y0 + m::min(ya, yb)) / 2.0, (za + zb) / 2.0);
    let w = |g: &Geo, q: P3| g.at(q[0], q[1], q[2]);
    let quads = [
        (a, b, bt, at_, cc),
        (a2, b2, b2t, a2t, cc),
        (at_, bt, b2t, a2t, shade(cc, 1.06)),
        (a, at_, a2t, a2, cc),
        (b, bt, b2t, b2, cc),
    ];
    for (p, q, s, u, col_) in quads {
        let (pp, qq, ss, uu) = (w(g, p), w(g, q), w(g, s), w(g, u));
        quad_o(g, pp, qq, ss, uu, col_, o);
    }
}

fn red_() -> Col {
    c(0xb02a22)
}

/// `sentryBox(g, x, z, r)`: a sentry box with a sandbag skirt and a barrier pole.
pub fn sentry_box(g: &mut Geo, x: f64, z: f64, r: &mut Rng) {
    g.push(x, 0.0, z, PI / 2.0, 0.0, 0.0, 1.0);
    if fine() {
        cabin_f(g, 1.4, 2.3, 1.4, P2.od2, &CabinOpts { wins: vec![[0.0, 0.9, 1.1, 0.7]], ..CabinOpts::default() });
        g.push(0.0, 0.0, 0.0, PI, 0.0, 0.0, 1.0);
        door_f(g, 0.0, 0.7, 0.75, 1.95, c(0x3a3e36), shade(P2.od2, 0.8), 0.12);
        g.pop();
        sandbags(g, -1.2, 1.0, 1.2, 1.0, 2, r);
        g.box_(1.0, 0.0, 0.1, 0.25, 1.0, 0.25, S.white, 1, None);
        g.box_(1.0, 1.0, 0.1, 0.3, 0.12, 0.3, S.dark, 0, None);
        for i in 0..6 {
            let fi = i as f64;
            pipe(
                g,
                [1.0, 1.06, -0.05 - fi * 0.55],
                [1.0, 1.06, -0.6 - fi * 0.55],
                0.06,
                8,
                if i % 2 == 1 { red_() } else { S.white },
                if i == 5 { 1 } else { 0 },
            );
        }
        g.box_(1.0, 0.86, 0.55, 0.3, 0.4, 0.4, S.dark, 1, None);
        g.box_(1.0, 0.0, -3.35, 0.2, 0.95, 0.2, S.white, 1, None);
        g.pop();
        return;
    }
    g.box_(0.0, 0.0, 0.0, 1.4, 2.3, 1.4, P2.od2, 1, None);
    g.box_(0.0, 2.3, 0.0, 1.6, 0.12, 1.6, S.dark, 0, None);
    g.quad([-0.45, 1.2, 0.71], [0.45, 1.2, 0.71], [0.45, 1.8, 0.71], [-0.45, 1.8, 0.71], c(0x2b3846));
    sandbags(g, -1.2, 1.0, 1.2, 1.0, 2, r);
    for i in 0..6 {
        g.push(1.0, 0.95, -0.4 - i as f64 * 0.55, 0.0, 0.0, 0.0, 1.0);
        g.box_(0.0, 0.0, 0.0, 0.12, 0.12, 0.55, if i % 2 == 1 { red_() } else { S.white }, 0, None);
        g.pop();
    }
    g.pop();
}

/// `latticeMast(g, x, y0, z, Hm, w0, w1, c, bay = 0.7)`: a guyed triangular lattice mast; returns its leg points.
pub fn lattice_mast(
    g: &mut Geo,
    x: f64,
    y0: f64,
    z: f64,
    hm: f64,
    w0: f64,
    w1: f64,
    cc: Col,
    bay: f64,
) -> impl Fn(usize, f64) -> P3 + use<> {
    let leg = move |k: usize, t: f64| -> P3 {
        let r = (w0 + (w1 - w0) * t) / 3f64.sqrt();
        let a = k as f64 * PI * 2.0 / 3.0 + PI / 6.0;
        [x + m::cos(a) * r, y0 + hm * t, z - m::sin(a) * r]
    };
    for k in 0..3 {
        pipe(g, leg(k, 0.0), leg(k, 1.0), 0.035, 5, cc, 0);
    }
    let n = m::round(hm / bay) as usize;
    for i in 0..n {
        for k in 0..3 {
            let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            let k1 = (k + 1) % 3;
            g.strut(leg(k, t0), leg(k1, t1), 0.022, cc);
            g.strut(leg(k, t1), leg(k1, t1), 0.022, cc);
        }
    }
    leg
}

// ------------------------------------------------------------------------------------------- the sites

/// The RUNAWAY style of a site (`rw`): the structure, its glowing seams, its ruin, and the moving parts.
#[derive(Default)]
pub struct RwBuild {
    pub s: Geo,
    pub g: Geo,
    pub ruin: Geo,
    pub core: Option<(Geo, P3)>,
    pub ring: Option<(Geo, P3)>,
    pub arm: Option<(Geo, P3)>,
    pub stack_tops: Option<Vec<P3>>,
}

/// What a site builder (`BUILD[kind](r)`) returns.
#[derive(Default)]
pub struct SiteBuild {
    pub h_: Geo,
    pub mil: Geo,
    pub civ: Geo,
    pub dmg: Geo,
    pub ruin: Geo,
    pub mast: Option<Geo>,
    pub beam: Option<(Geo, P3)>,
    pub ant: Option<(Geo, P3)>,
    /// the radar's chain-link reflector mesh (`antNet`)
    pub ant_net: Option<ChainNet>,
    pub flag_at: Option<P3>,
    pub band_at: Option<[f64; 4]>,
    pub stack_tops: Option<Vec<P3>>,
    pub h: f64,
    pub r: f64,
    pub rw: RwBuild,
}

/// `buildHQ(r)`: the HQ bunker in its berm (fine: buildHQFine), its clutter, damage and ruin, and the RUNAWAY node.
pub fn build_hq(r: &mut Rng) -> SiteBuild {
    if fine() {
        return build_hq_fine(r);
    }
    let (mut hg, mut mil, mut civ, mut dmg) = (Geo::new(), Geo::new(), Geo::new(), Geo::new());
    berm(&mut hg, 0.0, -1.0, 17.0, 13.0, 11.0, 8.0, -0.5, 3.0, P2.earth, P2.grass);
    hg.box_(0.0, -0.4, 5.4, 8.4, 3.0, 1.4, S.conc, 1, None);
    hg.box_(0.0, 2.6, 5.4, 8.8, 0.35, 1.8, S.conc2, 0, None);
    hg.quad([-1.0, 0.0, 6.12], [1.0, 0.0, 6.12], [1.0, 2.2, 6.12], [-1.0, 2.2, 6.12], c(0x3a3e36));
    for x in [-3.0, 3.0] {
        hg.quad([x - 0.8, 1.5, 6.12], [x + 0.8, 1.5, 6.12], [x + 0.8, 1.75, 6.12], [x - 0.8, 1.75, 6.12], P2.black);
    }
    hg.box_(0.0, 0.0, 6.3, 2.4, 0.15, 1.2, S.conc2, 1, None);
    hg.push(-1.0, 3.0, -1.5, 0.0, 0.0, 0.0, 1.0);
    hg.box_(0.0, 0.0, 0.0, 6.2, 2.6, 2.6, P2.od2, 1, None);
    hg.box_(0.0, 2.6, 0.0, 6.5, 0.15, 2.9, S.dark, 0, None);
    for x in [-2.0, 0.0, 2.0] {
        hg.quad([x - 0.5, 1.0, 1.32], [x + 0.5, 1.0, 1.32], [x + 0.5, 1.9, 1.32], [x - 0.5, 1.9, 1.32], c(0x2b3846));
    }
    hg.quad([2.5, 0.0, 1.32], [3.0, 0.0, 1.32], [3.0, 2.1, 1.32], [2.5, 2.1, 1.32], c(0x3a3e36));
    hg.pop();
    let mut mast = Geo::new();
    for i in 0..4usize {
        mast.strut(
            [3.5 + (i % 2) as f64 * 0.5, 3.0 + (i >> 1) as f64 * 0.0, -2.5 + (i >> 1) as f64 * 0.5],
            [3.75, 15.0, -2.25],
            0.08,
            S.steel,
        );
    }
    let mut y = 4.0;
    while y < 15.0 {
        mast.box_(3.75, y, -2.25, 0.5, 0.06, 0.5, S.steel, 0, None);
        y += 2.0;
    }
    mast.strut([-3.6, 3.0, -2.2], [-3.6, 10.0, -2.2], 0.05, S.dark);
    mast.strut([1.6, 5.6, -1.6], [1.6, 12.0, -1.6], 0.04, S.dark);
    hg.cyl(-5.4, 0.0, 6.6, 0.07, 9.5, 5, S.white, 0, 0.07, None);
    hg.cyl(-5.4, 9.5, 6.6, 0.14, 0.14, 6, c(0xd8b030), 2, 0.14, None);
    stripe(&mut hg, 0.0, 2.95, 6.16, 8.8, 0.25, 0.02, S.white);
    hq_clutter(&mut mil, r);
    land_rover(&mut civ, 7.0, 6.0, 0.4);
    civ.cyl(4.5, 0.0, 7.5, 0.06, 1.6, 4, P2.woodc, 0, 0.06, None);
    civ.box_(4.5, 1.2, 7.5, 1.4, 0.9, 0.06, c(0x2a5a2a), 0, None);
    for x in [-3.5, 3.5] {
        civ.cyl(x, 0.0, 7.6, 0.45, 0.5, 8, S.conc2, 2, 0.45, None);
        civ.blob(x, 0.75, 7.6, 0.45, 0.3, 0.45, c(0xc84a6a), Some(c(0x4a8a3a)));
    }
    dmg.box_(-1.5, 0.6, 6.13, 3.2, 1.6, 0.03, P2.char_, 1, None);
    dmg.box_(-1.0, 5.65, -1.5, 3.5, 0.06, 2.7, P2.char_, 0, None);
    dmg.box_(2.3, 2.9, 5.0, 2.5, 0.2, 1.4, P2.char2, 1, None);
    dmg.strut([3.75, 3.0, -2.25], [11.0, 1.2, -7.0], 0.12, S.steel);
    dmg.strut([-3.6, 3.0, -2.2], [-3.2, 7.0, -2.0], 0.05, S.dark);
    let mut ruin = Geo::new();
    berm(&mut ruin, 0.0, -1.0, 17.0, 13.0, 10.0, 7.0, -0.5, 1.8, c(0x4a4434), c(0x3e3a2e));
    for _ in 0..9 {
        let (px, pz, yaw, pitch, roll) =
            ((r.f() - 0.5) * 9.0, 4.0 + r.f() * 3.0, r.f() * 6.0, (r.f() - 0.5) * 0.6, (r.f() - 0.5) * 0.6);
        ruin.push(px, 0.0, pz, yaw, pitch, roll, 1.0);
        let (w, h, d) = (0.8 + r.f() * 2.2, 0.4 + r.f() * 1.0, 0.6 + r.f() * 1.2);
        let cc = if r.f() < 0.5 { S.conc2 } else { P2.char2 };
        ruin.box_(0.0, -0.2, 0.0, w, h, d, cc, 1, None);
        ruin.pop();
    }
    ruin.push(-1.0, 1.8, -1.5, 0.3, 0.25, 0.1, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 6.0, 0.9, 2.6, P2.char_, 1, None);
    ruin.pop();
    ruin.strut([3.5, 1.5, -2.5], [12.0, 0.3, -4.0], 0.15, P2.char_);
    ruin.cyl(-5.4, 0.0, 6.6, 0.07, 4.5, 5, P2.char_, 0, 0.07, None);
    let rw = rw_hq(r);
    SiteBuild {
        h_: hg,
        mil,
        civ,
        dmg,
        ruin,
        mast: Some(mast),
        flag_at: Some([-5.4, 9.2, 6.6]),
        band_at: Some([0.0, 2.95, 6.2, 8.8]),
        h: 12.0,
        r: 8.0,
        rw,
        ..SiteBuild::default()
    }
}

/// The task force's clutter round the HQ (the same calls in both styles).
fn hq_clutter(mil: &mut Geo, r: &mut Rng) {
    sandbags(mil, -4.5, 7.2, -1.4, 7.6, 3, r);
    sandbags(mil, 1.4, 7.6, 4.5, 7.2, 3, r);
    sandbags(mil, -6.5, 3.0, -6.8, 7.0, 2, r);
    jeep(mil, 7.5, 6.5, 0.3);
    deuce(mil, -9.5, 1.5, 0.1, true);
    camo_net(mil, -9.5, 1.0, 5.0, 8.5, 3.6, r);
    generator(mil, 7.0, 1.5, 1.2);
    drums(mil, 8.5, -2.0, 5, r, P2.od);
    floodlight(mil, 6.5, -5.0);
}

fn build_hq_fine(r: &mut Rng) -> SiteBuild {
    let (mut hg, mut mil, mut civ, mut dmg) = (Geo::new(), Geo::new(), Geo::new(), Geo::new());
    let hb = |x: f64, z: f64| {
        m::max(
            0.0,
            3.0 - 3.5
                * m::max(
                    m::min(1.0, m::max(0.0, (x.abs() - 5.5) / 3.0)),
                    m::min(1.0, m::max(0.0, ((z + 1.0).abs() - 4.0) / 2.5)),
                ),
        )
    };
    berm_fine(&mut hg, 0.0, -1.0, 17.0, 13.0, 11.0, 8.0, -0.5, 3.0, r, P2.earth, P2.grass);
    let (fc, fc2, y0, zf, zb) = (S.conc, S.conc2, -0.4, 6.1, 4.7);
    let dep = zf - zb;
    let zc = (zf + zb) / 2.0;
    let bx = |g: &mut Geo, xa: f64, xb: f64, ya: f64, yb: f64, col_: Col, sk: u32| {
        g.box_((xa + xb) / 2.0, ya, zc, xb - xa, yb - ya, dep, col_, sk, None);
    };
    for s in [-1.0, 1.0] {
        let p = s > 0.0;
        bx(&mut hg, if p { 3.8 } else { -4.2 }, if p { 4.2 } else { -3.8 }, y0, 2.6, fc, 1);
        bx(&mut hg, if p { 1.1 } else { -2.2 }, if p { 2.2 } else { -1.1 }, y0, 2.6, fc, 1);
        bx(&mut hg, if p { 2.2 } else { -3.8 }, if p { 3.8 } else { -2.2 }, y0, 1.5, fc, 1);
        bx(&mut hg, if p { 2.2 } else { -3.8 }, if p { 3.8 } else { -2.2 }, 1.75, 2.6, fc, 0);
        hg.quad(
            [s * 3.0 - 0.8, 1.5, zf - 0.7],
            [s * 3.0 + 0.8, 1.5, zf - 0.7],
            [s * 3.0 + 0.8, 1.75, zf - 0.7],
            [s * 3.0 - 0.8, 1.75, zf - 0.7],
            P2.black,
        );
        hg.box_(s * 3.0, 1.42, zf + 0.04, 1.8, 0.08, 0.12, fc2, 0, None);
        wedge_wall(&mut hg, s * 4.2, zf - 0.15, s * 6.9, zf - 2.0, y0, 2.6, 0.2, 0.3, fc2);
    }
    bx(&mut hg, -1.1, 1.1, 2.3, 2.6, fc, 0);
    hg.box_(0.0, 2.6, 5.4, 8.8, 0.35, 1.8, fc2, 0, None);
    hg.box_(0.0, 2.55, 6.24, 8.8, 0.05, 0.06, shade(fc2, 0.8), 0, None);
    hg.box_(0.0, 2.95, 6.07, 8.8, 0.2, 0.16, fc2, 0, None);
    let doorc = c(0x3a3e36);
    let dz = zf - 0.3;
    hg.quad([-1.1, 0.0, dz - 0.01], [1.1, 0.0, dz - 0.01], [1.1, 2.3, dz - 0.01], [-1.1, 2.3, dz - 0.01], S.dark);
    hg.box_(0.0, 0.0, dz + 0.03, 1.9, 2.2, 0.08, doorc, 1, None);
    for y in [0.45, 1.1, 1.75] {
        hg.box_(0.0, y, dz + 0.08, 1.78, 0.09, 0.05, shade(doorc, 0.9), 1, None);
    }
    for y in [0.3, 1.1, 1.9] {
        hg.cyl(-0.96, y, dz + 0.1, 0.045, 0.22, 6, S.dark, 3, 0.045, None);
    }
    hg.box_(0.72, 1.0, dz + 0.13, 0.06, 0.38, 0.06, S.steel, 0, None);
    hg.box_(0.62, 1.15, dz + 0.17, 0.3, 0.05, 0.05, S.steel, 0, None);
    for s in [-1.0, 1.0] {
        hg.box_(s * 1.07, 0.0, zf - 0.15, 0.07, 2.3, 0.3, S.steel, 1, None);
    }
    hg.box_(0.0, 2.24, zf - 0.15, 2.2, 0.07, 0.3, S.steel, 1, None);
    hg.box_(0.0, 0.0, 6.3, 2.4, 0.15, 1.2, fc2, 1, None);
    hg.box_(0.0, -0.02, 7.3, 3.2, 0.06, 0.9, fc2, 1, None);
    hg.box_(0.0, 0.04, 6.95, 2.2, 0.02, 0.12, P2.black, 0, None);
    hg.box_(0.0, 2.42, zf + 0.06, 0.32, 0.18, 0.12, S.dark, 0, None);
    hg.box_(0.0, 2.45, zf + 0.125, 0.22, 0.1, 0.01, c(0xf0eccc), 0, None);
    pipe(&mut hg, [-2.0, -0.2, zf + 0.04], [-2.0, 2.6, zf + 0.04], 0.025, 5, S.steel, 0);
    hg.box_(-2.0, 1.2, zf + 0.06, 0.16, 0.22, 0.08, S.dark, 0, None);
    hg.box_(1.65, 1.35, zf + 0.01, 0.6, 0.42, 0.02, S.white, 0, None);
    hg.box_(1.65, 1.62, zf + 0.022, 0.6, 0.1, 0.01, c(0xa8281e), 0, None);
    for i in 0..=6 {
        let fi = i as f64;
        pipe(&mut hg, [-4.2 + fi * 1.4, 2.95, 5.9], [-4.2 + fi * 1.4, 4.05, 5.9], 0.025, 5, S.steel, 0);
    }
    for y in [3.6, 4.05] {
        pipe(&mut hg, [-4.2, y, 5.9], [4.2, y, 5.9], 0.022, 5, S.steel, 0);
    }
    hg.push(-1.0, 3.0, -1.5, 0.0, 0.0, 0.0, 1.0);
    cabin_f(
        &mut hg,
        6.2,
        2.6,
        2.6,
        P2.od2,
        &CabinOpts {
            door: Some([1.45, 0.85]),
            wins: vec![[-2.2, 1.0, 0.95, 0.9], [-0.5, 1.0, 0.95, 0.9], [2.65, 0.5, 1.1, 0.7]],
            back_wins: vec![[0.0, 1.2, 0.95, 0.9]],
            door_c: None,
        },
    );
    hg.box_(1.45, -0.02, 1.7, 1.2, 0.14, 0.8, S.conc2, 1, None);
    pipe(&mut hg, [-2.6, 2.6, -0.6], [-2.6, 3.5, -0.6], 0.07, 8, S.dark, 2);
    hg.cyl(-2.6, 3.5, -0.6, 0.16, 0.04, 8, S.dark, 3, 0.16, None);
    hg.cyl(-2.6, 3.58, -0.6, 0.12, 0.12, 8, S.dark, 2, 0.02, None);
    hg.box_(2.9, 1.9, -1.32, 0.5, 0.35, 0.25, c(0x8a8e88), 1, None);
    hg.pop();
    let mut mast = Geo::new();
    let legs = lattice_mast(&mut mast, 3.75, 3.0, -2.25, 12.0, 0.55, 0.32, S.steel, 0.7);
    mast.box_(3.75, 2.9, -2.25, 0.9, 0.2, 0.9, fc2, 1, None);
    pipe(&mut mast, [3.75, 15.0, -2.25], [3.75, 18.0, -2.25], 0.025, 4, S.dark, 0);
    for a in [0.0, 2.1, 4.2] {
        mast.strut([3.75, 14.6, -2.25], [3.75 + m::cos(a) * 0.9, 14.1, -2.25 - m::sin(a) * 0.9], 0.02, S.dark);
    }
    mast.box_(3.75, 15.0, -2.25, 0.3, 0.06, 0.3, S.steel, 0, None);
    for (a, ad) in [(0.2, 10.0), (2.2, 10.0), (4.6, 7.9)] {
        let ax = 3.75 + m::cos(a) * ad;
        let az = -2.25 - m::sin(a) * ad;
        let ay = if ax.abs() < 4.3 && az > 4.6 { 2.95 } else { hb(ax, az) };
        mast.box_(ax, ay - 0.3, az, 0.6, 0.45, 0.6, fc2, 1, None);
        for t in [0.5, 0.97] {
            let k = (m::round(((a / (PI * 2.0 / 3.0)) + 3.0) % 3.0) % 3.0) as usize;
            let p = legs(k, t);
            mast.strut([ax, ay + 0.15, az], p, 0.012, S.dark);
        }
    }
    for [x, z, h0, h1] in [[-3.6, -2.2, 3.0, 10.0], [1.6, -1.6, 5.75, 12.0]] {
        mast.cyl(x, h0, z, 0.09, 0.3, 6, c(0xd8d4c0), 3, 0.09, None);
        mast.cyl(x, h0 + 0.3, z, 0.03, h1 - h0 - 0.3, 5, S.dark, 0, 0.008, None);
    }
    mast.strut([3.75, 14.8, -2.25], [-3.6, 9.6, -2.2], 0.01, S.dark);
    hg.box_(-5.4, -0.1, 6.6, 0.6, 0.3, 0.6, fc2, 1, None);
    hg.cyl(-5.4, 0.2, 6.6, 0.075, 9.3, 8, S.white, 0, 0.045, None);
    sphere(&mut hg, -5.4, 9.6, 6.6, 0.12, 8, 4, c(0xd8b030), -PI / 2.0, None);
    hg.strut([-5.33, 1.3, 6.6], [-5.36, 9.45, 6.6], 0.008, c(0xd8d4c8));
    hg.box_(-5.32, 1.25, 6.6, 0.03, 0.18, 0.05, S.steel, 0, None);
    hq_clutter(&mut mil, r);
    land_rover(&mut civ, 7.0, 6.0, 0.4);
    for x in [3.9, 5.1] {
        civ.cyl(x, 0.0, 7.5, 0.05, 1.7, 6, P2.woodc, 0, 0.05, None);
    }
    civ.box_(4.5, 1.15, 7.5, 1.4, 0.85, 0.05, c(0x2a5a2a), 0, None);
    civ.box_(4.5, 1.25, 7.53, 1.2, 0.6, 0.01, c(0xe8e4d4), 0, None);
    civ.box_(4.5, 2.0, 7.5, 1.6, 0.06, 0.25, P2.woodc, 0, None);
    for x in [-3.5, 3.5] {
        civ.cyl(x, 0.0, 7.6, 0.45, 0.5, 12, S.conc2, 2, 0.5, None);
        civ.cyl(x, 0.5, 7.6, 0.5, 0.06, 12, S.conc2, 3, 0.5, None);
        civ.blob(x, 0.75, 7.6, 0.45, 0.3, 0.45, c(0xc84a6a), Some(c(0x4a8a3a)));
    }
    dmg.box_(-1.5, 0.6, 6.13, 3.2, 1.6, 0.03, P2.char_, 1, None);
    dmg.box_(-1.0, 5.73, -1.5, 3.5, 0.06, 2.7, P2.char_, 0, None);
    dmg.box_(2.3, 3.0, 5.6, 2.5, 0.2, 1.0, P2.char2, 1, None);
    dmg.box_(-1.0, 3.4, -0.17, 2.2, 1.2, 0.02, P2.char_, 0, None);
    dmg.strut([3.75, 3.0, -2.25], [11.0, 1.2, -7.0], 0.12, S.steel);
    dmg.strut([-3.6, 3.0, -2.2], [-3.2, 7.0, -2.0], 0.05, S.dark);
    let mut ruin = Geo::new();
    berm_fine(&mut ruin, 0.0, -1.0, 17.0, 13.0, 10.0, 7.0, -0.5, 1.8, r, c(0x4a4434), c(0x3e3a2e));
    for _ in 0..14 {
        let (px, pz, yaw, pitch, roll) =
            ((r.f() - 0.5) * 9.0, 4.0 + r.f() * 3.0, r.f() * 6.0, (r.f() - 0.5) * 0.6, (r.f() - 0.5) * 0.6);
        ruin.push(px, 0.0, pz, yaw, pitch, roll, 1.0);
        let (w, h, d) = (0.5 + r.f() * 2.0, 0.3 + r.f() * 0.9, 0.4 + r.f() * 1.1);
        let cc = if r.f() < 0.5 { S.conc2 } else { P2.char2 };
        ruin.box_(0.0, -0.2, 0.0, w, h, d, cc, 1, None);
        ruin.pop();
    }
    for s in [-1.0, 1.0] {
        let h = 1.2 + r.f();
        ruin.box_(s * 3.4, -0.4, 5.4, 1.6, h, 1.4, S.conc2, 1, None);
    }
    ruin.push(-1.0, 1.8, -1.5, 0.3, 0.25, 0.1, 1.0);
    for [x, z] in [[-3.0, -1.2], [3.0, -1.2], [-3.0, 1.2], [3.0, 1.2], [0.0, 1.2]] {
        let h = 0.8 + r.f() * 1.2;
        ruin.box_(x, 0.0, z, 0.1, h, 0.1, P2.char_, 1, None);
    }
    ruin.box_(0.0, 0.0, 0.0, 6.0, 0.3, 2.6, P2.char_, 1, None);
    ruin.pop();
    ruin.strut([3.5, 1.5, -2.5], [12.0, 0.3, -4.0], 0.15, P2.char_);
    ruin.cyl(-5.4, 0.0, 6.6, 0.07, 4.5, 5, P2.char_, 0, 0.07, None);
    let rw = rw_hq(r);
    SiteBuild {
        h_: hg,
        mil,
        civ,
        dmg,
        ruin,
        mast: Some(mast),
        flag_at: Some([-5.4, 9.2, 6.6]),
        band_at: Some([0.0, 2.95, 6.2, 8.8]),
        h: 12.0,
        r: 8.0,
        rw,
        ..SiteBuild::default()
    }
}

/// `rwHQ(r)`: the RUNAWAY command node.
fn rw_hq(r: &mut Rng) -> RwBuild {
    let (mut s, mut g) = (Geo::new(), Geo::new());
    hex_plinth(&mut s, 0.0, 0.0, 7.5, 0.8, S.comp);
    slab(&mut s, -1.0, 0.0, 7.0, 6.0, 14.0, 1.2, -0.6, 0.55, S.cer, None);
    slab(&mut s, 3.6, 1.4, 3.2, 3.6, 6.5, -0.5, 0.4, 0.6, S.comp2, Some(S.cer2));
    slab(&mut s, -4.2, -2.0, 2.4, 2.4, 4.5, 0.4, 0.3, 0.5, S.cer2, None);
    s.box_(0.2, 14.0, -0.6, 2.4, 0.4, 2.0, S.comp, 0, None);
    for i in 0..3 {
        let fi = i as f64;
        s.push(-0.5 + fi * 0.7, 14.4, -0.6 + (fi - 1.0) * 0.4, 0.0, 0.0, 0.0, 1.0);
        s.blob(0.0, 0.3, 0.0, 0.32, 0.32, 0.32, S.comp2, Some(S.dark));
        s.pop();
    }
    for sg in [-1.0, 1.0] {
        s.push(sg * 2.6, 4.0, 0.0, 0.0, 0.0, sg * 0.35, 1.0);
        s.box_(0.0, 0.0, 0.0, 0.12, 6.0, 2.6, S.comp, 1, None);
        s.pop();
    }
    for [x, z] in [[-4.5, -3.0], [2.5, -3.0], [2.5, 3.0], [-4.5, 3.0]] {
        seam(&mut g, [x, 0.8, z], [x * 0.55 + 0.2, 14.0, z * 0.55 - 0.6], 0.08);
    }
    for i in 0..6 {
        let (a0, a1) = (i as f64 / 6.0 * PI * 2.0, (i + 1) as f64 / 6.0 * PI * 2.0);
        seam(&mut g, [m::cos(a0) * 7.6, 0.85, -m::sin(a0) * 7.6], [m::cos(a1) * 7.6, 0.85, -m::sin(a1) * 7.6], 0.1);
    }
    for i in 0..3 {
        let fi = i as f64;
        g.push(-0.5 + fi * 0.7, 14.45, -0.27 + (fi - 1.0) * 0.4, 0.0, 0.0, 0.0, 1.0);
        g.box_(0.0, 0.0, 0.0, 0.12, 0.12, 0.12, S.white, 0, None);
        g.pop();
    }
    let mut ruin = Geo::new();
    hex_plinth(&mut ruin, 0.0, 0.0, 7.5, 0.6, P2.deadc);
    slab(&mut ruin, -1.0, 0.0, 7.0, 6.0, 3.8, 0.4, -0.2, 0.75, P2.deadc, None);
    for i in 0..7 {
        let (sx, sz, h, w, lean, yaw) = (
            -1.0 + (r.f() - 0.5) * 6.0,
            (r.f() - 0.5) * 5.0,
            1.5 + r.f() * 3.5,
            1.0 + r.f(),
            (r.f() - 0.5) * 0.8,
            r.f() * 6.0,
        );
        shard(&mut ruin, sx, sz, h, w, lean, yaw, if i % 2 == 1 { P2.deadc } else { S.comp });
    }
    let mut core = Geo::new();
    core.push(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    core.blob(0.0, 0.0, 0.0, 0.9, 1.5, 0.9, S.white, None);
    core.pop();
    RwBuild { s, g, ruin, core: Some((core, [0.2, 17.5, -0.6])), ..RwBuild::default() }
}

// ------------------------------------------------------------------------------------------- buildFactionStructure

thread_local! {
    /// `siteSeed`: the process-wide counter each structure's seed comes from (`(siteSeed++) * 7919`).
    static SITE_SEED: Cell<u32> = const { Cell::new(1) };
}
/// Back to the state of a fresh module (`siteSeed = 1`): for a replay of the game's build order.
pub fn reset_site_seed() {
    SITE_SEED.with(|s| s.set(1));
}

/// `TEAMC` with RenderKit surface on: old paint.
pub fn team_hex(side: u8) -> u32 {
    match side {
        0 => 0x5f7f56,
        1 => 0x35557f,
        2 => 0xa3342a,
        _ => 0x888888,
    }
}

/// `BUILD[kind]`: the site builders ported so far.
fn build_kind(kind: &str, r: &mut Rng) -> SiteBuild {
    match kind {
        "hq" => build_hq(r),
        "fuel" => build_fuel(r),
        "factory" => build_depot(r),
        "radar" => build_radar(r),
        k => panic!("structures.js BUILD.{k}: not ported yet (findings/native-models-world.md)"),
    }
}

/// A site's state (`st`).
#[derive(Clone, Debug, PartialEq)]
pub struct SiteState {
    pub side: u8,
    /// "human" or "rw"
    pub style: &'static str,
    /// "intact", "damaged" or "destroyed"
    pub cond: &'static str,
    pub grow: f64,
    pub had_rw: bool,
    pub hp: f64,
    pub t: f64,
}

/// What buildFactionStructure returns: the model, the handles it animates, its state and `userData`.
pub struct FactionStructure {
    pub model: Model,
    pub kind: String,
    pub st: SiteState,
    /// war.js's numbers: height, radius (`B.r + 1`), the chimney tops
    pub h: f64,
    pub r: f64,
    pub stack_tops: Option<Vec<P3>>,
    pub human: ObjId,
    pub h_intact: ObjId,
    pub h_ruin: ObjId,
    pub h_dmg: ObjId,
    pub mil: ObjId,
    pub civ: ObjId,
    pub mast: Option<ObjId>,
    pub flag: Option<ObjId>,
    pub flag_cloth: Option<ObjId>,
    pub beam: Option<ObjId>,
    pub ant: Option<ObjId>,
    pub rw: ObjId,
    pub r_intact: ObjId,
    pub r_ruin: ObjId,
    pub glow: ObjId,
    pub ring: Option<ObjId>,
    pub core: Option<ObjId>,
    pub core_y: f64,
    pub arm: Option<ObjId>,
    pub r_shards: ObjId,
    /// material keys: the team paint, this site's glow (its colour pulses) and the dead glow
    pub team: String,
    pub glow_mat: String,
    pub glow_dead: String,
}

/// `o.rotation.<axis> = ...`: three keeps the quaternion in step (onRotationChange).
fn rot(o: &mut ngc_core::three::Object3D, f: impl FnOnce(&mut ngc_core::three::Euler)) {
    let mut e = o.rotation();
    f(&mut e);
    o.set_rotation(e);
}

fn box_geo(w: f64, h: f64, d: f64) -> ngc_geo::BufferGeometry {
    ngc_geo::primitives::box_geometry(w, h, d)
}

/// `buildFactionStructure(kind, side)` (RenderKit surface on): the 1980 site with its far level of detail, the
/// RUNAWAY style, the ruins and the shards, switched by side and condition.
pub fn build_faction_structure(kind: &str, side: u8) -> FactionStructure {
    let n = SITE_SEED.with(|s| {
        let v = s.get();
        s.set(v + 1);
        v
    });
    let seed = n as f64 * 7919.0;
    let mut r = Rng::new(seed);
    let mut b = build_kind(kind, &mut r);
    sentry_box(&mut b.mil, -(b.r + 4.5), b.r * 0.7 + 1.0, &mut r);
    for g in [&mut b.h_, &mut b.mil, &mut b.civ, &mut b.ruin, &mut b.dmg] {
        g.weather_all(0.0, 1.2, 0.3, 0.06);
    }
    b.rw.s.weather_all(0.0, 0.9, 0.12, 0.03);
    let mut f = coarse(|| {
        let mut r2 = Rng::new(seed);
        let mut f = build_kind(kind, &mut r2);
        sentry_box(&mut f.mil, -(f.r + 4.5), f.r * 0.7 + 1.0, &mut r2);
        for g in [&mut f.h_, &mut f.mil, &mut f.civ] {
            g.weather_all(0.0, 1.2, 0.3, 0.06);
        }
        f.rw.s.weather_all(0.0, 0.9, 0.12, 0.03);
        f
    });
    let mut md = Model::new();
    let solid = md.add_material(solid_material());
    let tm = Material {
        key: "team".into(),
        ..gamemats::pbr(
            Material::default,
            Some(team_hex(side)),
            &GmOpts { rk: Rk::Role("paint"), ..GmOpts::default() },
            "flat",
            None,
        )
    };
    let team = md.add_material(tm);
    let flag_w = md.add_material(flag_white_material());
    let glow_mat = md.add_material(glow_material("glow", false));
    let glow_dead = md.add_material(glow_material("glowDead", true));
    let root = md.root;
    // ---- 1980
    let human = md.add_group(root, "");
    let h_intact = md.add_group(human, "");
    let h_ruin = add_geo(&mut md, human, "", b.ruin.build(), &solid, true);
    let h_dmg = add_geo(&mut md, human, "", b.dmg.build(), &solid, true);
    lod_mesh(&mut md, h_intact, b.h_.build(), Some(f.h_.build()), &solid, true);
    let mil = lod_mesh(&mut md, h_intact, b.mil.build(), Some(f.mil.build()), &solid, true);
    let civ = lod_mesh(&mut md, h_intact, b.civ.build(), Some(f.civ.build()), &solid, true);
    let mast =
        b.mast.take().map(|mg| lod_mesh(&mut md, h_intact, mg.build(), f.mast.take().map(|x| x.build()), &solid, true));
    let (mut flag, mut flag_cloth) = (None, None);
    if let Some([x, y, z]) = b.flag_at {
        let fl = md.add_group(h_intact, "");
        md.graph[fl].position = ngc_core::three::Vector3::new(x, y, z);
        let fm = md.add_mesh(fl, "", box_geo(2.4, 1.5, 0.05), &team);
        md.graph[fm].position = ngc_core::three::Vector3::new(1.22, -0.7, 0.0);
        let sm = md.add_mesh(fl, "", box_geo(2.42, 0.3, 0.06), &flag_w);
        md.graph[sm].position = ngc_core::three::Vector3::new(1.22, -0.7, 0.0);
        flag = Some(fl);
        flag_cloth = Some(fm);
    }
    if let Some([x, y, z, w]) = b.band_at {
        let bm = md.add_mesh(h_intact, "", box_geo(w, 0.32, 0.08), &team);
        md.graph[bm].position = ngc_core::three::Vector3::new(x, y, z);
    }
    let beam = b.beam.take().map(|(bg, at)| {
        let o = md.add_group(h_intact, "");
        md.graph[o].position = ngc_core::three::Vector3::new(at[0], at[1], at[2]);
        add_geo(&mut md, o, "", bg.build(), &solid, true);
        o
    });
    let ant = b.ant.take().map(|(ag, at)| {
        let o = md.add_group(h_intact, "");
        md.graph[o].position = ngc_core::three::Vector3::new(at[0], at[1], at[2]);
        let far = f.ant.take().map(|(x, _)| x.build());
        lod_mesh(&mut md, o, ag.build(), far, &solid, true);
        if let Some(net) = b.ant_net.take()
            && let Some(geo) = net.geometry()
        {
            let key = chain_key(net.hw, net.color);
            if md.material(&key).is_none() {
                md.add_material(chain_material(net.hw, net.color));
                md.textures.push(chain_texture(net.hw, net.color));
            }
            md.add_mesh(o, "chainlink", geo, &key);
        }
        o
    });
    // ---- RUNAWAY
    let rw = md.add_group(root, "");
    let r_intact = md.add_group(rw, "");
    let r_ruin = add_geo(&mut md, rw, "", b.rw.ruin.build(), &solid, false);
    lod_mesh(&mut md, r_intact, b.rw.s.build(), Some(f.rw.s.build()), &solid, false);
    let glow = add_geo(&mut md, r_intact, "", b.rw.g.build(), &glow_mat, false);
    let ring = b.rw.ring.take().map(|(rg, at)| {
        let o = md.add_group(r_intact, "");
        md.graph[o].position = ngc_core::three::Vector3::new(at[0], at[1], at[2]);
        add_geo(&mut md, o, "", rg.build(), &solid, false);
        o
    });
    let mut core_y = 0.0;
    let core = b.rw.core.take().map(|(cg, at)| {
        let o = add_geo(&mut md, r_intact, "", cg.build(), &glow_mat, false);
        md.graph[o].position = ngc_core::three::Vector3::new(at[0], at[1], at[2]);
        core_y = at[1];
        o
    });
    let arm = b.rw.arm.take().map(|(ag, at)| {
        let o = md.add_group(r_intact, "");
        md.graph[o].position = ngc_core::three::Vector3::new(at[0], at[1], at[2]);
        add_geo(&mut md, o, "", ag.build(), &solid, false);
        o
    });
    let cyl = ngc_geo::primitives::cylinder_geometry_with(ngc_geo::primitives::CylinderParams {
        radius_top: b.r * 0.95,
        radius_bottom: b.r * 0.95,
        height: 0.2,
        radial_segments: 6.0,
        height_segments: 1.0,
        open_ended: true,
        ..Default::default()
    });
    let r_team = md.add_mesh(r_intact, "", cyl, &team);
    md.graph[r_team].position.y = 0.95;
    // shards left round a site the machines lost
    let mut shards = Geo::new();
    for i in 0..7 {
        let a = r.f() * 6.28;
        let d = b.r + 2.0 + r.f() * 4.0;
        let (h, w, lean, yaw) = (1.0 + r.f() * 2.2, 0.8 + r.f() * 0.8, (r.f() - 0.5) * 0.9, r.f() * 6.0);
        shard(&mut shards, m::cos(a) * d, m::sin(a) * d, h, w, lean, yaw, if i % 2 == 1 { P2.deadc } else { S.comp });
    }
    let r_shards = add_geo(&mut md, root, "", shards.build(), &solid, false);
    let stack_tops = b.stack_tops.take().or(b.rw.stack_tops.take());
    let mut fs = FactionStructure {
        model: md,
        kind: kind.to_string(),
        st: SiteState {
            side,
            style: if side == 2 { "rw" } else { "human" },
            cond: "intact",
            grow: 1.0,
            had_rw: false,
            hp: 1.0,
            t: 0.0,
        },
        h: b.h,
        r: b.r + 1.0,
        stack_tops,
        human,
        h_intact,
        h_ruin,
        h_dmg,
        mil,
        civ,
        mast,
        flag,
        flag_cloth,
        beam,
        ant,
        rw,
        r_intact,
        r_ruin,
        glow,
        ring,
        core,
        core_y,
        arm,
        r_shards,
        team,
        glow_mat,
        glow_dead,
    };
    fs.apply();
    if side == 2 {
        fs.st.style = "rw";
        fs.apply();
    }
    fs
}

impl FactionStructure {
    /// `apply()`: which parts show for the style, side and condition.
    pub fn apply(&mut self) {
        let hh = self.st.style == "human";
        let dead = self.st.cond == "destroyed";
        let dmg = self.st.cond == "damaged";
        let g = &mut self.model.graph;
        g[self.human].visible = hh || self.st.side == 2;
        g[self.h_intact].visible = hh && !dead;
        g[self.h_ruin].visible = (hh && dead) || !hh;
        g[self.h_dmg].visible = hh && dmg;
        g[self.rw].visible = !hh;
        g[self.r_intact].visible = !hh && !dead;
        g[self.r_ruin].visible = !hh && dead;
        g[self.r_shards].visible = hh && self.st.had_rw;
        g[self.mil].visible = self.st.side == 1;
        g[self.civ].visible = self.st.side == 0;
        if let Some(f) = self.flag {
            g[f].visible = !dmg;
        }
        if let Some(mm) = self.mast {
            g[mm].visible = !dmg;
        }
        let key = if dead { self.glow_dead.clone() } else { self.glow_mat.clone() };
        self.model.scene.meshes.get_mut(&self.glow).unwrap().material = key;
    }
    /// `setSide(side)`: the team paint, and the machines building over a ruin / the site taken back.
    pub fn set_side(&mut self, side: u8) {
        self.st.side = side;
        let c = Color::from_hex(team_hex(side) as f64);
        self.model.material_mut(&self.team).unwrap().color = c;
        if side == 2 && self.st.style != "rw" {
            self.st.style = "rw";
            self.st.grow = 0.0;
            if self.st.cond == "destroyed" {
                self.st.cond = "intact";
            }
        } else if side != 2 && self.st.style == "rw" {
            self.st.style = "human";
            self.st.had_rw = true;
            self.st.cond = if self.st.cond == "destroyed" { "destroyed" } else { "intact" };
        }
        self.apply();
    }
    /// `onHp(k)`: damaged below half (the smoke and scorch are the effects system's, given by `attach`).
    pub fn on_hp(&mut self, k: f64) {
        self.st.hp = k;
        if k < 0.5 && k > 0.0 && self.st.cond == "intact" {
            self.st.cond = "damaged";
            self.apply();
        }
    }
    /// `setState('intact' | 'destroyed')`.
    pub fn set_state(&mut self, state: &str) {
        if state == "destroyed" {
            self.st.cond = "destroyed";
        } else {
            self.st.cond = "intact";
            self.st.hp = 1.0;
            if self.st.style == "rw" {
                self.st.grow = 0.0;
            }
        }
        self.apply();
    }
    /// `tick(dt, t)`: the flag, beam, antenna, ring, core and arm, the machines growing, the glow pulsing. `gx` / `gz`:
    /// the structure's position (the JS reads `g.position`). The sparks (effects, `Math.random`) and the fence (main.js's
    /// ground) are not here.
    pub fn tick(&mut self, dt: f64, t: f64, gx: f64, gz: f64) {
        self.st.t = t;
        let g = &mut self.model.graph;
        if let (Some(f), Some(fc)) = (self.flag, self.flag_cloth)
            && g[f].visible
        {
            rot(&mut g[f], |e| e.y = m::sin(t * 2.1 + gx) * 0.35 - 0.3);
            rot(&mut g[fc], |e| e.y = m::sin(t * 5.0 + gz) * 0.08);
        }
        if let Some(bm) = self.beam
            && g[self.h_intact].visible
            && self.st.cond != "destroyed"
        {
            rot(&mut g[bm], |e| e.x = m::sin(t * 1.4 + gx) * 0.28);
        }
        if let Some(an) = self.ant
            && g[self.h_intact].visible
            && self.st.cond != "damaged"
        {
            rot(&mut g[an], |e| e.y += dt * 1.25);
        }
        if let Some(rg) = self.ring
            && g[self.r_intact].visible
        {
            rot(&mut g[rg], |e| e.y -= dt * 2.2);
        }
        if let Some(co) = self.core
            && g[self.r_intact].visible
        {
            rot(&mut g[co], |e| e.y += dt * 0.8);
            g[co].position.y = self.core_y + m::sin(t * 1.3) * 0.4;
        }
        if let Some(a) = self.arm
            && g[self.r_intact].visible
        {
            g[a].position.x = m::sin(t * 0.7) * 4.0;
        }
        if g[self.r_intact].visible {
            if self.st.grow < 1.0 {
                self.st.grow = m::min(1.0, self.st.grow + dt / 9.0);
                g[self.r_intact].scale = ngc_core::three::Vector3::new(1.0, m::max(0.02, self.st.grow), 1.0);
                let c = Color { r: 0.6 + 0.4 * m::sin(t * 12.0), g: 1.0, b: 1.0 };
                self.model.material_mut(&self.glow_mat).unwrap().color = c;
            } else {
                let p = 0.75 + 0.25 * m::sin(t * 1.7 + gx * 0.1);
                let f = if self.st.cond == "damaged" {
                    if m::sin(t * 23.0) * m::sin(t * 7.3) > 0.2 { 0.25 } else { 1.0 }
                } else {
                    1.0
                };
                let c = Color { r: 0.56 * p * f, g: 0.96 * p * f, b: 1.0 * p * f };
                self.model.material_mut(&self.glow_mat).unwrap().color = c;
            }
        }
    }
}

// ------------------------------------------------------------------------------------------- the fuel farm

/// `flange(g, a, b, rad, c)`: a short capped collar at a, along a -> b.
pub fn flange(g: &mut Geo, a: P3, b: P3, rad: f64, cc: Col) {
    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l = m::hypot3(dx, dy, dz);
    let t = 0.05 / l;
    pipe(
        g,
        [a[0] - dx * t, a[1] - dy * t, a[2] - dz * t],
        [a[0] + dx * t, a[1] + dy * t, a[2] + dz * t],
        rad,
        8,
        cc,
        3,
    );
}

/// `ring(g, x, y, z, R, a0, a1, n, rad, c)`: a pipe ring.
pub fn ring(g: &mut Geo, x: f64, y: f64, z: f64, r: f64, a0: f64, a1: f64, n: usize, rad: f64, cc: Col) {
    for i in 0..n {
        let p = a0 + (a1 - a0) * i as f64 / n as f64;
        let q = a0 + (a1 - a0) * (i + 1) as f64 / n as f64;
        pipe(g, [x + m::cos(p) * r, y, z - m::sin(p) * r], [x + m::cos(q) * r, y, z - m::sin(q) * r], rad, 4, cc, 0);
    }
}

/// `tankF(g, x, z, R, Hs, la, c)`: a vertical fixed-roof tank with its caged ladder at angle `la`.
fn tank_f(g: &mut Geo, x: f64, z: f64, rr: f64, hs: f64, la: f64, cc: Col) {
    g.cyl(x, -0.2, z, rr + 0.3, 0.45, 24, S.conc, 2, rr + 0.3, None);
    g.cyl(x, 0.25, z, rr, hs, 24, cc, 0, rr, None);
    let mut y = 0.25 + 1.1;
    while y < 0.25 + hs - 0.3 {
        g.cyl(x, y, z, rr + 0.008, 0.025, 24, shade(cc, 0.9), 0, rr + 0.008, None);
        y += 1.1;
    }
    let top = 0.25 + hs;
    g.cyl(x, top, z, rr + 0.03, 0.08, 24, shade(cc, 0.88), 0, rr + 0.03, None);
    g.cyl(x, top + 0.08, z, rr + 0.03, 0.42, 24, shade(cc, 0.95), 2, 0.55, None);
    for i in 0..12 {
        let a = i as f64 / 12.0 * PI * 2.0;
        pipe(
            g,
            [x + m::cos(a) * (rr - 0.08), top + 0.08, z - m::sin(a) * (rr - 0.08)],
            [x + m::cos(a) * (rr - 0.08), top + 1.15, z - m::sin(a) * (rr - 0.08)],
            0.022,
            4,
            S.steel,
            0,
        );
    }
    for y in [top + 0.62, top + 1.15] {
        ring(g, x, y, z, rr - 0.08, 0.0, PI * 2.0, 16, 0.022, S.steel);
    }
    let (lx, lz) = (x + m::cos(la) * (rr + 0.25), z - m::sin(la) * (rr + 0.25));
    let (tx, tz, ox, oz) = (-m::sin(la), -m::cos(la), m::cos(la), -m::sin(la));
    for s in [-1.0, 1.0] {
        pipe(
            g,
            [lx + tx * s * 0.22, 0.2, lz + tz * s * 0.22],
            [lx + tx * s * 0.22, top + 1.15, lz + tz * s * 0.22],
            0.025,
            4,
            S.steel,
            0,
        );
    }
    let mut y = 0.5;
    while y < top + 0.9 {
        g.strut([lx - tx * 0.22, y, lz - tz * 0.22], [lx + tx * 0.22, y, lz + tz * 0.22], 0.025, S.steel);
        y += 0.3;
    }
    let (cx, cz) = (lx + ox * 0.36, lz + oz * 0.36);
    let mut y = 2.2;
    while y < top + 1.0 {
        for k in 0..6 {
            let a0 = la - PI / 2.0 - 0.3 + k as f64 / 6.0 * (PI + 0.6);
            let a1 = la - PI / 2.0 - 0.3 + (k + 1) as f64 / 6.0 * (PI + 0.6);
            g.strut(
                [cx + m::cos(a0) * 0.38, y, cz - m::sin(a0) * 0.38],
                [cx + m::cos(a1) * 0.38, y, cz - m::sin(a1) * 0.38],
                0.02,
                S.steel,
            );
        }
        y += 0.7;
    }
    for a in [la - 0.9, la, la + 0.9] {
        g.strut(
            [cx + m::cos(a) * 0.38, 2.2, cz - m::sin(a) * 0.38],
            [cx + m::cos(a) * 0.38, top + 0.9, cz - m::sin(a) * 0.38],
            0.02,
            S.steel,
        );
    }
    pipe(g, [x, top + 0.45, z], [x, top + 0.95, z], 0.08, 8, S.steel, 0);
    pipe(g, [x, top + 0.95, z], [x + 0.25, top + 0.85, z], 0.08, 8, S.steel, 0);
    g.cyl(x + 0.25, top + 0.6, z, 0.13, 0.25, 8, S.steel, 3, 0.13, None);
    let ma = la + 2.2;
    g.push(x + m::cos(ma) * rr, 0.95, z - m::sin(ma) * rr, ma, 0.0, 0.0, 1.0);
    g.push(0.0, 0.0, 0.0, 0.0, 0.0, PI / 2.0, 1.0);
    g.cyl(0.0, -0.08, 0.0, 0.32, 0.12, 12, shade(cc, 0.9), 3, 0.32, None);
    g.pop();
    g.pop();
    let ga = la - 0.7;
    g.push(x + m::cos(ga) * (rr + 0.02), 0.0, z - m::sin(ga) * (rr + 0.02), ga - PI / 2.0, 0.0, 0.0, 1.0);
    g.box_(0.0, 0.4, 0.03, 0.18, hs - 0.6, 0.03, S.white, 1, None);
    g.box_(0.0, 0.4 + (hs - 0.6) * 0.62, 0.05, 0.12, 0.05, 0.02, c(0xa8281e), 0, None);
    g.pop();
}

/// `valveF(g, p, yaw, c)`: a gate valve with its handwheel.
fn valve_f(g: &mut Geo, p: P3, yaw: f64) {
    let cc = c(0xa8281e);
    g.push(p[0], p[1], p[2], yaw, 0.0, 0.0, 1.0);
    g.box_(0.0, -0.15, 0.0, 0.26, 0.3, 0.2, S.steel, 0, None);
    g.box_(0.0, 0.15, 0.0, 0.14, 0.2, 0.14, S.steel, 0, None);
    g.cyl(0.0, 0.35, 0.0, 0.02, 0.2, 4, S.steel, 0, 0.02, None);
    ring(g, 0.0, 0.55, 0.0, 0.17, 0.0, PI * 2.0, 8, 0.018, cc);
    g.strut([-0.17, 0.55, 0.0], [0.17, 0.55, 0.0], 0.02, cc);
    g.pop();
}

const BUND: [[f64; 4]; 4] =
    [[0.0, -6.5, 17.0, 1.6], [0.0, 6.5, 17.0, 1.6], [-8.3, 0.0, 1.6, 11.4], [8.3, 0.0, 1.6, 11.4]];

/// The pumpjack's walking beam (both styles start the same).
fn pump_beam() -> Geo {
    let mut beam = Geo::new();
    beam.box_(-0.2, -0.25, 0.0, 0.4, 0.5, 6.0, c(0xd0a020), 0, None);
    beam.push(0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 1.0);
    beam.box_(0.0, -1.4, 0.2, 0.5, 1.8, 0.8, c(0xd0a020), 1, None);
    beam.pop();
    beam.box_(0.0, -1.2, -2.8, 0.6, 1.0, 0.9, S.dark, 0, None);
    beam
}

/// `buildFuel(r)`: the bunded tank farm, pump house and pumpjack (fine: buildFuelFine), and the RUNAWAY siphon.
pub fn build_fuel(r: &mut Rng) -> SiteBuild {
    let (mut hg, mut mil, mut civ, mut dmg, mut ruin) = (Geo::new(), Geo::new(), Geo::new(), Geo::new(), Geo::new());
    let fine_ = fine();
    for [x, z, w, d] in BUND {
        berm(&mut hg, x, z, w + 1.2, d + 1.2, w - 0.4, d * 0.4, -0.3, 1.2, P2.earth, P2.grass);
    }
    let mut beam = pump_beam();
    if fine_ {
        let tanks = [[-4.5, -2.2, 0.8], [1.2, -2.2, 2.4], [-1.6, 3.0, 2.0]];
        let tc = surf(c(0xd8d8cc), SURF::METAL);
        for [x, z, la] in tanks {
            tank_f(&mut hg, x, z, 2.3, 4.4, la, tc);
        }
        let pc = surf(c(0x8a7a3a), SURF::METAL);
        let mm = [5.2, 0.9, 4.6];
        for [x, z, _] in tanks {
            let (dx, dz) = (mm[0] - x, mm[2] - z);
            let l = m::hypot2(dx, dz);
            let (ux, uz) = (dx / l, dz / l);
            let a = [x + ux * 2.3, 0.9, z + uz * 2.3];
            let v = [x + ux * 3.1, 0.9, z + uz * 3.1];
            let yaw = m::atan2(-uz, ux);
            flange(&mut hg, a, v, 0.17, S.steel);
            pipe(&mut hg, a, mm, 0.1, 8, pc, 0);
            flange(&mut hg, v, mm, 0.16, S.steel);
            valve_f(&mut hg, [x + ux * 3.4, 0.9, z + uz * 3.4], yaw);
            flange(&mut hg, [x + ux * 3.7, 0.9, z + uz * 3.7], mm, 0.16, S.steel);
            let mut s = 4.6;
            while s < l - 0.8 {
                let (px, pz) = (x + ux * s, z + uz * s);
                hg.push(px, 0.0, pz, yaw, 0.0, 0.0, 1.0);
                hg.box_(0.0, -0.1, 0.0, 0.25, 0.25, 0.6, S.conc2, 1, None);
                for q in [-0.18, 0.18] {
                    hg.box_(0.0, 0.15, q, 0.06, 0.65, 0.06, S.steel, 1, None);
                }
                hg.box_(0.0, 0.76, 0.0, 0.06, 0.06, 0.42, S.steel, 0, None);
                hg.pop();
                s += 2.4;
            }
        }
        pipe(&mut hg, [mm[0], 0.9, mm[2] - 0.6], [mm[0], 0.9, mm[2] + 0.3], 0.16, 8, pc, 3);
        hg.push(6.0, 0.0, 5.5, 0.0, 0.0, 0.0, 1.0);
        let ph = c(0xc8c0a8);
        hg.box_(0.0, -0.1, 0.0, 4.4, 0.2, 3.4, S.conc2, 1, None);
        hg.box_(0.0, 0.1, 0.0, 4.2, 2.7, 3.2, ph, 1, None);
        hg.gable(0.0, 2.8, 0.0, 4.2, 3.2, 0.7, surf(c(0x7d8288), SURF::CORRUGATED), Some(ph), 0.3);
        hg.box_(0.0, 3.48, 0.0, 4.9, 0.08, 0.16, shade(c(0x7d8288), 0.85), 0, None);
        door_f(&mut hg, -0.6, 1.6, 1.0, 2.05, c(0x2f5a3a), shade(ph, 0.85), 0.12);
        hg.box_(1.0, 1.7, 1.6, 0.7, 0.5, 0.04, S.dark, 0, None);
        for i in 0..5 {
            hg.box_(1.0, 1.73 + i as f64 * 0.09, 1.63, 0.66, 0.03, 0.04, shade(ph, 0.8), 0, None);
        }
        hg.push(0.0, 0.0, 0.0, PI / 2.0, 0.0, 0.0, 1.0);
        window_f(&mut hg, 0.0, 1.1, 2.1, 0.8, 0.7, S.white, 1, S.conc2);
        hg.pop();
        hg.box_(1.5, 0.1, 1.62, 0.8, 0.5, 0.02, S.white, 0, None);
        hg.box_(1.5, 0.48, 1.635, 0.8, 0.1, 0.01, c(0xa8281e), 0, None);
        hg.pop();
        for x in [-1.4, 1.4] {
            hg.cyl(x, 0.0, -7.75, 0.05, 1.7, 6, S.steel, 2, 0.05, None);
        }
        hg.box_(0.0, 0.95, -7.75, 3.0, 0.75, 0.05, S.white, 0, None);
        hg.box_(0.0, 1.5, -7.72, 3.0, 0.14, 0.01, c(0xa8281e), 0, None);
        hg.box_(0.0, 1.05, -7.72, 2.2, 0.08, 0.01, S.dark, 0, None);
        hg.box_(0.0, 1.25, -7.72, 1.6, 0.08, 0.01, S.dark, 0, None);
        hg.push(6.8, 0.0, -4.8, 0.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 0.0, 0.0, 1.2, 1.4, 0.4, c(0xa8281e), 1, None);
        for x in [-0.3, 0.3] {
            hg.cyl(x, 0.2, 0.3, 0.09, 0.6, 8, c(0xb02a22), 2, 0.09, None);
        }
        hg.box_(0.0, 1.1, 0.21, 0.9, 0.2, 0.02, S.white, 0, None);
        hg.pop();
        hg.push(-3.0, 0.0, -11.0, 0.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, -0.1, 0.0, 1.9, 0.25, 7.0, S.conc2, 1, None);
        hg.box_(0.0, 0.15, 0.0, 1.6, 0.35, 6.5, S.steel, 1, None);
        for s in [-1.0, 1.0] {
            for zz in [0.6, -0.6] {
                pipe(&mut hg, [s * 0.65, 0.5, zz], [0.0, 4.6, 0.0], 0.07, 6, c(0x8a7a2a), 0);
            }
        }
        for s in [-1.0, 1.0] {
            hg.strut([s * 0.65, 2.3, 0.6], [s * 0.65, 2.3, -0.6], 0.06, c(0x8a7a2a));
        }
        hg.box_(0.0, 0.5, -2.5, 1.3, 1.0, 1.4, c(0x3a5a3a), 1, None);
        hg.box_(0.7, 0.6, -1.6, 0.12, 1.6, 1.2, c(0xd0a020), 1, None);
        hg.cyl(0.0, 0.5, 3.0, 0.25, 0.3, 10, S.steel, 2, 0.25, None);
        hg.cyl(0.0, 0.8, 3.0, 0.1, 0.9, 8, S.steel, 2, 0.1, None);
        hg.cyl(0.0, 1.0, 3.0, 0.18, 0.1, 8, S.steel, 3, 0.18, None);
        hg.pop();
        beam.cyl(0.0, -0.3, 0.0, 0.12, 0.1, 8, S.dark, 3, 0.12, None);
        for s in [-1.0, 1.0] {
            beam.strut([s * 0.08, -1.0, 3.3], [s * 0.04, -3.6, 3.3], 0.025, S.dark);
        }
    } else {
        let tanks = [[-4.5, -2.2], [1.2, -2.2], [-1.6, 3.0]];
        for [x, z] in tanks {
            hg.cyl(x, -0.2, z, 2.6, 0.45, 12, S.conc, 2, 2.6, None);
            hg.cyl(x, 0.25, z, 2.3, 4.4, 12, c(0xd8d8cc), 0, 2.3, None);
            hg.cyl(x, 4.65, z, 2.3, 0.5, 12, c(0xc8c8bc), 2, 1.5, None);
            hg.strut([x + 2.32, 0.3, z], [x + 2.32, 4.7, z], 0.06, S.steel);
            let mut y = 0.6;
            while y < 4.6 {
                hg.box_(x + 2.4, y, z, 0.04, 0.04, 0.5, S.steel, 0, None);
                y += 0.45;
            }
        }
        for [x, z] in tanks {
            hg.push(x, 0.9, z, 0.0, 0.0, 0.0, 1.0);
            hg.strut([0.0, 0.0, 0.0], [5.8 - x, 0.0, 5.5 - z], 0.24, S.steel);
            hg.pop();
        }
        hg.push(6.0, 0.0, 5.5, 0.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 0.0, 0.0, 4.2, 2.8, 3.2, c(0xc8c0a8), 1, None);
        hg.gable(0.0, 2.8, 0.0, 4.2, 3.2, 0.7, c(0x7d8288), Some(c(0xc8c0a8)), 0.2);
        hg.quad([-0.6, 0.0, 1.62], [0.6, 0.0, 1.62], [0.6, 2.0, 1.62], [-0.6, 2.0, 1.62], c(0x2f5a3a));
        hg.pop();
        hg.box_(0.0, 0.6, -7.8, 3.0, 0.15, 0.6, S.white, 0, None);
        hg.push(-3.0, 0.0, -11.0, 0.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 0.0, 0.0, 1.6, 0.5, 6.5, S.steel, 1, None);
        for s in [-1.0, 1.0] {
            hg.strut([s * 0.6, 0.5, 0.6], [0.0, 4.6, 0.0], 0.16, c(0x8a7a2a));
        }
        hg.box_(0.0, 0.5, -2.5, 1.3, 1.1, 1.4, c(0x3a5a3a), 1, None);
        hg.cyl(0.0, 0.0, 3.0, 0.2, 1.0, 6, S.steel, 2, 0.2, None);
        hg.pop();
    }
    sandbags(&mut mil, 4.0, -12.0, 7.0, -12.0, 3, r);
    sandbags(&mut mil, 7.0, -12.0, 7.0, -9.0, 3, r);
    deuce(&mut mil, 6.5, -15.0, PI / 2.0, false);
    mil.push(6.5, 0.0, -15.0, PI / 2.0, 0.0, 0.0, 1.0);
    if fine_ {
        mil.push(0.0, 1.6, -1.0, PI / 2.0, 0.0, 0.0, 1.0);
        mil.cyl_x(0.0, 0.5, 0.0, 0.95, 4.0, 16, P2.od2, Some(P2.od));
        for xx in [-1.2, 0.0, 1.2] {
            mil.cyl_x(xx, 0.5, 0.0, 0.97, 0.05, 16, shade(P2.od2, 0.85), None);
        }
        mil.cyl(0.0, 1.42, 0.0, 0.25, 0.12, 10, S.dark, 2, 0.25, None);
    } else {
        mil.push(0.0, 0.0, 0.0, PI / 2.0, 0.0, 0.0, 1.0);
        mil.cyl_x(1.0, 1.7, 0.0, 1.0, 4.0, 10, P2.od2, Some(P2.od));
    }
    mil.pop();
    mil.pop();
    drums(&mut mil, -9.0, -10.0, 6, r, P2.od);
    floodlight(&mut mil, 10.0, 8.0);
    civ.push(6.5, 0.0, -15.0, PI / 2.0, 0.0, 0.0, 1.0);
    civ.box_(0.0, 0.5, 2.2, 2.2, 1.9, 1.7, c(0xe8e4d8), 1, None);
    civ.push(0.0, 0.0, 0.0, PI / 2.0, 0.0, 0.0, 1.0);
    civ.cyl_x(0.8, 1.6, 0.0, 1.1, 4.4, if fine_ { 16 } else { 10 }, c(0xd8d8cc), Some(S.white));
    civ.pop();
    civ.pop();
    drums(&mut civ, -9.0, -10.0, 4, r, c(0x2a5a8a));
    if fine_ {
        dmg.cyl(-4.5, 1.5, -2.2, 2.34, 1.6, 24, P2.char_, 0, 2.34, None);
        dmg.box_(6.0, 3.0, 5.5, 4.4, 0.1, 3.4, P2.char_, 0, None);
        dmg.cyl(1.2, 3.2, -2.2, 2.34, 1.0, 24, P2.char2, 0, 2.34, None);
    } else {
        dmg.cyl(-4.5, 1.5, -2.2, 2.33, 1.6, 12, P2.char_, 0, 2.33, None);
        dmg.box_(6.0, 2.85, 5.5, 4.4, 0.08, 3.4, P2.char_, 0, None);
    }
    for [x, z, w, d] in BUND {
        berm(&mut ruin, x, z, w + 1.2, d + 1.2, w - 0.4, d * 0.4, -0.3, 1.0, c(0x4a4434), c(0x3e3a2e));
    }
    let (s1, s2) = if fine_ { (16, 16) } else { (12, 10) };
    ruin.cyl(-4.5, 0.0, -2.2, 2.3, 1.6, s1, P2.char_, 0, 2.3, None);
    ruin.push(1.2, 1.4, -2.2, 0.6, 0.0, PI / 2.0 - 0.15, 1.0);
    ruin.cyl(0.0, -2.2, 0.0, 2.2, 4.4, s2, P2.char2, 0, 2.2, None);
    ruin.pop();
    ruin.cyl(-1.6, 0.0, 3.0, 2.3, 2.6, s1, P2.char_, 0, 1.9, None);
    ruin.push(6.0, 0.0, 5.5, 0.0, 0.0, 0.0, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 4.2, 1.2, 3.2, P2.char2, 1, None);
    ruin.pop();
    ruin.push(-3.0, 0.0, -11.0, 0.0, 0.0, 0.5, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 1.6, 0.5, 6.5, P2.char_, 1, None);
    ruin.pop();
    let rw = rw_fuel(r);
    SiteBuild {
        h_: hg,
        mil,
        civ,
        dmg,
        ruin,
        beam: Some((beam, [-3.0, 4.6, -11.0])),
        band_at: Some([0.0, 0.75, -7.85, 3.0]),
        h: 8.0,
        r: 9.0,
        rw,
        ..SiteBuild::default()
    }
}

/// `rwFuel(r)`: the RUNAWAY siphon spire and its pods.
fn rw_fuel(r: &mut Rng) -> RwBuild {
    let (mut s, mut g) = (Geo::new(), Geo::new());
    hex_plinth(&mut s, 0.0, 0.0, 6.5, 0.5, S.comp);
    s.cyl(0.0, 0.5, 0.0, 1.6, 14.0, 6, S.cer, 0, 0.7, None);
    s.cyl(0.0, 14.5, 0.0, 0.7, 2.5, 6, S.comp, 2, 0.05, None);
    let pods = [[-4.6, 2.0], [4.4, 1.6]];
    for [x, z] in pods {
        for k in 0..3 {
            let kf = k as f64;
            s.strut([x + m::cos(kf * 2.1) * 1.8, 0.5, z + m::sin(kf * 2.1) * 1.8], [x, 2.4, z], 0.18, S.comp2);
        }
        s.push(x, 3.6, z, 0.0, 0.0, 0.0, 1.0);
        s.blob(0.0, 0.0, 0.0, 2.3, 2.1, 2.3, S.comp2, Some(S.comp));
        s.pop();
    }
    for [x, z] in pods {
        s.strut([x * 0.3, 1.0, z * 0.3], [x, 2.6, z], 0.35, S.comp);
    }
    let mut y = 3.0;
    while y < 14.0 {
        g.cyl(0.0, y, 0.0, 1.6 - y * 0.065 + 0.08, 0.18, 6, S.white, 0, 1.6 - y * 0.065 + 0.06, None);
        y += 2.6;
    }
    for [x, z] in pods {
        g.cyl(x, 3.5, z, 2.36, 0.2, 10, S.white, 0, 2.36, None);
    }
    g.push(0.0, 16.6, 0.0, 0.0, 0.0, 0.0, 1.0);
    g.blob(0.0, 0.0, 0.0, 0.35, 0.6, 0.35, S.white, None);
    g.pop();
    let mut ruin = Geo::new();
    hex_plinth(&mut ruin, 0.0, 0.0, 6.5, 0.4, P2.deadc);
    ruin.cyl(0.0, 0.5, 0.0, 1.6, 4.5, 6, P2.deadc, 2, 1.2, None);
    ruin.push(3.0, 0.8, -2.0, 0.0, 0.0, 1.35, 1.0);
    ruin.cyl(0.0, 0.0, 0.0, 1.2, 8.0, 6, P2.deadc, 3, 0.7, None);
    ruin.pop();
    ruin.push(-4.6, 1.2, 2.0, 0.0, 0.0, 0.0, 1.0);
    ruin.blob(0.0, 0.0, 0.0, 2.2, 1.4, 2.2, S.comp, Some(P2.deadc));
    ruin.pop();
    for _ in 0..5 {
        let (sx, sz, h, w, lean, yaw) =
            ((r.f() - 0.5) * 10.0, (r.f() - 0.5) * 9.0, 1.0 + r.f() * 2.5, 0.8 + r.f(), r.f() - 0.5, r.f() * 6.0);
        shard(&mut ruin, sx, sz, h, w, lean, yaw, P2.deadc);
    }
    RwBuild { s, g, ruin, ..RwBuild::default() }
}

// ------------------------------------------------------------------------------------------- the depot

/// `quonsetF(g, x, z, len, c, R = 3.1, door = 1)`: a Stran-Steel quonset along local z.
fn quonset_f(g: &mut Geo, x: f64, z: f64, len: f64, cc: Col) {
    let (rr, door) = (3.1, 1.0);
    g.push(x, 0.0, z, 0.0, 0.0, 0.0, 1.0);
    g.box_(0.0, -0.25, 0.0, 2.0 * rr + 0.5, 0.3, len + 1.0, S.conc2, 1, None);
    let n = 16usize;
    let o = g.at(0.0, 0.0, 0.0);
    let arc = |g: &Geo, a: f64, r_: f64, zz: f64| g.at(m::cos(a) * r_, m::sin(a) * r_, zz);
    let nf = n as f64;
    for i in 0..n {
        let (a0, a1) = (i as f64 / nf * PI, (i + 1) as f64 / nf * PI);
        let k = i >> 1;
        let lap = 0.028;
        let r0 = rr + (k % 2) as f64 * lap;
        let col_ = if k % 2 == 1 { cc } else { shade(cc, 0.95) };
        let (p0, p1, p2, p3) = (
            arc(g, a0, r0, -len / 2.0),
            arc(g, a1, r0, -len / 2.0),
            arc(g, a1, r0, len / 2.0),
            arc(g, a0, r0, len / 2.0),
        );
        quad_o(g, p0, p1, p2, p3, col_, o);
        if i % 2 == 1 && i < n - 1 {
            let (a, b, c3, d) = (
                arc(g, a1, rr, -len / 2.0),
                arc(g, a1, rr + lap, -len / 2.0),
                arc(g, a1, rr + lap, len / 2.0),
                arc(g, a1, rr, len / 2.0),
            );
            g.quad_w(a, b, c3, d, shade(cc, 0.7));
            g.quad_w(d, c3, b, a, shade(cc, 0.7));
        }
    }
    let end = c(0x6e6c5c);
    let trim_c = shade(cc, 0.8);
    for s in [-1.0, 1.0] {
        let ze = s * len / 2.0;
        for i in 0..n {
            let (a0, a1) = (i as f64 / nf * PI, (i + 1) as f64 / nf * PI);
            let (p0, p1, p2, p3, po) = (
                arc(g, a0, rr - 0.06, ze),
                arc(g, a1, rr - 0.06, ze),
                arc(g, a1, rr + 0.07, ze),
                arc(g, a0, rr + 0.07, ze),
                g.at(0.0, rr * 0.5, -s * len),
            );
            quad_o(g, p0, p1, p2, p3, trim_c, po);
        }
        let zw = ze - s * 0.12;
        let c0 = g.at(0.0, 0.0, zw);
        let oi = g.at(0.0, 1.0, -s * len);
        for i in 0..n {
            let (a0, a1) = (i as f64 / nf * PI, (i + 1) as f64 / nf * PI);
            let (p1, p2) = (arc(g, a0, rr - 0.02, zw), arc(g, a1, rr - 0.02, zw));
            tri_o(g, c0, p1, p2, end, oi);
        }
        for i in 0..n {
            let (a0, a1) = (i as f64 / nf * PI, (i + 1) as f64 / nf * PI);
            let (p0, p1, p2, p3) = (
                arc(g, a0, rr - 0.02, zw),
                arc(g, a1, rr - 0.02, zw),
                arc(g, a1, rr + 0.0, ze - s * 0.01),
                arc(g, a0, rr + 0.0, ze - s * 0.01),
            );
            quad_o(g, p0, p1, p2, p3, shade(end, 0.8), oi);
        }
        g.push(0.0, 0.0, zw, if s > 0.0 { 0.0 } else { PI }, 0.0, 0.0, 1.0);
        for xx in [-1.2, 1.2] {
            g.box_(xx, 0.0, 0.02, 0.08, 2.6, 0.04, shade(end, 0.85), 1, None);
        }
        if s == door {
            door_f(g, 0.0, 0.02, 1.5, 2.1, c(0x3a3e36), shade(end, 0.8), 0.14);
            g.push(0.0, 2.3, 0.4, 0.0, 0.0, 0.0, 1.0);
            g.gable(0.0, 0.0, 0.0, 2.0, 0.8, 0.25, shade(cc, 0.9), None, 0.05);
            g.pop();
            for xx in [-0.9, 0.9] {
                g.strut([xx, 2.3, 0.75], [xx, 1.8, 0.05], 0.04, S.steel);
            }
        }
        for xx in [-2.0, 2.0] {
            window_f(g, xx, 1.0, 0.02, 0.8, 0.85, S.white, 1, shade(end, 0.8));
        }
        if s != door {
            g.box_(0.0, rr - 0.95, 0.02, 0.9, 0.45, 0.05, S.dark, 1, None);
            for k in 0..4 {
                g.box_(0.0, rr - 0.92 + k as f64 * 0.1, 0.06, 0.86, 0.035, 0.05, shade(end, 0.8), 0, None);
            }
        }
        g.pop();
    }
    for zz in [-len / 4.0, len / 4.0] {
        g.cyl(0.0, rr - 0.05, zz, 0.18, 0.45, 8, S.steel, 0, 0.18, None);
        g.cyl(0.0, rr + 0.4, zz, 0.32, 0.18, 8, shade(S.steel, 0.9), 3, 0.08, None);
    }
    let fa = 0.7;
    pipe(
        g,
        [m::cos(fa) * rr, m::sin(fa) * rr, len / 2.0 - 2.2],
        [m::cos(fa) * rr + 0.4, m::sin(fa) * rr + 1.4, len / 2.0 - 2.2],
        0.08,
        8,
        S.dark,
        0,
    );
    g.cyl(m::cos(fa) * rr + 0.4, m::sin(fa) * rr + 1.4, len / 2.0 - 2.2, 0.17, 0.15, 8, S.dark, 3, 0.03, None);
    for s in [-1.0, 1.0] {
        g.box_(s * rr, 0.0, 0.0, 0.12, 0.12, len, S.steel, 0, None);
    }
    g.pop();
}

/// The classic quonset (buildDepot's local `quonset`).
fn quonset(g: &mut Geo, x: f64, z: f64, len: f64, cc: Col) {
    g.push(x, 0.0, z, 0.0, PI / 2.0, 0.0, 1.0);
    for i in 0..9 {
        let (a0, a1) = (i as f64 / 9.0 * PI, (i + 1) as f64 / 9.0 * PI);
        g.quad(
            [m::cos(a0) * 3.1, -len / 2.0, -m::sin(a0) * 3.1],
            [m::cos(a1) * 3.1, -len / 2.0, -m::sin(a1) * 3.1],
            [m::cos(a1) * 3.1, len / 2.0, -m::sin(a1) * 3.1],
            [m::cos(a0) * 3.1, len / 2.0, -m::sin(a0) * 3.1],
            if i % 2 == 1 { cc } else { shade(cc, 0.92) },
        );
    }
    g.pop();
    for s in [-1.0, 1.0] {
        for i in 0..9 {
            let (a0, a1) = (i as f64 / 9.0 * PI, (i + 1) as f64 / 9.0 * PI);
            let (p, q) = if s > 0.0 { (a0, a1) } else { (a1, a0) };
            g.tri(
                [x, 0.0, z + s * len / 2.0],
                [x + m::cos(p) * 3.1, m::sin(p) * 3.1, z + s * len / 2.0],
                [x + m::cos(q) * 3.1, m::sin(q) * 3.1, z + s * len / 2.0],
                c(0x8a8676),
            );
        }
        g.quad(
            [x - 0.8, 0.0, z + s * (len / 2.0 + 0.03)],
            [x + 0.8, 0.0, z + s * (len / 2.0 + 0.03)],
            [x + 0.8, 2.1, z + s * (len / 2.0 + 0.03)],
            [x - 0.8, 2.1, z + s * (len / 2.0 + 0.03)],
            if s > 0.0 { c(0x3a3e36) } else { c(0x2b3846) },
        );
    }
}

/// `buildDepot(r)` (key `factory`): quonsets, the workshop, stores (fine: buildDepotFine), and the RUNAWAY fabricator.
pub fn build_depot(r: &mut Rng) -> SiteBuild {
    let (mut hg, mut mil, mut civ, mut dmg, mut ruin) = (Geo::new(), Geo::new(), Geo::new(), Geo::new(), Geo::new());
    let fine_ = fine();
    let (q1, q2) = (surf(c(0x6a6e5a), SURF::CORRUGATED), surf(c(0x727664), SURF::CORRUGATED));
    if fine_ {
        quonset_f(&mut hg, -5.0, -1.0, 12.0, q1);
        quonset_f(&mut hg, 3.0, -2.0, 10.0, q2);
        hg.push(4.0, 0.0, 6.5, 0.0, 0.0, 0.0, 1.0);
        let (wc, rc) = (c(0xa8a290), surf(c(0x7d8288), SURF::CORRUGATED));
        hg.box_(0.0, -0.1, 0.0, 8.3, 0.2, 5.8, S.conc2, 1, None);
        hg.box_(0.0, 0.1, 0.0, 8.0, 3.9, 5.5, wc, 1, None);
        hg.gable(0.0, 4.0, 0.0, 8.0, 5.5, 1.2, rc, Some(wc), 0.3);
        hg.box_(0.0, 5.15, 0.0, 8.7, 0.1, 0.2, shade(rc, 0.85), 0, None);
        hg.box_(-1.5, 0.1, 2.76, 3.0, 3.1, 0.04, S.dark, 1, None);
        for i in 0..18 {
            hg.box_(
                -1.5,
                0.12 + i as f64 * 0.17,
                2.78,
                2.96,
                0.13,
                0.04,
                mixc(c(0xc8c4b0), c(0xb8b4a0), (i % 3) as f64 / 3.0),
                0,
                None,
            );
        }
        for xx in [-3.05, 0.05] {
            hg.box_(xx, 0.1, 2.8, 0.1, 3.3, 0.1, S.steel, 1, None);
        }
        hg.box_(-1.5, 3.25, 2.85, 3.3, 0.45, 0.35, c(0x8a8e88), 1, None);
        for xx in [1.5, 3.0] {
            window_f(&mut hg, xx, 1.2, 2.75, 1.0, 1.0, S.white, 2, S.conc2);
        }
        for s in [-1.0, 1.0] {
            hg.box_(0.0, 3.62, s * 3.18, 8.6, 0.12, 0.14, S.dark, 0, None);
            pipe(&mut hg, [3.95, 3.6, s * 3.18], [3.95, 0.15, s * 3.18], 0.045, 6, S.dark, 0);
        }
        pipe(&mut hg, [3.0, 4.6, -1.5], [3.0, 7.0, -1.5], 0.15, 8, S.dark, 0);
        hg.cyl(3.0, 7.0, -1.5, 0.3, 0.2, 8, S.dark, 3, 0.05, None);
        hg.cyl(3.0, 6.9, -1.5, 0.22, 0.04, 8, S.dark, 3, 0.22, None);
        hg.push(0.0, 0.0, 0.0, PI, 0.0, 0.0, 1.0);
        for xx in [-2.5, 0.0, 2.5] {
            window_f(&mut hg, xx, 1.2, 2.75, 1.0, 1.0, S.white, 2, S.conc2);
        }
        hg.pop();
        hg.pop();
        crates(&mut hg, -9.0, 7.0, r, 9);
        crates(&mut hg, -5.5, 8.5, r, 6);
        hg.box_(-11.0, 0.0, 3.0, 1.2, 0.15, 1.2, P2.woodc, 1, None);
        for k in 0..3 {
            hg.box_(-11.0, 0.15 + k as f64 * 0.12, 3.0, 1.2, 0.02, 1.2, P2.woodc, 0, None);
        }
        deuce(&mut mil, 0.0, -12.0, PI / 2.0 - 0.1, true);
        mil.push(-1.0, 0.0, 8.0, 0.0, 0.0, 0.0, 1.0);
        mil.box_(0.0, 0.3, 0.0, 1.2, 1.0, 2.0, c(0xc8a020), 1, None);
        mil.box_(0.0, 2.1, -0.5, 1.1, 0.06, 1.0, S.dark, 0, None);
        for s in [-1.0, 1.0] {
            mil.strut([s * 0.5, 2.1, -0.95], [s * 0.5, 1.3, -0.95], 0.05, S.dark);
            mil.strut([s * 0.5, 2.1, -0.05], [s * 0.5, 1.3, -0.05], 0.05, S.dark);
            mil.box_(s * 0.35, 0.0, 1.15, 0.1, 2.3, 0.1, S.dark, 1, None);
            mil.box_(s * 0.22, 0.1, 1.55, 0.12, 0.05, 0.9, S.steel, 0, None);
            tyre(&mut mil, s * 0.6, 0.3, 0.5, 0.3, 0.22, s);
            tyre(&mut mil, s * 0.6, 0.25, -0.6, 0.25, 0.18, s);
        }
        mil.box_(0.0, 0.8, -0.95, 1.0, 0.5, 0.25, c(0x3a3a3a), 1, None);
        mil.pop();
        drums(&mut mil, 9.0, 6.0, 6, r, P2.od);
        sandbags(&mut mil, -12.0, -8.0, -9.0, -8.0, 2, r);
        floodlight(&mut mil, 11.0, 8.0);
        civ.push(0.0, 0.0, -12.0, PI / 2.0 - 0.1, 0.0, 0.0, 1.0);
        civ.box_(0.0, 0.5, 1.6, 2.2, 1.8, 1.6, c(0x2a5a8a), 1, None);
        civ.box_(0.0, 0.6, -1.2, 2.4, 2.2, 4.0, c(0xd8d4c8), 1, None);
        civ.box_(0.0, 1.6, 2.42, 1.9, 0.6, 0.02, c(0x3a4a50), 0, None);
        for s in [-1.0, 1.0] {
            tyre(&mut civ, s * 1.0, 0.45, 1.6, 0.45, 0.3, s);
            tyre(&mut civ, s * 1.0, 0.45, -2.2, 0.45, 0.3, s);
        }
        civ.pop();
    } else {
        quonset(&mut hg, -5.0, -1.0, 12.0, q1);
        quonset(&mut hg, 3.0, -2.0, 10.0, q2);
        hg.push(4.0, 0.0, 6.5, 0.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 0.0, 0.0, 8.0, 4.0, 5.5, c(0xa8a290), 1, None);
        hg.gable(0.0, 4.0, 0.0, 8.0, 5.5, 1.2, c(0x7d8288), Some(c(0xa8a290)), 0.3);
        hg.quad([-3.0, 0.0, 2.77], [0.0, 0.0, 2.77], [0.0, 3.2, 2.77], [-3.0, 3.2, 2.77], c(0xc8c4b0));
        for x in [1.5, 3.0] {
            hg.quad(
                [x - 0.5, 1.2, 2.77],
                [x + 0.5, 1.2, 2.77],
                [x + 0.5, 2.2, 2.77],
                [x - 0.5, 2.2, 2.77],
                c(0x2b3846),
            );
        }
        hg.cyl(3.0, 4.6, -1.5, 0.15, 2.4, 5, S.dark, 2, 0.15, None);
        hg.pop();
        crates(&mut hg, -9.0, 7.0, r, 9);
        crates(&mut hg, -5.5, 8.5, r, 6);
        hg.box_(-11.0, 0.0, 3.0, 1.2, 0.15, 1.2, P2.woodc, 1, None);
        deuce(&mut mil, 0.0, -12.0, PI / 2.0 - 0.1, true);
        mil.push(-1.0, 0.0, 8.0, 0.0, 0.0, 0.0, 1.0);
        mil.box_(0.0, 0.3, 0.0, 1.2, 1.1, 2.0, c(0xc8a020), 1, None);
        mil.box_(0.0, 1.4, 0.3, 1.0, 1.1, 0.06, S.dark, 0, None);
        mil.box_(0.0, 0.2, 1.4, 1.0, 0.08, 1.0, S.steel, 0, None);
        mil.pop();
        drums(&mut mil, 9.0, 6.0, 6, r, P2.od);
        sandbags(&mut mil, -12.0, -8.0, -9.0, -8.0, 2, r);
        floodlight(&mut mil, 11.0, 8.0);
        civ.push(0.0, 0.0, -12.0, PI / 2.0 - 0.1, 0.0, 0.0, 1.0);
        civ.box_(0.0, 0.5, 1.6, 2.2, 1.8, 1.6, c(0x2a5a8a), 1, None);
        civ.box_(0.0, 0.6, -1.2, 2.4, 2.2, 4.0, c(0xd8d4c8), 1, None);
        civ.pop();
    }
    dmg.push(-5.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0);
    dmg.box_(0.0, 2.2, 0.0, 4.5, 0.9, 12.2, P2.char_, 0, None);
    dmg.pop();
    dmg.box_(4.0, if fine_ { 4.25 } else { 4.05 }, 6.5, 8.3, 0.1, 5.8, P2.char_, 0, None);
    ruin.push(-5.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 6.2, 1.0, 12.0, P2.char_, 1, None);
    ruin.pop();
    ruin.push(3.0, 0.0, -2.0, 0.2, 0.0, 0.0, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 6.2, 1.4, 10.0, P2.char2, 1, None);
    ruin.pop();
    if fine_ {
        ruin.push(-5.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0);
        for i in 0..6 {
            let (a, zz) = (0.3 + i as f64 * 0.5, -5.0 + i as f64 * 2.0);
            let y = 1.8 + r.f();
            ruin.strut([m::cos(a) * 3.1, 0.0, zz], [m::cos(a) * 2.2, y, zz + 0.3], 0.12, P2.char_);
        }
        ruin.pop();
    }
    ruin.push(4.0, 0.0, 6.5, 0.0, 0.0, 0.0, 1.0);
    ruin.box_(-2.0, 0.0, 0.0, 4.0, 1.6, 5.5, P2.char2, 1, None);
    ruin.box_(2.5, 0.0, 1.0, 3.0, 0.9, 3.0, P2.char_, 1, None);
    ruin.pop();
    for _ in 0..12 {
        let (px, pz, yaw) = (-9.0 + r.f() * 6.0, 6.0 + r.f() * 4.0, r.f() * 6.0);
        ruin.push(px, 0.0, pz, yaw, 0.0, 0.0, 1.0);
        let (w, h, d) = (0.6 + r.f(), 0.3 + r.f() * 0.4, 0.6 + r.f());
        let cc = if r.f() < 0.5 { P2.char_ } else { P2.ash };
        ruin.box_(0.0, 0.0, 0.0, w, h, d, cc, 1, None);
        ruin.pop();
    }
    let rw = rw_fab(r);
    SiteBuild {
        h_: hg,
        mil,
        civ,
        dmg,
        ruin,
        band_at: Some(if fine_ { [-5.0, 2.75, 4.93, 1.6] } else { [-5.0, 4.0, 5.05, 4.0] }),
        stack_tops: Some(vec![[7.0, 7.2, 5.0]]),
        h: 9.0,
        r: 9.0,
        rw,
        ..SiteBuild::default()
    }
}

/// `rwFab(r)`: the RUNAWAY fabricator with its gantry arm.
fn rw_fab(r: &mut Rng) -> RwBuild {
    let (mut s, mut g) = (Geo::new(), Geo::new());
    hex_plinth(&mut s, 0.0, 0.0, 9.0, 0.5, S.comp);
    s.box_(0.0, 0.5, 0.0, 13.0, 4.5, 9.0, S.comp, 1, None);
    s.push(0.0, 5.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    slab(&mut s, 0.0, 0.0, 13.0, 9.0, 3.5, -1.0, 0.5, 0.75, S.cer, Some(S.cer2));
    s.pop();
    s.quad([-3.0, 0.6, 4.55], [3.0, 0.6, 4.55], [2.4, 4.2, 4.55], [-2.4, 4.2, 4.55], P2.black);
    for x in [-5.0, 5.0] {
        s.strut([x, 5.0, -3.0], [x, 10.0, -3.0], 0.4, S.comp2);
    }
    s.box_(0.0, 10.0, -3.0, 11.0, 0.6, 0.8, S.comp2, 0, None);
    for [x, z] in [[4.5, -2.5], [5.6, 1.5]] {
        s.cyl(x, 4.0, z, 0.55, 3.0, 6, S.comp2, 2, 0.4, None);
    }
    for i in 0..7usize {
        s.cyl(
            -8.0 + (i % 3) as f64 * 1.3,
            (i / 3) as f64 * 0.9,
            6.0 + (i % 2) as f64 * 0.6,
            0.6,
            0.85,
            6,
            S.cer2,
            2,
            0.6,
            None,
        );
    }
    seam(&mut g, [-3.0, 0.6, 4.6], [-2.4, 4.2, 4.6], 0.07);
    seam(&mut g, [3.0, 0.6, 4.6], [2.4, 4.2, 4.6], 0.07);
    seam(&mut g, [-2.4, 4.2, 4.6], [2.4, 4.2, 4.6], 0.07);
    for sg in [-1.0, 1.0] {
        seam(&mut g, [sg * 6.5, 0.6, 4.55], [sg * 6.5, 5.0, 4.55], 0.06);
    }
    let mut arm = Geo::new();
    arm.box_(0.0, -3.4, 0.0, 0.5, 3.4, 0.5, S.comp2, 0, None);
    arm.push(0.0, -3.6, 0.0, 0.0, 0.0, 0.0, 1.0);
    arm.blob(0.0, 0.0, 0.0, 0.5, 0.35, 0.5, S.cer, Some(S.comp));
    arm.pop();
    let mut ruin = Geo::new();
    hex_plinth(&mut ruin, 0.0, 0.0, 9.0, 0.4, P2.deadc);
    ruin.box_(0.0, 0.5, 0.0, 13.0, 2.2, 9.0, P2.deadc, 1, None);
    ruin.push(2.0, 2.7, 0.0, 0.0, 0.3, 0.2, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 9.0, 0.6, 7.0, S.comp, 1, None);
    ruin.pop();
    ruin.strut([-5.0, 0.5, -3.0], [-1.0, 3.0, -6.0], 0.4, S.comp);
    for _ in 0..6 {
        let (sx, sz, h, w, lean, yaw) =
            ((r.f() - 0.5) * 14.0, (r.f() - 0.5) * 10.0, 1.0 + r.f() * 2.5, 1.0 + r.f(), r.f() - 0.5, r.f() * 6.0);
        shard(&mut ruin, sx, sz, h, w, lean, yaw, P2.deadc);
    }
    RwBuild {
        s,
        g,
        ruin,
        arm: Some((arm, [0.0, 10.0, -3.0])),
        stack_tops: Some(vec![[4.5, 7.6, -2.5], [5.6, 7.6, 1.5]]),
        ..RwBuild::default()
    }
}

// ------------------------------------------------------------------------------------------- the radar site

/// `class Net`: chain-link panels (quads A B C D, uv in metres / pitch) for the alpha-textured chain material.
#[derive(Clone, Debug)]
pub struct ChainNet {
    pub p: Vec<f64>,
    pub uv: Vec<f64>,
    pub k: f64,
    /// chainMat's (hw, colour)
    pub hw: f64,
    pub color: u32,
}

impl ChainNet {
    pub fn new(pitch: f64, hw: f64, color: u32) -> ChainNet {
        ChainNet { p: Vec::new(), uv: Vec::new(), k: pitch, hw, color }
    }
    /// `quad(A, B, C, D)`.
    pub fn quad(&mut self, a: P3, b: P3, cc: P3, d: P3) {
        let l = m::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / self.k;
        let hh = m::hypot3(d[1] - a[1], d[0] - a[0], d[2] - a[2]) / self.k;
        let u0 = (a[0] * 3.1 + a[2] * 1.7) % 7.0;
        for q in [a, b, cc, a, cc, d] {
            self.p.extend_from_slice(&q);
        }
        self.uv.extend_from_slice(&[u0, 0.0, u0 + l, 0.0, u0 + l, hh, u0, 0.0, u0 + l, hh, u0, hh]);
    }
    /// `mesh()`'s geometry: position and uv (Float32), the normals computed (non-indexed).
    pub fn geometry(&self) -> Option<ngc_geo::BufferGeometry> {
        if self.p.is_empty() {
            return None;
        }
        let mut g = ngc_geo::BufferGeometry::new();
        g.set_attribute("position", ngc_geo::BufferAttribute::from_f64(&self.p, 3));
        g.set_attribute("uv", ngc_geo::BufferAttribute::from_f64(&self.uv, 2));
        g.compute_vertex_normals();
        Some(g)
    }
}

/// `chainMat(hw = 2.2, color)`'s texture: a tileable 64 x 64 diamond mesh in alpha (sRGB, repeat, mipmapped).
pub fn chain_texture(hw: f64, color: u32) -> ngc_geo::model::Texture {
    let n = 64usize;
    let nf = n as f64;
    let mut a = vec![0u8; n * n * 4];
    for j in 0..n {
        for i in 0..n {
            let u = (i as f64 + 0.5) / nf * 2.0;
            let v = (j as f64 + 0.5) / nf * 2.0;
            let d1 = (((u + v) % 1.0) - 0.5).abs();
            let d2 = (((u - v + 4.0) % 1.0) - 0.5).abs();
            let w = m::max(0.0, 1.0 - m::min(d1, d2) * nf / 2.0 / hw);
            let o = (j * n + i) * 4;
            a[o] = 168;
            a[o + 1] = 172;
            a[o + 2] = 172;
            a[o + 3] = m::to_uint32(m::round(m::min(1.0, w * 1.6) * 255.0)) as u8;
        }
    }
    let mut t = ngc_geo::model::Texture::data_texture(&chain_key(hw, color), 64, 64, a);
    t.wrap_s = ngc_geo::model::Wrap::Repeat;
    t.wrap_t = ngc_geo::model::Wrap::Repeat;
    t.mag_filter = ngc_geo::model::Filter::Linear;
    t.min_filter = ngc_geo::model::Filter::LinearMipmapLinear;
    t.generate_mipmaps = true;
    t.srgb = true;
    t
}
/// The chain material's key and its texture's name (`_chain[hw + ':' + color]`).
pub fn chain_key(hw: f64, color: u32) -> String {
    format!("chain:{}:{}", ngc_core::jsutil::js_num_str(hw), color)
}
/// `chainMat(hw, color)`: Lambert with the mesh texture, blended, no depth write, alpha test 0.02, both sides.
pub fn chain_material(hw: f64, color: u32) -> Material {
    Material {
        key: chain_key(hw, color),
        kind: MaterialKind::Lambert,
        color: Color::from_hex(color as f64),
        map: Some(chain_key(hw, color)),
        transparent: true,
        depth_write: false,
        alpha_test: 0.02,
        side: Side::Double,
        ..Material::default()
    }
}

/// `buildRadar(r)`: the TPS-43 on its trailer, the radome, the shelters (fine: buildRadarFine), the RUNAWAY spire.
pub fn build_radar(r: &mut Rng) -> SiteBuild {
    let (mut hg, mut mil, mut civ, mut dmg, mut ruin) = (Geo::new(), Geo::new(), Geo::new(), Geo::new(), Geo::new());
    let fine_ = fine();
    let mut ant = Geo::new();
    let mut ant_net = None;
    if fine_ {
        let (sh, sh2) = (c(0x5d6532), shade(c(0x5d6532), 0.9));
        hg.box_(0.0, 0.62, 0.0, 0.9, 0.22, 6.6, S.dark, 1, None);
        for s in [-1.0, 1.0] {
            hg.box_(s * 0.55, 0.6, 0.0, 0.12, 0.28, 6.4, S.dark, 1, None);
        }
        hg.box_(0.0, 0.9, 0.0, 2.5, 2.2, 6.2, sh, 1, None);
        for s in [-1.0, 1.0] {
            let mut z = -2.7;
            while z <= 2.71 {
                hg.box_(s * 1.26, 0.95, z, 0.03, 2.1, 0.06, sh2, 3, None);
                z += 0.6;
            }
            for zz in [-3.1, 3.1] {
                for yy in [0.9, 3.0] {
                    hg.box_(s * 1.2, yy, zz, 0.16, 0.12, 0.16, S.dark, 0, None);
                }
            }
        }
        for yy in [0.98, 2.98] {
            hg.box_(0.0, yy, 3.12, 2.52, 0.06, 0.06, sh2, 0, None);
        }
        hg.push(0.0, 0.9, -3.1, PI, 0.0, 0.0, 1.0);
        door_f(&mut hg, 0.5, 0.0, 0.8, 1.85, sh2, shade(sh, 0.75), 0.0);
        hg.box_(-0.6, 1.2, 0.08, 0.7, 0.55, 0.3, c(0x6a6e5a), 1, None);
        for k in 0..4 {
            hg.box_(-0.6, 1.26 + k as f64 * 0.12, 0.24, 0.62, 0.04, 0.02, S.dark, 0, None);
        }
        hg.pop();
        hg.push(0.0, 0.9, -3.1, PI, 0.0, 0.0, 1.0);
        for k in 0..3 {
            let x = 0.3 + k as f64 * 0.25;
            hg.strut([x, -0.05, 0.1], [x, -0.8, 0.5], 0.08, c(0x5a5a50));
        }
        hg.pop();
        for s in [-1.0, 1.0] {
            for z in [-1.6, -0.5] {
                tyre(&mut hg, s * 1.0, 0.5, z, 0.5, 0.26, s);
                tyre(&mut hg, s * 0.72, 0.5, z, 0.5, 0.26, s);
            }
        }
        for s in [-1.0, 1.0] {
            hg.box_(s * 0.95, 1.05, -1.05, 0.8, 0.05, 2.4, S.dark, 0, None);
            hg.box_(s * 1.33, 0.75, -1.05, 0.05, 0.35, 2.4, S.dark, 0, None);
        }
        hg.strut([-0.45, 0.6, 3.1], [0.0, 0.6, 4.5], 0.12, S.dark);
        hg.strut([0.45, 0.6, 3.1], [0.0, 0.6, 4.5], 0.12, S.dark);
        hg.cyl(0.0, 0.52, 4.6, 0.12, 0.08, 8, S.dark, 3, 0.12, None);
        hg.box_(0.0, 0.0, 3.8, 0.1, 0.62, 0.1, S.dark, 1, None);
        hg.box_(0.0, 0.0, 3.8, 0.3, 0.04, 0.3, S.steel, 1, None);
        for [x, z] in [[-1.4, -2.8], [1.4, -2.8], [-1.4, 2.8], [1.4, 2.8]] {
            let (ox, oz) = (x * 1.45, z * 1.05);
            hg.strut([x * 0.5, 0.75, z * 0.95], [ox, 0.75, oz], 0.14, S.dark);
            hg.cyl(ox, 0.08, oz, 0.07, 0.75, 6, S.steel, 2, 0.07, None);
            hg.cyl(ox, 0.5, oz, 0.1, 0.22, 6, S.dark, 2, 0.1, None);
            hg.box_(ox, 0.0, oz, 0.45, 0.06, 0.45, S.steel, 1, None);
        }
        hg.cyl(0.0, 3.1, 0.0, 0.9, 0.12, 16, S.dark, 2, 0.9, None);
        hg.cyl(0.0, 3.22, 0.0, 0.7, 0.75, 16, S.steel, 2, 0.6, None);
        hg.cyl(0.0, 3.97, 0.0, 0.66, 0.13, 16, S.dark, 2, 0.66, None);
        for zz in [-2.4, 2.4] {
            for s in [-1.0, 1.0] {
                hg.box_(s * 1.0, 3.1, zz, 0.06, 0.6, 0.06, S.steel, 1, None);
            }
        }
        for s in [-1.0, 1.0] {
            hg.box_(s * 1.0, 3.66, 0.0, 0.05, 0.05, 4.8, S.steel, 0, None);
        }
        hg.push(-9.0, 0.0, -3.0, 0.0, 0.0, 0.0, 1.0);
        hg.cyl(0.0, 0.0, 0.0, 2.2, 3.2, 16, c(0xb8b8b0), 2, 2.2, None);
        hg.cyl(0.0, 3.2, 0.0, 2.35, 0.15, 16, c(0xa8a8a0), 2, 2.35, None);
        hg.push(0.0, 0.0, 0.0, 0.6, 0.0, 0.0, 1.0);
        door_f(&mut hg, 0.0, 2.21, 0.8, 1.9, c(0x8a8a84), c(0xa8a8a0), 0.0);
        hg.pop();
        sphere(&mut hg, 0.0, 5.3, 0.0, 2.9, 16, 7, c(0xf0f0ea), -0.85, Some(c(0xeaeae4)));
        hg.pop();
        deuce(&mut hg, 7.5, -4.0, PI / 2.0, false);
        hg.push(7.5, 0.0, -4.0, PI / 2.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 1.25, -1.0, 2.2, 2.0, 3.6, c(0xc8c4b4), 1, None);
        let mut z = -2.6;
        while z < 0.7 {
            for s in [-1.0, 1.0] {
                hg.box_(s * 1.11, 1.3, z, 0.03, 1.9, 0.05, c(0xb8b4a4), 3, None);
            }
            z += 0.6;
        }
        hg.box_(0.0, 2.0, -2.84, 0.8, 0.6, 0.12, c(0x8a8e88), 1, None);
        hg.pop();
        hg.push(7.5, 0.0, 4.0, PI / 2.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, -0.1, 0.0, 2.4, 0.15, 3.8, S.conc2, 1, None);
        hg.box_(0.0, 0.05, 0.0, 2.2, 2.15, 3.6, c(0xc8c4b4), 1, None);
        let mut z = -1.5;
        while z < 1.6 {
            for s in [-1.0, 1.0] {
                hg.box_(s * 1.11, 0.1, z, 0.03, 2.05, 0.05, c(0xb8b4a4), 3, None);
            }
            z += 0.6;
        }
        hg.push(0.0, 0.0, 0.0, PI / 2.0, 0.0, 0.0, 1.0);
        door_f(&mut hg, 0.6, 1.1, 0.8, 1.85, c(0xb0ac9c), c(0xa8a494), 0.1);
        hg.pop();
        hg.pop();
        let cables: [&[P3]; 3] = [
            &[
                [1.25, 1.2, 0.5],
                [1.4, 0.04, 0.8],
                [3.0, 0.04, 0.2],
                [4.2, 0.04, -1.5],
                [5.4, 0.04, -3.0],
                [6.3, 0.9, -3.4],
            ],
            &[[1.25, 1.2, 1.0], [1.4, 0.04, 1.4], [3.2, 0.04, 2.6], [4.6, 0.04, 3.8], [6.35, 0.6, 4.0]],
            &[[-1.25, 1.2, -1.0], [-1.6, 0.04, -1.6], [-4.5, 0.04, -2.2], [-6.8, 0.04, -2.8], [-6.85, 0.5, -3.0]],
        ];
        for pts in cables {
            for i in 0..pts.len() - 1 {
                pipe(&mut hg, pts[i], pts[i + 1], 0.035, 4, P2.black, 0);
            }
        }
        let mut net = ChainNet::new(0.05, 4.5, 0x58606a);
        let (fr, fr2) = (c(0x5a6066), c(0x4a5056));
        let rp = |u: f64, v: f64| -> P3 {
            let x = (u - 0.5) * 6.7;
            let y = 0.2 + v * 4.3;
            let z = -0.55 + x * x / 26.0 + (y - 0.6) * (y - 0.6) / 14.0;
            let t = -0.22;
            let (cc, s) = (m::cos(t), m::sin(t));
            [x, 0.4 + y * cc - z * s, y * s + z * cc]
        };
        let (nu, nv) = (8usize, 5usize);
        let (nuf, nvf) = (nu as f64, nv as f64);
        for i in 0..=nu {
            for j in 0..nv {
                ant.strut(
                    rp(i as f64 / nuf, j as f64 / nvf),
                    rp(i as f64 / nuf, (j + 1) as f64 / nvf),
                    if i % 4 == 0 { 0.08 } else { 0.05 },
                    fr,
                );
            }
        }
        for j in 0..=nv {
            for i in 0..nu {
                ant.strut(
                    rp(i as f64 / nuf, j as f64 / nvf),
                    rp((i + 1) as f64 / nuf, j as f64 / nvf),
                    if j % 5 == 0 { 0.08 } else { 0.045 },
                    fr,
                );
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let (fi, fj) = (i as f64, j as f64);
                net.quad(
                    rp(fi / nuf, fj / nvf),
                    rp((fi + 1.0) / nuf, fj / nvf),
                    rp((fi + 1.0) / nuf, (fj + 1.0) / nvf),
                    rp(fi / nuf, (fj + 1.0) / nvf),
                );
            }
        }
        let hub = [0.0, 0.15, -0.2];
        ant.cyl(0.0, 0.0, -0.2, 0.55, 0.3, 12, fr2, 2, 0.55, None);
        ant.box_(0.0, 0.3, -0.75, 1.0, 1.2, 0.9, S.steel, 1, None);
        for [u, v] in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0], [0.5, 1.0], [0.25, 0.5], [0.75, 0.5]] {
            let p = rp(u, v);
            ant.strut([hub[0] + (u - 0.5) * 0.8, 0.9, -1.0], [p[0], p[1], p[2] - 0.05], 0.07, fr2);
        }
        ant.strut([-3.3, 0.9, -1.0], [3.3, 0.9, -1.0], 0.1, fr2);
        let f0 = [0.0, 0.15, 2.1];
        for u in [0.3, 0.7] {
            ant.strut(rp(u, 0.0), [f0[0] + (u - 0.5) * 0.6, f0[1] + 0.1, f0[2]], 0.07, fr2);
        }
        ant.box_(0.0, f0[1], f0[2], 0.6, 0.12, 0.3, S.steel, 0, None);
        for k in 0..6 {
            let kf = k as f64;
            ant.push(0.0, f0[1] + 0.12 + kf * 0.2, f0[2], 0.0, 0.1 + kf * 0.05, 0.0, 1.0);
            ant.box_(0.0, 0.0, 0.0, 0.42, 0.18, 0.35, fr2, 0, None);
            ant.box_(0.0, 0.02, -0.19, 0.36, 0.14, 0.04, S.dark, 0, None);
            ant.pop();
        }
        ant.strut([0.0, f0[1] + 1.35, f0[2] - 0.05], rp(0.5, 0.3), 0.04, fr2);
        let (t0, t1) = (rp(0.0, 1.0), rp(1.0, 1.0));
        ant.strut([t0[0], t0[1] + 0.25, t0[2]], [t1[0], t1[1] + 0.25, t1[2]], 0.18, S.steel);
        for i in 0..=10 {
            let p = rp(i as f64 / 10.0, 1.0);
            ant.box_(p[0], p[1] + 0.34, p[2] + 0.06, 0.04, 0.18, 0.04, S.white, 0, None);
        }
        ant_net = Some(net);
    } else {
        hg.push(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 0.9, 0.0, 2.5, 2.2, 6.2, P2.od2, 1, None);
        for s in [-1.0, 1.0] {
            for z in [-1.6, -0.5] {
                hg.push(s * 1.1, 0.5, z, 0.0, 0.0, PI / 2.0, 1.0);
                hg.cyl(0.0, -0.15, 0.0, 0.5, 0.3, 8, P2.black, 0, 0.5, None);
                hg.pop();
            }
        }
        hg.box_(0.0, 0.2, 3.6, 0.3, 0.3, 1.6, S.steel, 0, None);
        for [x, z] in [[-1.4, -2.8], [1.4, -2.8], [-1.4, 2.8], [1.4, 2.8]] {
            hg.strut([x, 0.0, z], [x * 0.85, 0.9, z * 0.95], 0.18, S.steel);
        }
        hg.cyl(0.0, 3.1, 0.0, 0.7, 1.0, 8, S.steel, 2, 0.7, None);
        hg.pop();
        hg.push(-9.0, 0.0, -3.0, 0.0, 0.0, 0.0, 1.0);
        hg.cyl(0.0, 0.0, 0.0, 2.2, 3.2, 8, c(0xb8b8b0), 2, 2.2, None);
        hg.push(0.0, 5.4, 0.0, 0.0, 0.0, 0.0, 1.0);
        hg.blob(0.0, 0.0, 0.0, 2.9, 2.6, 2.9, c(0xf0f0ea), Some(c(0xe4e4dc)));
        hg.pop();
        hg.pop();
        deuce(&mut hg, 7.5, -4.0, PI / 2.0, false);
        hg.push(7.5, 0.0, -4.0, PI / 2.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 1.25, -1.0, 2.2, 2.0, 3.6, c(0xc8c4b4), 1, None);
        hg.pop();
        hg.push(7.5, 0.0, 4.0, PI / 2.0, 0.0, 0.0, 1.0);
        hg.box_(0.0, 0.0, 0.0, 2.2, 2.2, 3.6, c(0xc8c4b4), 1, None);
        hg.pop();
        for [x, z] in [[1.3, 0.0], [5.0, -4.0], [5.0, 4.0]] {
            hg.box_(x + 1.2, 0.02, z, 2.4, 0.05, 0.1, P2.black, 1, None);
        }
        ant.push(0.0, 0.6, 0.0, 0.0, -0.22, 0.0, 1.0);
        for i in 0..=6 {
            let x = -3.35 + i as f64 * 1.117;
            ant.strut([x, 0.0, 0.0], [x, 4.3, 0.0], 0.09, c(0x5a6066));
        }
        for j in 0..=5 {
            let y = j as f64 * 0.86;
            ant.strut([-3.35, y, 0.0], [3.35, y, 0.0], 0.07, c(0x5a6066));
        }
        ant.box_(0.0, 0.0, 0.05, 6.8, 4.3, 0.08, c(0x3a4046), 1, Some(c(0x3a4046)));
        ant.pop();
        ant.box_(0.0, 0.0, -0.9, 1.2, 0.8, 1.6, S.steel, 0, None);
        ant.box_(0.0, -0.3, 1.2, 6.2, 0.4, 0.4, c(0x5a6066), 0, None);
    }
    sandbags(&mut mil, -4.0, 5.0, -1.0, 6.5, 2, r);
    sandbags(&mut mil, 1.0, 6.5, 4.0, 5.0, 2, r);
    generator(&mut mil, -4.0, 4.5, 0.4);
    jeep(&mut mil, -4.0, -8.0, 1.2);
    camo_net(&mut mil, 7.5, -4.0, 4.5, 6.0, 4.2, r);
    land_rover(&mut civ, -4.0, -8.0, 1.2);
    dmg.push(-9.0, 0.0, -3.0, 0.0, 0.0, 0.0, 1.0);
    if fine_ {
        sphere(&mut dmg, 1.0, 6.4, 1.0, 1.7, 8, 4, P2.char_, -0.4, Some(P2.char2));
    } else {
        dmg.blob(1.4, 6.2, 1.0, 1.6, 1.3, 1.6, P2.char_, Some(P2.char2));
    }
    dmg.pop();
    dmg.box_(7.5, if fine_ { 2.22 } else { 3.3 }, 4.0, 3.7, 0.05, 2.3, P2.char_, 0, None);
    ruin.box_(0.0, 0.0, 0.0, 2.5, 1.2, 6.2, P2.char_, 1, None);
    ruin.push(2.5, 0.4, 3.0, 0.8, 1.1, 0.2, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 6.6, 0.2, 4.2, P2.char2, 1, None);
    ruin.pop();
    if fine_ {
        for s in [-1.0, 1.0] {
            for z in [-1.6, -0.5] {
                ruin.push(s * 1.0, 0.45, z, 0.0, 0.0, PI / 2.0, 1.0);
                ruin.cyl(0.0, -0.13, 0.0, 0.42, 0.26, 10, P2.char_, 3, 0.42, None);
                ruin.pop();
            }
        }
        ruin.push(-9.0, 0.0, -3.0, 0.0, 0.0, 0.0, 1.0);
        ruin.cyl(0.0, 0.0, 0.0, 2.2, 3.2, 16, P2.char2, 2, 2.2, None);
        sphere(&mut ruin, 0.0, 3.6, 0.0, 2.6, 12, 3, P2.char_, 0.2, Some(P2.ash));
        ruin.pop();
    } else {
        ruin.push(-9.0, 0.0, -3.0, 0.0, 0.0, 0.0, 1.0);
        ruin.cyl(0.0, 0.0, 0.0, 2.2, 3.2, 8, P2.char2, 2, 2.2, None);
        ruin.blob(0.0, 3.6, 0.0, 2.6, 1.0, 2.6, P2.char_, Some(P2.ash));
        ruin.pop();
    }
    ruin.push(7.5, 0.0, 4.0, PI / 2.0 + 0.3, 0.0, 0.35, 1.0);
    ruin.box_(0.0, 0.0, 0.0, 2.2, 1.6, 3.6, P2.char_, 1, None);
    ruin.pop();
    let rw = rw_spire(r);
    SiteBuild {
        h_: hg,
        mil,
        civ,
        dmg,
        ruin,
        ant: Some((ant, [0.0, 4.1, 0.0])),
        ant_net,
        band_at: Some([0.0, 2.1, 3.12, 2.4]),
        h: 9.0,
        r: 8.0,
        rw,
        ..SiteBuild::default()
    }
}

/// `rwSpire(r)`: the RUNAWAY sensor spire with its turning ring.
fn rw_spire(_r: &mut Rng) -> RwBuild {
    let (mut s, mut g) = (Geo::new(), Geo::new());
    hex_plinth(&mut s, 0.0, 0.0, 5.0, 0.5, S.comp);
    for k in 0..3 {
        let a = k as f64 * 2.094;
        s.strut([m::cos(a) * 4.2, 0.5, m::sin(a) * 4.2], [m::cos(a) * 0.6, 7.0, m::sin(a) * 0.6], 0.45, S.comp2);
    }
    s.cyl(0.0, 0.5, 0.0, 1.1, 18.0, 6, S.cer, 0, 0.45, None);
    s.cyl(0.0, 18.5, 0.0, 0.45, 1.6, 6, S.comp, 2, 0.1, None);
    for k in 0..3 {
        let a = k as f64 * 2.094 + 1.05;
        seam(&mut g, [m::cos(a) * 1.05, 1.0, m::sin(a) * 1.05], [m::cos(a) * 0.48, 18.3, m::sin(a) * 0.48], 0.07);
    }
    g.push(0.0, 20.6, 0.0, 0.0, 0.0, 0.0, 1.0);
    g.blob(0.0, 0.0, 0.0, 0.45, 0.9, 0.45, S.white, None);
    g.pop();
    let mut ring = Geo::new();
    for i in 0..8 {
        let a = i as f64 / 8.0 * PI * 2.0;
        ring.push(m::cos(a) * 2.6, 0.0, -m::sin(a) * 2.6, a + PI / 2.0, 0.0, 0.0, 1.0);
        ring.box_(0.0, -0.6, 0.0, 1.3, 1.2, 0.12, S.comp2, 0, None);
        ring.pop();
        ring.strut([0.0, 0.0, 0.0], [m::cos(a) * 2.5, 0.0, -m::sin(a) * 2.5], 0.08, S.comp);
    }
    let mut ruin = Geo::new();
    hex_plinth(&mut ruin, 0.0, 0.0, 5.0, 0.4, P2.deadc);
    ruin.cyl(0.0, 0.5, 0.0, 1.1, 5.0, 6, P2.deadc, 2, 0.95, None);
    ruin.push(2.0, 1.0, 1.0, 0.4, 0.0, 1.4, 1.0);
    ruin.cyl(0.0, 0.0, 0.0, 0.95, 12.0, 6, P2.deadc, 3, 0.45, None);
    ruin.pop();
    for k in 0..3 {
        let a = k as f64 * 2.094;
        ruin.strut([m::cos(a) * 4.2, 0.5, m::sin(a) * 4.2], [m::cos(a) * 1.8, 3.0, m::sin(a) * 1.8], 0.45, S.comp);
    }
    RwBuild { s, g, ruin, ring: Some((ring, [0.0, 13.0, 0.0])), ..RwBuild::default() }
}

// ------------------------------------------------------------------------------------------- the AA emplacements

/// What buildAASite returns: the model (root at the first slot, on the ground), the dug-in revetments (ours) and the
/// machine plates, both hidden until `set_side`.
pub struct AaSite {
    pub model: Model,
    pub hu: ObjId,
    pub rw: ObjId,
    pub glow: String,
}

impl AaSite {
    /// `setSide(side)`: ours dug in (1), the machines' plates (2), nothing for the islanders.
    pub fn set_side(&mut self, side: u8) {
        self.model.graph[self.hu].visible = side == 1;
        self.model.graph[self.rw].visible = side == 2;
    }
}

/// `buildAASite(hf, slots)`: the AA emplacements on an island's slots `[x, z, gapA]` (life.js: four round each pad, the
/// gap facing it). `hf`: the ground (main.js terrainH in the game).
pub fn build_aa_site(hf: &mut dyn FnMut(f64, f64) -> f64, slots: &[[f64; 3]]) -> AaSite {
    let (x0, z0) = (slots[0][0], slots[0][1]);
    let y0 = hf(x0, z0);
    let (mut hu, mut rwg, mut gl) = (Geo::new(), Geo::new(), Geo::new());
    let mut r = Rng::new((m::to_int32(x0 * 7.0) ^ m::to_int32(z0 * 13.0)) as f64);
    for &[x, z, gap_a] in slots {
        hu.push(x - x0, 0.0, z - z0, 0.0, 0.0, 0.0, 1.0);
        rwg.push(x - x0, 0.0, z - z0, 0.0, 0.0, 0.0, 1.0);
        gl.push(x - x0, 0.0, z - z0, 0.0, 0.0, 0.0, 1.0);
        let (r0, r1, n) = (4.4, 6.2, 16usize);
        let mut h = |a: f64, rr: f64| hf(x + m::cos(a) * rr, z + m::sin(a) * rr) - y0;
        for i in 0..n {
            let a0 = i as f64 / n as f64 * PI * 2.0;
            let a1 = (i + 1) as f64 / n as f64 * PI * 2.0;
            let am = (a0 + a1) / 2.0;
            if m::atan2(m::sin(am - gap_a), m::cos(am - gap_a)).abs() < 0.5 {
                continue;
            }
            let mut pp = |a: f64, rr: f64, dy: f64| [m::cos(a) * rr, h(a, rr) + dy, m::sin(a) * rr];
            let (i0, i1, b0, b1) = (pp(a0, r0, 1.0), pp(a1, r0, 1.0), pp(a0, r0, -0.3), pp(a1, r0, -0.3));
            let (t0, t1, o0, o1) =
                (pp(a0, r0 + 0.7, 1.05), pp(a1, r0 + 0.7, 1.05), pp(a0, r1, -0.15), pp(a1, r1, -0.15));
            hu.face_w(b0, b1, i1, i0, P2.earth, -m::cos(am), 0.0, -m::sin(am));
            hu.face_w(i0, i1, t1, t0, P2.grass, 0.0, 1.0, 0.0);
            hu.face_w(t0, t1, o1, o0, if i % 2 == 1 { P2.grass } else { P2.earth }, m::cos(am), 0.8, m::sin(am));
            let m0 = pp(am, r0 + 0.35, 1.0);
            hu.push(m0[0], m0[1], m0[2], -am - PI / 2.0, 0.0, 0.0, 1.0);
            if fine() {
                bag_wall(&mut hu, -1.15, 0.0, 1.15, 0.0, 0.3, &mut r, 0.36);
            } else {
                for k in 0..3 {
                    hu.box_(
                        -0.85 + k as f64 * 0.6,
                        0.0,
                        0.0,
                        0.56,
                        0.28,
                        0.4,
                        if k % 2 == 1 { S.sand } else { S.sand2 },
                        1,
                        None,
                    );
                }
            }
            hu.pop();
            if i % 2 == 0 {
                let p = pp(am, r0 + 0.4, -0.2);
                rwg.push(p[0], p[1], p[2], -am + PI / 2.0, -0.25, 0.0, 1.0);
                rwg.box_(0.0, 0.0, 0.0, 2.2, 1.6, 0.25, if i % 4 != 0 { S.cer } else { S.cer2 }, 1, None);
                rwg.pop();
                let q = pp(am, r0 + 0.25, 1.35);
                gl.strut(
                    [q[0] - m::sin(am) * 0.9, q[1], q[2] + m::cos(am) * 0.9],
                    [q[0] + m::sin(am) * 0.9, q[1], q[2] - m::cos(am) * 0.9],
                    0.06,
                    S.white,
                );
            }
        }
        let ba = gap_a + PI;
        let (bx, bz) = (m::cos(ba) * (r1 + 2.2), m::sin(ba) * (r1 + 2.2));
        let by = h(ba, r1 + 2.2);
        hu.push(bx, by, bz, -ba, 0.0, 0.0, 1.0);
        if fine() {
            crates(&mut hu, -1.2, 0.0, &mut r, 5);
        } else {
            for k in 0..5usize {
                hu.box_(
                    -1.2 + (k % 3) as f64 * 0.9,
                    (k / 3) as f64 * 0.32,
                    0.0,
                    0.8,
                    0.3,
                    0.45,
                    if k % 2 == 1 { P2.od } else { P2.od2 },
                    1,
                    None,
                );
            }
        }
        hu.pop();
        let ca = gap_a + PI * 0.6;
        let (cx, cz) = (m::cos(ca) * (r1 + 3.5), m::sin(ca) * (r1 + 3.5));
        let cy = h(ca, r1 + 3.5);
        hu.push(cx, cy, cz, -ca, 0.0, 0.0, 1.0);
        camo_net(&mut hu, 0.0, 0.0, 3.2, 3.2, 2.0, &mut r);
        hu.box_(0.0, 0.0, 0.0, 2.2, 0.9, 1.8, P2.od2, 1, None);
        hu.pop();
        hu.pop();
        rwg.pop();
        gl.pop();
    }
    hu.weather_all(-1.0, 1.6, 0.22, 0.08);
    let mut md = Model::new();
    let solid = md.add_material(solid_material());
    let glow = md.add_material(glow_material("glow", false));
    let root = md.root;
    md.graph[root].position = ngc_core::three::Vector3::new(x0, y0, z0);
    let hu_o = add_geo(&mut md, root, "", hu.build(), &solid, true);
    let rw = md.add_group(root, "");
    add_geo(&mut md, rw, "", rwg.build(), &solid, false);
    add_geo(&mut md, rw, "", gl.build(), &glow, false);
    md.graph[hu_o].visible = false;
    md.graph[rw].visible = false;
    AaSite { model: md, hu: hu_o, rw, glow }
}

// ------------------------------------------------------------------------------------------- the perimeter fence

/// What buildFence needs to know about the island (`I`): its pad (x, z, `pad.r`, 0 for the default 8.5), whether it
/// is a cave island (the AA slots' radius), and the other structures on it (x, z, `o.r`, 0 for the default 8: the
/// caller leaves out the AA emplacements and the structure itself, as the JS skips them).
#[derive(Clone, Debug, Default)]
pub struct FenceIsland {
    pub pad: Option<(f64, f64, f64)>,
    pub cave: bool,
    pub others: Vec<(f64, f64, f64)>,
}

/// `aaSlotsOf(I)`: war.js's four AA slots round the pad.
pub fn aa_slots_of(i: &FenceIsland) -> Vec<[f64; 2]> {
    let r = if i.cave { 15.0 } else { 22.0 };
    match i.pad {
        Some((px, pz, _)) => (0..4)
            .map(|k| {
                let a = k as f64 * PI / 2.0 + PI / 4.0;
                [px + m::cos(a) * r, pz + m::sin(a) * r]
            })
            .collect(),
        None => Vec::new(),
    }
}

/// `buildFence(g, I, half)`: concrete posts every ~3 m round the back and sides of a site (the front stays open),
/// stepping round the pad, the AA slots and the other sites; with the fine kit chain-link panels, wires, barbed
/// strands, raking struts and an open gate. `g`: the structure's position and yaw; `ground`: main.js's terrainH.
/// Returns the posts' build (smoothed when fine) and the chain-link, or None when no post stands.
pub fn build_fence(
    gx: f64,
    gy: f64,
    gz: f64,
    yaw: f64,
    isl: &FenceIsland,
    half: f64,
    ground: &mut dyn FnMut(f64, f64) -> f64,
) -> Option<(GeoBuild, Option<ChainNet>)> {
    let mut g = Geo::new();
    let (c_, s_) = (m::cos(yaw), m::sin(yaw));
    let w = |u: f64, v: f64| [gx + c_ * u + s_ * v, gz - s_ * u + c_ * v];
    let slots = aa_slots_of(isl);
    let blocked = |u: f64, v: f64| {
        let [x, z] = w(u, v);
        if let Some((px, pz, pr)) = isl.pad
            && m::hypot2(x - px, z - pz) < crate::or(pr, 8.5) + 5.0
        {
            return true;
        }
        if slots.iter().any(|&[sx, sz]| m::hypot2(x - sx, z - sz) < 7.0) {
            return true;
        }
        isl.others.iter().any(|&(ox, oz, or_)| m::hypot2(x - ox, z - oz) < crate::or(or_, 8.0) + 2.5)
    };
    let mut h_at = |u: f64, v: f64| {
        let [x, z] = w(u, v);
        ground(x, z) - gy
    };
    let runs =
        [[[-half, half * 0.45], [-half, -half]], [[-half, -half], [half, -half]], [[half, -half], [half, half * 0.45]]];
    let post = S.conc2;
    let wire = c(0x8a9094);
    let mut net = ChainNet::new(0.11, 2.2, 0xb0b4b4);
    let mut n = 0;
    let fine_ = fine();
    for [[u0, v0], [u1, v1]] in runs {
        let l = m::hypot2(u1 - u0, v1 - v0);
        let k = m::max(1.0, m::round(l / 3.0)) as usize;
        let kf = k as f64;
        let mut prev: Option<(f64, f64, f64)> = None;
        for i in 0..=k {
            let fi = i as f64;
            let (u, v) = (u0 + (u1 - u0) * fi / kf, v0 + (v1 - v0) * fi / kf);
            if blocked(u, v) {
                prev = None;
                continue;
            }
            let y = h_at(u, v);
            let (ou, ov) = (-(v1 - v0) / l, (u1 - u0) / l);
            if fine_ {
                let ya = m::atan2(-(v1 - v0), u1 - u0);
                g.push(u, y, v, ya, 0.0, 0.0, 1.0);
                g.box_(0.0, -0.4, 0.0, 0.13, 2.45, 0.13, post, 1, None);
                g.box_(0.0, 2.0, 0.0, 0.11, 0.05, 0.11, shade(post, 0.9), 0, None);
                g.pop();
                g.strut([u, y + 2.0, v], [u - ou * 0.45, y + 2.45, v - ov * 0.45], 0.08, post);
                let ends = i == 0
                    || i == k
                    || blocked(u0 + (u1 - u0) * (fi + 1.0) / kf, v0 + (v1 - v0) * (fi + 1.0) / kf)
                    || prev.is_none();
                if ends {
                    let d = if i == 0 || prev.is_none() { 1.0 } else { -1.0 };
                    let (eu, ev) = (u + d * (u1 - u0) / l * 1.4, v + d * (v1 - v0) / l * 1.4);
                    let ey = h_at(eu, ev) + 0.05;
                    g.strut([u, y + 1.6, v], [eu, ey, ev], 0.1, post);
                }
                if let Some((pu, pv, py)) = prev {
                    net.quad([pu, py + 0.04, pv], [u, y + 0.04, v], [u, y + 1.95, v], [pu, py + 1.95, pv]);
                    for h in [0.05, 1.0, 1.95] {
                        g.strut([pu, py + h, pv], [u, y + h, v], 0.012, wire);
                    }
                    for q in [0.15, 0.29, 0.43] {
                        g.strut(
                            [pu - ou * q, py + 2.0 + q, pv - ov * q],
                            [u - ou * q, y + 2.0 + q, v - ov * q],
                            0.01,
                            S.dark,
                        );
                    }
                }
                n += 1;
                prev = Some((u, v, y));
                continue;
            }
            g.box_(u, y - 0.3, v, 0.14, 2.75, 0.14, post, 1, None);
            n += 1;
            g.strut([u, y + 2.4, v], [u - ou * 0.4, y + 2.75, v - ov * 0.4], 0.05, post);
            if let Some((pu, pv, py)) = prev {
                for h in [0.1, 0.8, 1.5, 2.2] {
                    g.strut([pu, py + h, pv], [u, y + h, v], 0.025, wire);
                }
                for q in [0.15, 0.27, 0.39] {
                    g.strut(
                        [pu - ou * q, py + 2.4 + q * 0.85, pv - ov * q],
                        [u - ou * q, y + 2.4 + q * 0.85, v - ov * q],
                        0.018,
                        S.dark,
                    );
                }
            }
            prev = Some((u, v, y));
        }
    }
    if n == 0 {
        return None;
    }
    if !fine_ {
        return Some((g.build(), None));
    }
    let (gu, gv) = (-half, half * 0.45);
    if !blocked(gu, gv) {
        let y = h_at(gu, gv);
        let gl = 3.2;
        let p0 = [gu, y, gv + 0.15];
        let p1 = [gu - gl * 0.55, y, gv + 0.15 + gl * 0.83];
        g.cyl(gu, y - 0.3, gv + 0.15, 0.06, 2.4, 8, S.steel, 2, 0.06, None);
        g.cyl(gu, y + 2.1, gv + 0.15, 0.075, 0.05, 8, S.steel, 2, 0.075, None);
        let gy0 = h_at(p1[0], p1[2]);
        for h in [0.08, 1.9] {
            pipe(&mut g, [p0[0], y + h, p0[2]], [p1[0], gy0 + h, p1[2]], 0.03, 5, S.steel, 0);
        }
        pipe(&mut g, [p1[0], gy0 + 0.08, p1[2]], [p1[0], gy0 + 1.9, p1[2]], 0.03, 5, S.steel, 0);
        pipe(&mut g, [p0[0], y + 0.08, p0[2]], [p1[0], gy0 + 1.9, p1[2]], 0.02, 4, S.steel, 0);
        for h in [0.6, 1.3] {
            g.cyl(p0[0], y + h, p0[2] + 0.02, 0.05, 0.12, 6, S.dark, 3, 0.05, None);
        }
        net.quad(
            [p0[0], y + 0.1, p0[2]],
            [p1[0], gy0 + 0.1, p1[2]],
            [p1[0], gy0 + 1.88, p1[2]],
            [p0[0], y + 1.88, p0[2]],
        );
    }
    let mut d = g.build();
    smooth_data(&mut d, 72.0);
    Some((d, Some(net)))
}

impl FactionStructure {
    /// The fence the JS adds on the first `tick` once the site knows its island (`attach({ s: { I } })` and
    /// `setStructGround`): call once, before the first `tick`, with the structure's place. Returns whether one was
    /// built (the JS builds it at most once).
    pub fn add_fence(
        &mut self,
        gx: f64,
        gy: f64,
        gz: f64,
        yaw: f64,
        isl: &FenceIsland,
        ground: &mut dyn FnMut(f64, f64) -> f64,
    ) -> bool {
        let half = self.r - 1.0 + 4.0;
        let Some((d, net)) = build_fence(gx, gy, gz, yaw, isl, half, ground) else { return false };
        let solid = "solid".to_string();
        match net {
            None => {
                self.model.add_mesh(self.h_intact, "", geo_from(&d), &solid);
            }
            Some(net) => {
                let grp = self.model.add_group(self.h_intact, "");
                self.model.add_mesh(grp, "", geo_from(&d), &solid);
                if let Some(geo) = net.geometry() {
                    let key = chain_key(net.hw, net.color);
                    if self.model.material(&key).is_none() {
                        self.model.add_material(chain_material(net.hw, net.color));
                        self.model.textures.push(chain_texture(net.hw, net.color));
                    }
                    self.model.add_mesh(grp, "chainlink", geo, &key);
                }
            }
        }
        true
    }
}
