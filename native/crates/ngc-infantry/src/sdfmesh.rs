//! infantry/sdfmesh.js: signed-distance primitives, ordered material/skin blends and surface nets.
//! Surface arrays retain every explicit JS Float32Array store (represented as widened f32 values).
pub use crate::headcodec::Surface;
use ngc_core::jsmath as m;
use std::{fmt, rc::Rc};
pub type Field = Rc<dyn Fn(f64, f64, f64) -> f64>;
pub type Paint = Rc<dyn Fn(f64, f64, f64, f64, f64, f64) -> Option<u32>>;
#[derive(Clone)]
pub enum Scalar {
    Number(f64),
    Function(Field),
}
impl fmt::Debug for Scalar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(n) => n.fmt(f),
            Self::Function(_) => f.write_str("field"),
        }
    }
}
impl From<f64> for Scalar {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}
impl Scalar {
    pub fn at(&self, x: f64, y: f64, z: f64) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Function(f) => f(x, y, z),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Material {
    pub col: Scalar,
    pub erdl: f64,
    pub mitch: f64,
    pub skin: f64,
    pub fold: Scalar,
    pub rough: Scalar,
    pub metal: f64,
    pub paint: f64,
}
impl Material {
    pub fn new(col: u32) -> Self {
        Self {
            col: Scalar::Number(col as f64),
            erdl: 0.0,
            mitch: 0.0,
            skin: 0.0,
            fold: 0.0.into(),
            rough: 0.9.into(),
            metal: 0.0,
            paint: 0.0,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Joint {
    pub p: [f64; 3],
    pub ax: [f64; 3],
    pub r: f64,
}
#[derive(Clone, Debug)]
pub enum Skin {
    Name(String),
    Chain { bones: Vec<String>, joints: Vec<Joint> },
}
impl From<&str> for Skin {
    fn from(s: &str) -> Self {
        Self::Name(s.into())
    }
}
#[derive(Clone)]
pub struct Options {
    pub k: f64,
    pub sub: bool,
    pub material: Option<Material>,
    pub skin: Option<Skin>,
    pub disp: Option<Field>,
    pub disp_max: f64,
}
impl Default for Options {
    fn default() -> Self {
        Self { k: 0.01, sub: false, material: None, skin: None, disp: None, disp_max: 0.0 }
    }
}
impl fmt::Debug for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("k", &self.k)
            .field("sub", &self.sub)
            .field("material", &self.material)
            .field("skin", &self.skin)
            .finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub enum Shape {
    Capsule { a: [f64; 3], ba: [f64; 3], l2: f64, il2: f64, rr: f64, a2: f64, ra: f64, rb: f64 },
    Ellip { c: [f64; 3], r: [f64; 3], ir: [f64; 3], ir2: [f64; 3], rot: Option<[f64; 9]> },
    Rbox { c: [f64; 3], b: [f64; 3], rad: f64, rot: Option<[f64; 9]> },
    Torus { c: [f64; 3], r0: f64, r: f64, rot: Option<[f64; 9]>, sx: f64, sz: f64 },
    Ecyl { c: [f64; 3], rx: f64, rz: f64, hh: f64, rad: f64, rot: Option<[f64; 9]> },
    Band { c: [f64; 3], rx: f64, rz: f64, hh: f64, th: f64, rad: f64, rot: Option<[f64; 9]> },
    Plane { c: [f64; 3], n: [f64; 3] },
    Field(Field),
}
impl fmt::Debug for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SDF shape")
    }
}
#[derive(Clone, Debug)]
pub struct Primitive {
    pub shape: Shape,
    pub bounds: [f64; 6],
    pub grow: f64,
    pub options: Options,
}
#[derive(Clone, Debug, Default)]
pub struct SdfKit {
    pub prims: Vec<Primitive>,
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn rot_mat(rx: f64, ry: f64, rz: f64) -> [f64; 9] {
    let (cx, sx, cy, sy, cz, sz) = (m::cos(rx), m::sin(rx), m::cos(ry), m::sin(ry), m::cos(rz), m::sin(rz));
    [
        cy * cz,
        -cy * sz,
        sy,
        cx * sz + sx * sy * cz,
        cx * cz - sx * sy * sz,
        -sx * cy,
        sx * sz - cx * sy * cz,
        sx * cz + cx * sy * sz,
        cx * cy,
    ]
}
fn rm(rot: Option<&[f64]>) -> Option<[f64; 9]> {
    rot.map(|r| {
        if r.len() == 9 {
            r.try_into().unwrap()
        } else {
            rot_mat(*r.first().unwrap_or(&0.0), *r.get(1).unwrap_or(&0.0), *r.get(2).unwrap_or(&0.0))
        }
    })
}
fn bbox(c: [f64; 3], r: f64) -> [f64; 6] {
    [c[0] - r, c[1] - r, c[2] - r, c[0] + r, c[1] + r, c[2] + r]
}
impl SdfKit {
    pub fn new() -> Self {
        Self::default()
    }
    fn push(&mut self, shape: Shape, bounds: [f64; 6], o: Options) -> &mut Self {
        let grow = o.disp_max + m::max(0.0, o.k);
        self.prims.push(Primitive { shape, bounds, grow, options: o });
        self
    }
    pub fn capsule(&mut self, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64, o: Options) -> &mut Self {
        let bax = b[0] - a[0];
        let bay = b[1] - a[1];
        let ba_z = b[2] - a[2];
        let l2 = bax * bax + bay * bay + ba_z * ba_z;
        let rr = ra - rb;
        let a2 = l2 - rr * rr;
        let il2 = 1.0 / m::max(1e-12, l2);
        let r = m::max(ra, rb);
        self.push(
            Shape::Capsule { a, ba: [bax, bay, ba_z], l2, il2, rr, a2, ra, rb },
            [
                m::min(a[0], b[0]) - r,
                m::min(a[1], b[1]) - r,
                m::min(a[2], b[2]) - r,
                m::max(a[0], b[0]) + r,
                m::max(a[1], b[1]) + r,
                m::max(a[2], b[2]) + r,
            ],
            o,
        )
    }
    pub fn ellip(&mut self, c: [f64; 3], r: [f64; 3], rot: Option<&[f64]>, o: Options) -> &mut Self {
        let rot = rm(rot);
        let max = m::max(m::max(r[0], r[1]), r[2]);
        self.push(
            Shape::Ellip {
                c,
                r,
                ir: [1.0 / r[0], 1.0 / r[1], 1.0 / r[2]],
                ir2: [1.0 / (r[0] * r[0]), 1.0 / (r[1] * r[1]), 1.0 / (r[2] * r[2])],
                rot,
            },
            bbox(c, max),
            o,
        )
    }
    pub fn sphere(&mut self, c: [f64; 3], r: f64, o: Options) -> &mut Self {
        self.ellip(c, [r, r, r], None, o)
    }
    pub fn rbox(&mut self, c: [f64; 3], h: [f64; 3], rad: f64, rot: Option<&[f64]>, o: Options) -> &mut Self {
        let rot = rm(rot);
        let max = m::hypot3(h[0], h[1], h[2]);
        let rad = m::min(m::min(m::min(rad, h[0]), h[1]), h[2]);
        self.push(Shape::Rbox { c, b: [h[0] - rad, h[1] - rad, h[2] - rad], rad, rot }, bbox(c, max), o)
    }
    pub fn torus(
        &mut self,
        c: [f64; 3],
        r0: f64,
        r: f64,
        rot: Option<&[f64]>,
        o: Options,
        sx: f64,
        sz: f64,
    ) -> &mut Self {
        let rot = rm(rot);
        let max = r0 * m::max(sx, sz) + r;
        self.push(Shape::Torus { c, r0, r, rot, sx, sz }, bbox(c, max), o)
    }
    pub fn ecyl(
        &mut self,
        c: [f64; 3],
        rx: f64,
        rz: f64,
        hh: f64,
        rad: f64,
        rot: Option<&[f64]>,
        o: Options,
    ) -> &mut Self {
        let rot = rm(rot);
        let max = m::hypot2(m::max(rx, rz), hh);
        let rad = m::min(m::min(m::min(rad, rx), rz), hh);
        self.push(Shape::Ecyl { c, rx, rz, hh, rad, rot }, bbox(c, max), o)
    }
    pub fn band(
        &mut self,
        c: [f64; 3],
        rx: f64,
        rz: f64,
        hh: f64,
        th: f64,
        rot: Option<&[f64]>,
        o: Options,
        rad: f64,
    ) -> &mut Self {
        let rot = rm(rot);
        let max = m::hypot2(m::max(rx, rz) + th, hh);
        let rad = m::min(m::min(rad, th * 0.99), hh * 0.99);
        self.push(Shape::Band { c, rx, rz, hh, th, rad, rot }, bbox(c, max), o)
    }
    pub fn field(&mut self, f: Field, bounds: [f64; 6], o: Options) -> &mut Self {
        self.push(Shape::Field(f), bounds, o)
    }
    pub fn plane(&mut self, c: [f64; 3], n: [f64; 3], bounds: [f64; 6], mut o: Options) -> &mut Self {
        let l = m::hypot3(n[0], n[1], n[2]);
        o.sub = true;
        self.push(Shape::Plane { c, n: [n[0] / l, n[1] / l, n[2] / l] }, bounds, o)
    }
}
fn local(c: [f64; 3], rot: &Option<[f64; 9]>, x: f64, y: f64, z: f64) -> [f64; 3] {
    let (lx, ly, lz) = (x - c[0], y - c[1], z - c[2]);
    if let Some(r) = rot {
        [r[0] * lx + r[3] * ly + r[6] * lz, r[1] * lx + r[4] * ly + r[7] * lz, r[2] * lx + r[5] * ly + r[8] * lz]
    } else {
        [lx, ly, lz]
    }
}
fn sign(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() {
        x
    } else if x < 0.0 {
        -1.0
    } else {
        1.0
    }
}
pub fn prim_dist(p: &Primitive, x: f64, y: f64, z: f64) -> f64 {
    match &p.shape {
        Shape::Capsule { a, ba, l2, il2, rr, a2, ra, rb } => {
            let (pax, pay, paz) = (x - a[0], y - a[1], z - a[2]);
            let yv = pax * ba[0] + pay * ba[1] + paz * ba[2];
            let zv = yv - l2;
            let qx = pax * l2 - ba[0] * yv;
            let qy = pay * l2 - ba[1] * yv;
            let qz = paz * l2 - ba[2] * yv;
            let x2 = qx * qx + qy * qy + qz * qz;
            let y2 = yv * yv * l2;
            let z2 = zv * zv * l2;
            let k = sign(*rr) * rr * rr * x2;
            if sign(zv) * a2 * z2 > k {
                return (x2 + z2).sqrt() * il2 - rb;
            }
            if sign(yv) * a2 * y2 < k {
                return (x2 + y2).sqrt() * il2 - ra;
            }
            ((x2 * a2 * il2).sqrt() + yv * rr) * il2 - ra
        }
        Shape::Ellip { c, r, ir, ir2, rot } => {
            let [lx, ly, lz] = local(*c, rot, x, y, z);
            let k0 = m::hypot3(lx * ir[0], ly * ir[1], lz * ir[2]);
            let k1 = m::hypot3(lx * ir2[0], ly * ir2[1], lz * ir2[2]);
            if k1 < 1e-9 { -m::min(m::min(r[0], r[1]), r[2]) } else { k0 * (k0 - 1.0) / k1 }
        }
        Shape::Rbox { c, b, rad, rot } => {
            let [lx, ly, lz] = local(*c, rot, x, y, z);
            let (qx, qy, qz) = (lx.abs() - b[0], ly.abs() - b[1], lz.abs() - b[2]);
            m::hypot3(m::max(qx, 0.0), m::max(qy, 0.0), m::max(qz, 0.0)) + m::min(m::max(m::max(qx, qy), qz), 0.0) - rad
        }
        Shape::Torus { c, r0, r, rot, sx, sz } => {
            let [lx, ly, lz] = local(*c, rot, x, y, z);
            let qx = m::hypot2(lx / sx, lz / sz) - r0;
            m::hypot2(qx, ly) - r
        }
        Shape::Ecyl { c, rx, rz, hh, rad, rot } => {
            let [lx, ly, lz] = local(*c, rot, x, y, z);
            let rl = m::hypot2(lx / rx, lz / rz);
            let dr = (rl - 1.0) * m::min(*rx, *rz) + rad;
            let dy = ly.abs() - hh + rad;
            m::min(m::max(dr, dy), 0.0) + m::hypot2(m::max(dr, 0.0), m::max(dy, 0.0)) - rad
        }
        Shape::Band { c, rx, rz, hh, th, rad, rot } => {
            let [lx, ly, lz] = local(*c, rot, x, y, z);
            let rl = m::hypot2(lx / rx, lz / rz);
            let dr = ((rl - 1.0) * m::min(*rx, *rz)).abs() - th + rad;
            let dy = ly.abs() - hh + rad;
            m::min(m::max(dr, dy), 0.0) + m::hypot2(m::max(dr, 0.0), m::max(dy, 0.0)) - rad
        }
        Shape::Plane { c, n } => (x - c[0]) * n[0] + (y - c[1]) * n[1] + (z - c[2]) * n[2],
        Shape::Field(f) => f(x, y, z),
    }
}
fn in_box(b: [f64; 6], x: f64, y: f64, z: f64, g: f64) -> bool {
    x > b[0] - g && y > b[1] - g && z > b[2] - g && x < b[3] + g && y < b[4] + g && z < b[5] + g
}
fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return if a < b { a } else { b };
    }
    let h = m::max(k - (a - b).abs(), 0.0) / k;
    m::min(a, b) - h * h * k * 0.25
}
fn field(prims: &[Primitive], list: &[usize], x: f64, y: f64, z: f64, guard: f64) -> f64 {
    let (mut d, mut any) = (1.0, false);
    for &i in list {
        let p = &prims[i];
        if !in_box(p.bounds, x, y, z, p.grow + guard) {
            continue;
        }
        let mut di = prim_dist(p, x, y, z);
        if let Some(f) = &p.options.disp {
            di += f(x, y, z);
        }
        if p.options.sub {
            if any {
                d = -smin(-d, di, p.options.k);
            }
        } else if !any {
            d = di;
            any = true;
        } else {
            d = smin(d, di, p.options.k);
        }
    }
    d
}
fn add(acc: &mut Vec<(String, f64)>, name: &str, w: f64) {
    if let Some((_, v)) = acc.iter_mut().find(|(n, _)| n == name) {
        *v += w;
    } else {
        acc.push((name.into(), w));
    }
}
pub fn chain_weights(skin: &Skin, x: f64, y: f64, z: f64, out: &mut Vec<(String, f64)>) {
    match skin {
        Skin::Name(n) => add(out, n, 1.0),
        Skin::Chain { bones, joints } => {
            let mut prev = 1.0;
            for (i, b) in bones.iter().enumerate() {
                let mut s = 0.0;
                if let Some(j) = joints.get(i) {
                    s = sstep(-j.r, j.r, (x - j.p[0]) * j.ax[0] + (y - j.p[1]) * j.ax[1] + (z - j.p[2]) * j.ax[2]);
                    s = m::min(s, 1.0);
                }
                let w = prev * (1.0 - s);
                if w > 1e-4 {
                    add(out, b, w);
                }
                prev *= s;
                if prev < 1e-5 {
                    break;
                }
            }
        }
    }
}
pub fn top4(acc: &[(String, f64)], bone_index: &[(String, usize)]) -> ([usize; 4], [f64; 4]) {
    let mut e = acc.to_vec();
    e.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    e.truncate(4);
    let mut t = 0.0;
    for (_, w) in &e {
        t += w;
    }
    let mut si = [0; 4];
    let mut sw = [0.0; 4];
    for (i, (n, w)) in e.iter().enumerate() {
        si[i] = bone_index.iter().find(|(b, _)| b == n).map(|(_, i)| *i).unwrap_or(0);
        sw[i] = w / t;
    }
    (si, sw)
}
#[derive(Clone)]
pub struct MeshOptions {
    pub clip: Option<[f64; 6]>,
    pub clip_fn: Option<Field>,
    pub paint: Option<Paint>,
    pub band: Option<f64>,
    pub iters: usize,
}
impl Default for MeshOptions {
    fn default() -> Self {
        Self { clip: None, clip_fn: None, paint: None, band: None, iters: 3 }
    }
}
fn f32v(x: f64) -> f64 {
    x as f32 as f64
}
fn lin(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { m::pow((c + 0.055) / 1.055, 2.4) }
}
fn rgb(h: f64) -> [f64; 3] {
    let h = m::to_int32(h);
    [((h >> 16) & 255) as f64 / 255.0, ((h >> 8) & 255) as f64 / 255.0, (h & 255) as f64 / 255.0]
}
fn quad(v: &[f64], t: &mut Vec<usize>, a: i32, mut b: i32, c: i32, mut d: i32, flip: bool) {
    if a < 0 || b < 0 || c < 0 || d < 0 {
        return;
    }
    if flip {
        std::mem::swap(&mut b, &mut d);
    }
    let (a, b, c, d) = (a as usize, b as usize, c as usize, d as usize);
    let sq = |x: f64| x * x;
    let ac = sq(v[a * 3] - v[c * 3]) + sq(v[a * 3 + 1] - v[c * 3 + 1]) + sq(v[a * 3 + 2] - v[c * 3 + 2]);
    let bd = sq(v[b * 3] - v[d * 3]) + sq(v[b * 3 + 1] - v[d * 3 + 1]) + sq(v[b * 3 + 2] - v[d * 3 + 2]);
    if ac <= bd {
        t.extend([a, b, c, a, c, d]);
    } else {
        t.extend([a, b, d, b, c, d]);
    }
}
impl SdfKit {
    pub fn mesh(&self, h: f64, o: &MeshOptions) -> Option<Surface> {
        let p = &self.prims;
        if p.is_empty() {
            return None;
        }
        let mut b =
            [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in p {
            if !p.options.sub {
                for i in 0..3 {
                    b[i] = m::min(b[i], p.bounds[i] - p.grow);
                    b[i + 3] = m::max(b[i + 3], p.bounds[i + 3] + p.grow);
                }
            }
        }
        if let Some(clip) = o.clip {
            for i in 0..3 {
                b[i] = m::max(b[i], clip[i]);
                b[i + 3] = m::min(b[i + 3], clip[i + 3]);
            }
        }
        let ox = b[0] - 2.0 * h;
        let oy = b[1] - 2.0 * h;
        let oz = b[2] - 2.0 * h;
        let nx = ((b[3] - b[0]) / h).ceil() as usize + 5;
        let ny = ((b[4] - b[1]) / h).ceil() as usize + 5;
        let nz = ((b[5] - b[2]) / h).ceil() as usize + 5;
        let mut f = vec![0.0f64; nx * ny * nz];
        let idx = |i: usize, j: usize, k: usize| i + nx * (j + ny * k);
        let guard = 2.0 * h;
        const BS: usize = 8;
        let nbx = (nx as f64 / BS as f64).ceil() as usize;
        let nby = (ny as f64 / BS as f64).ceil() as usize;
        let nbz = (nz as f64 / BS as f64).ceil() as usize;
        let mut bl = vec![Vec::<usize>::new(); nbx * nby * nbz];
        for bk in (0..nz).step_by(BS) {
            for bj in (0..ny).step_by(BS) {
                for bi in (0..nx).step_by(BS) {
                    let x0 = ox + bi as f64 * h;
                    let y0 = oy + bj as f64 * h;
                    let z0 = oz + bk as f64 * h;
                    let x1 = x0 + BS as f64 * h;
                    let y1 = y0 + BS as f64 * h;
                    let z1 = z0 + BS as f64 * h;
                    let mut list = vec![];
                    let g2 = guard + 2.0 * h;
                    for (i, p) in p.iter().enumerate() {
                        let g = p.grow + g2;
                        let bb = p.bounds;
                        if bb[0] - g < x1
                            && bb[3] + g > x0
                            && bb[1] - g < y1
                            && bb[4] + g > y0
                            && bb[2] - g < z1
                            && bb[5] + g > z0
                        {
                            list.push(i);
                        }
                    }
                    let ie = nx.min(bi + BS);
                    let je = ny.min(bj + BS);
                    let ke = nz.min(bk + BS);
                    let fill = if !list.iter().any(|i| !p[*i].options.sub) {
                        Some(1.0)
                    } else if let Some(band) = o.band.filter(|v| *v != 0.0) {
                        let hd = 3.0f64.sqrt() * BS as f64 * h * 0.5;
                        let dc = field(p, &list, (x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5, hd + g2);
                        if dc.abs() > hd * band + 2.0 * h {
                            Some(if dc > 0.0 { m::max(dc - hd * band, h) } else { m::min(dc + hd * band, -h) })
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    for k in bk..ke {
                        for j in bj..je {
                            for i in bi..ie {
                                f[idx(i, j, k)] = f32v(fill.unwrap_or_else(|| {
                                    field(p, &list, ox + i as f64 * h, oy + j as f64 * h, oz + k as f64 * h, guard)
                                }));
                            }
                        }
                    }
                    bl[bi / BS + nbx * (bj / BS + nby * (bk / BS))] = list;
                }
            }
        }
        let block_of = |x: f64, y: f64, z: f64| {
            let i = clamp(((x - ox) / h / BS as f64).floor(), 0.0, (nbx - 1) as f64) as usize;
            let j = clamp(((y - oy) / h / BS as f64).floor(), 0.0, (nby - 1) as f64) as usize;
            let k = clamp(((z - oz) / h / BS as f64).floor(), 0.0, (nbz - 1) as f64) as usize;
            &bl[i + nbx * (j + nby * k)]
        };
        if let Some(clip) = &o.clip_fn {
            for k in 0..nz {
                for j in 0..ny {
                    for i in 0..nx {
                        let q = idx(i, j, k);
                        f[q] = f32v(m::max(f[q], clip(ox + i as f64 * h, oy + j as f64 * h, oz + k as f64 * h)));
                    }
                }
            }
        }
        let mut cv = vec![-1i32; (nx - 1) * (ny - 1) * (nz - 1)];
        let ci = |i: usize, j: usize, k: usize| i + (nx - 1) * (j + (ny - 1) * k);
        let mut v = vec![];
        let edges = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
        let mut cd = [0.0; 8];
        for k in 0..nz - 1 {
            for j in 0..ny - 1 {
                for i in 0..nx - 1 {
                    let mut mask = 0u32;
                    for c in 0..8 {
                        let val = f[idx(i + (c & 1), j + ((c >> 1) & 1), k + ((c >> 2) & 1))];
                        cd[c] = val;
                        if val < 0.0 {
                            mask |= 1 << c;
                        }
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    let (mut sx, mut sy, mut sz, mut n) = (0.0, 0.0, 0.0, 0.0);
                    for (a, b) in edges {
                        let da = cd[a];
                        let db = cd[b];
                        if (da < 0.0) == (db < 0.0) {
                            continue;
                        }
                        let t = da / (da - db);
                        sx += (a & 1) as f64 + t * ((b & 1) as f64 - (a & 1) as f64);
                        sy += ((a >> 1) & 1) as f64 + t * (((b >> 1) & 1) as f64 - ((a >> 1) & 1) as f64);
                        sz += ((a >> 2) & 1) as f64 + t * (((b >> 2) & 1) as f64 - ((a >> 2) & 1) as f64);
                        n += 1.0;
                    }
                    cv[ci(i, j, k)] = (v.len() / 3) as i32;
                    v.extend([
                        ox + (i as f64 + sx / n) * h,
                        oy + (j as f64 + sy / n) * h,
                        oz + (k as f64 + sz / n) * h,
                    ]);
                }
            }
        }
        let mut t = vec![];
        for k in 0..nz - 1 {
            for j in 0..ny - 1 {
                for i in 0..nx - 1 {
                    let s0 = f[idx(i, j, k)] < 0.0;
                    if j > 0 && k > 0 && (f[idx(i + 1, j, k)] < 0.0) != s0 {
                        quad(
                            &v,
                            &mut t,
                            cv[ci(i, j - 1, k - 1)],
                            cv[ci(i, j, k - 1)],
                            cv[ci(i, j, k)],
                            cv[ci(i, j - 1, k)],
                            !s0,
                        );
                    }
                    if i > 0 && k > 0 && (f[idx(i, j + 1, k)] < 0.0) != s0 {
                        quad(
                            &v,
                            &mut t,
                            cv[ci(i - 1, j, k - 1)],
                            cv[ci(i - 1, j, k)],
                            cv[ci(i, j, k)],
                            cv[ci(i, j, k - 1)],
                            !s0,
                        );
                    }
                    if i > 0 && j > 0 && (f[idx(i, j, k + 1)] < 0.0) != s0 {
                        quad(
                            &v,
                            &mut t,
                            cv[ci(i - 1, j - 1, k)],
                            cv[ci(i, j - 1, k)],
                            cv[ci(i, j, k)],
                            cv[ci(i - 1, j, k)],
                            !s0,
                        );
                    }
                }
            }
        }
        let nv = v.len() / 3;
        let mut nor = vec![0.0; nv * 3];
        let e = h * 0.2;
        for vi in 0..nv {
            let (mut x, mut y, mut z) = (v[vi * 3], v[vi * 3 + 1], v[vi * 3 + 2]);
            let (x0, y0, z0) = (x, y, z);
            let list = block_of(x, y, z);
            let at = |x, y, z| {
                let mut d = field(p, list, x, y, z, guard);
                if let Some(clip) = &o.clip_fn {
                    d = m::max(d, clip(x, y, z));
                }
                d
            };
            let grad = |x, y, z| {
                [
                    at(x + e, y, z) - at(x - e, y, z),
                    at(x, y + e, z) - at(x, y - e, z),
                    at(x, y, z + e) - at(x, y, z - e),
                ]
            };
            for _ in 0..o.iters {
                let d = at(x, y, z);
                if d.abs() < h * 1e-3 {
                    break;
                }
                let g = grad(x, y, z);
                let gl2 = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]) / (4.0 * e * e);
                if gl2 < 1e-8 {
                    break;
                }
                let s = d / gl2 / (2.0 * e);
                x -= g[0] * s;
                y -= g[1] * s;
                z -= g[2] * s;
            }
            let mx = x - x0;
            let my = y - y0;
            let mz = z - z0;
            let ml = m::hypot3(mx, my, mz);
            let lim = h * 0.9;
            if ml > lim {
                x = x0 + mx * lim / ml;
                y = y0 + my * lim / ml;
                z = z0 + mz * lim / ml;
            }
            v[vi * 3] = x;
            v[vi * 3 + 1] = y;
            v[vi * 3 + 2] = z;
            let g = grad(x, y, z);
            let l = m::hypot3(g[0], g[1], g[2]);
            let l = if l != 0.0 { l } else { 1.0 };
            nor[vi * 3] = f32v(g[0] / l);
            nor[vi * 3 + 1] = f32v(g[1] / l);
            nor[vi * 3 + 2] = f32v(g[2] / l);
        }
        let mut out = Surface {
            pos: vec![],
            nor,
            col: vec![0.0; nv * 3],
            fig: vec![0.0; nv * 4],
            rm: vec![0.0; nv * 2],
            pt: vec![0.0; nv],
            skin_acc: Vec::with_capacity(nv),
            tris: t.len() / 3,
            index: t,
            verts: nv,
            cell: h,
        };
        let (mut dl, mut pl) = (Vec::<f64>::new(), Vec::<usize>::new());
        for vi in 0..nv {
            let (x, y, z) = (v[vi * 3], v[vi * 3 + 1], v[vi * 3 + 2]);
            dl.clear();
            pl.clear();
            let mut dmin = f64::INFINITY;
            for &pi in block_of(x, y, z) {
                let p = &p[pi];
                if p.options.sub || !in_box(p.bounds, x, y, z, p.grow + guard) {
                    continue;
                }
                let mut d = prim_dist(p, x, y, z);
                if let Some(f) = &p.options.disp {
                    d += f(x, y, z);
                }
                dl.push(d);
                pl.push(pi);
                if d < dmin {
                    dmin = d;
                }
            }
            let (mut wt, mut cr, mut cg, mut cb, mut f0, mut f1, mut f2, mut f3, mut r0, mut r1, mut p0) =
                (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            let mut acc = vec![];
            for (i, &pi) in pl.iter().enumerate() {
                let p = &p[pi];
                let kk = m::max(p.options.k, h * 0.5);
                let w0 = 1.0 - (dl[i] - dmin) / kk;
                if w0 <= 0.0 {
                    continue;
                }
                let w = w0 * w0 * w0;
                if let Some(m) = &p.options.material {
                    let c = rgb(m.col.at(x, y, z));
                    let mf = m.fold.at(x, y, z);
                    let mr = m.rough.at(x, y, z);
                    cr += lin(c[0]) * w;
                    cg += lin(c[1]) * w;
                    cb += lin(c[2]) * w;
                    f0 += m.erdl * w;
                    f1 += m.mitch * w;
                    f2 += m.skin * w;
                    f3 += mf * w;
                    r0 += mr * w;
                    r1 += m.metal * w;
                    p0 += m.paint * w;
                    wt += w;
                }
                if let Some(skin) = &p.options.skin {
                    let mut a = vec![];
                    chain_weights(skin, x, y, z, &mut a);
                    for (k, v) in a {
                        add(&mut acc, &k, v * w);
                    }
                }
            }
            if wt > 0.0 {
                out.col[vi * 3] = f32v(cr / wt);
                out.col[vi * 3 + 1] = f32v(cg / wt);
                out.col[vi * 3 + 2] = f32v(cb / wt);
                out.fig[vi * 4] = f32v(f0 / wt);
                out.fig[vi * 4 + 1] = f32v(f1 / wt);
                out.fig[vi * 4 + 2] = f32v(f2 / wt);
                out.fig[vi * 4 + 3] = f32v(f3 / wt);
                out.rm[vi * 2] = f32v(r0 / wt);
                out.rm[vi * 2 + 1] = f32v(r1 / wt);
                out.pt[vi] = f32v(p0 / wt);
            } else {
                out.col[vi * 3] = f32v(0.2);
                out.col[vi * 3 + 1] = f32v(0.2);
                out.col[vi * 3 + 2] = f32v(0.2);
                out.rm[vi * 2] = f32v(0.9);
            }
            if let Some(paint) = &o.paint {
                if let Some(hx) = paint(x, y, z, out.nor[vi * 3], out.nor[vi * 3 + 1], out.nor[vi * 3 + 2]) {
                    let c = rgb(hx as f64);
                    out.col[vi * 3] = f32v(lin(c[0]));
                    out.col[vi * 3 + 1] = f32v(lin(c[1]));
                    out.col[vi * 3 + 2] = f32v(lin(c[2]));
                    out.fig[vi * 4] = 0.0;
                    out.fig[vi * 4 + 1] = 0.0;
                    out.pt[vi] = 0.0;
                }
            }
            out.skin_acc.push(acc);
        }
        out.pos = v.into_iter().map(f32v).collect();
        Some(out)
    }
}
