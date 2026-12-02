//! humanfig.js headSdf, its tabulated curves and shared per-point colour/hair/roughness caches.
use crate::{
    humanfig::{SKIN0, at, chains, data, material},
    sdfmesh::{Material, Options, Scalar, SdfKit, Skin},
};
use ngc_core::jsmath as m;
use serde_json::Value;
use std::{cell::RefCell, rc::Rc};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = m::max(0.0, m::min(1.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}
fn g2(d: f64, w: f64) -> f64 {
    m::exp(-(d * d) / (w * w))
}
fn smax(a: f64, b: f64, k: f64) -> f64 {
    let h = m::max(k - (a - b).abs(), 0.0) / k;
    m::max(a, b) + h * h * k * 0.25
}
fn opt(k: f64, mat: Material, skin: Skin) -> Options {
    Options { k, material: Some(mat), skin: Some(skin), ..Default::default() }
}
fn sub(k: f64) -> Options {
    Options { k, sub: true, ..Default::default() }
}
fn linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { m::pow((v + 0.055) / 1.055, 2.4) }
}
fn srgb(v: f64) -> f64 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * m::pow(v, 1.0 / 2.4) - 0.055 }
}
fn lin_of(h: u32) -> [f64; 3] {
    [
        linear(((h >> 16) & 255) as f64 / 255.0),
        linear(((h >> 8) & 255) as f64 / 255.0),
        linear((h & 255) as f64 / 255.0),
    ]
}
fn hex_of_lin(c: [f64; 3]) -> u32 {
    let r = m::to_int32(m::round(m::max(0.0, m::min(1.0, srgb(c[0]))) * 255.0));
    let g = m::to_int32(m::round(m::max(0.0, m::min(1.0, srgb(c[1]))) * 255.0));
    let b = m::to_int32(m::round(m::max(0.0, m::min(1.0, srgb(c[2]))) * 255.0));
    ((r << 16) | (g << 8) | b) as u32
}
fn lerp_hex(c: &mut [f64; 3], hex: u32, t: f64) {
    let b = lin_of(hex);
    let u = m::max(0.0, m::min(1.0, t));
    for i in 0..3 {
        c[i] += (b[i] - c[i]) * u;
    }
}
#[derive(Clone, Debug)]
pub struct Curve {
    y0: f64,
    y1: f64,
    table: Vec<f64>,
}
impl Curve {
    pub fn new(k: &[[f64; 2]]) -> Self {
        let y0 = k[0][0];
        let y1 = k[k.len() - 1][0];
        let count = ((y1 - y0) / 0.00025).ceil() as usize;
        let mut table = vec![0.0; count + 1];
        for i in 0..=count {
            table[i] = spline(k, y0 + (y1 - y0) * i as f64 / count as f64);
        }
        Self { y0, y1, table }
    }
    pub fn at(&self, y: f64) -> f64 {
        let n = self.table.len() - 1;
        let u = (y - self.y0) / (self.y1 - self.y0) * n as f64;
        if u <= 0.0 {
            return self.table[0];
        }
        if u >= n as f64 {
            return self.table[n];
        }
        let i = u.floor() as usize;
        let t = u - i as f64;
        self.table[i] + (self.table[i + 1] - self.table[i]) * t
    }
}
pub fn spline(k: &[[f64; 2]], y: f64) -> f64 {
    let n = k.len();
    if y <= k[0][0] {
        return k[0][1];
    }
    if y >= k[n - 1][0] {
        return k[n - 1][1];
    }
    let mut i = 0;
    while i < n - 2 && y > k[i + 1][0] {
        i += 1;
    }
    let p0 = k[i.saturating_sub(1)];
    let p1 = k[i];
    let p2 = k[i + 1];
    let p3 = k[(i + 2).min(n - 1)];
    let t = (y - p1[0]) / (p2[0] - p1[0]);
    let h = p2[0] - p1[0];
    let m1 = (p2[1] - p0[1]) / (p2[0] - p0[0]) * h;
    let m2 = (p3[1] - p1[1]) / (p3[0] - p1[0]) * h;
    let t2 = t * t;
    let t3 = t2 * t;
    (2.0 * t3 - 3.0 * t2 + 1.0) * p1[1] + (t3 - 2.0 * t2 + t) * m1 + (-2.0 * t3 + 3.0 * t2) * p2[1] + (t3 - t2) * m2
}
#[derive(Clone, Copy, Debug)]
struct Masks {
    ly: f64,
    lz: f64,
    ax: f64,
    hair: f64,
    brow: f64,
    beard: f64,
    must: f64,
    front: f64,
}
struct Style {
    face: Value,
    h: [f64; 3],
    bald: bool,
    masks: RefCell<Option<([f64; 3], Masks)>>,
    color: RefCell<Option<([f64; 3], u32)>>,
}
impl Style {
    fn f(&self, k: &str) -> f64 {
        n(&self.face, k)
    }
    fn masks(&self, x: f64, y: f64, z: f64) -> Masks {
        if let Some((p, m)) = *self.masks.borrow() {
            if p == [x, y, z] {
                return m;
            }
        }
        let v = self.masks0(x, y, z);
        *self.masks.borrow_mut() = Some(([x, y, z], v));
        v
    }
    fn masks0(&self, x: f64, y: f64, z: f64) -> Masks {
        let lx = x - self.h[0];
        let ly = y - self.h[1];
        let lz = z - self.h[2];
        let ax = lx.abs();
        let front = step(-0.035, -0.06, lz);
        let receding = self.face["cut"] == "receding";
        let hairline = if receding { 0.18 } else { 0.172 };
        let temple = if receding { 0.024 } else { 0.007 };
        let hl = hairline + temple * step(0.012, 0.04, ax) * front;
        let top_hair = step(hl - 0.004, hl + 0.006, ly) * front + (1.0 - front) * step(0.17, 0.182, ly);
        let side_low = 0.098 - 0.06 * step(-0.0, 0.07, lz);
        let ear = g2(ax - 0.075, 0.012) * g2(ly - 0.094, 0.035) * g2(lz - 0.015, 0.03);
        let sides = step(side_low - 0.004, side_low + 0.006, ly)
            * (1.0 - front * step(-0.06, -0.075, lz))
            * (1.0 - ear)
            * step(0.045, 0.06, ax + 0.2 * m::max(0.0, lz));
        let sideburn = step(0.083, 0.09, ly)
            * step(-0.022, -0.016, lz)
            * step(0.002, -0.004, lz)
            * step(0.055, 0.062, ax)
            * step(0.13, 0.125, ly);
        let hair = if self.bald { 0.0 } else { m::max(top_hair, 0.62 * m::max(sides, sideburn)) };
        let by = 0.1188 - 0.0012 * (self.f("brow") - 1.0)
            + 0.0026 * m::sin(std::f64::consts::PI * 0.8 * m::min(1.0, m::max(0.0, (ax - 0.011) / 0.043)));
        let bw = 0.0034 - 0.0016 * step(0.02, 0.054, ax);
        let brow = step(0.0085, 0.013, ax)
            * step(0.058, 0.05, ax)
            * step(bw, bw * 0.45, (ly - by).abs())
            * step(-0.055, -0.07, lz);
        let cheek_line = 0.072 - 0.022 * step(0.055, 0.02, ax) * front;
        let beard_a = step(cheek_line + 0.004, cheek_line - 0.006, ly)
            * step(-0.045, -0.02, ly)
            * step(0.03, 0.0, lz)
            * step(0.0, 0.012, ax + 0.012);
        let upper = step(0.0545, 0.05, ly) * step(0.034, 0.039, ly) * step(0.03, 0.022, ax) * front;
        let lips_zone = g2(ax / 1.6, 0.017) * g2(ly - 0.0305, 0.0075) * front;
        let beard = m::max(beard_a, upper) * (1.0 - lips_zone);
        let mt = 0.0525 - 0.011 * m::pow(ax / 0.03, 2.0);
        let mb = 0.0365 - 0.004 * m::pow(ax / 0.03, 2.0);
        let must = if self.f("moustache") != 0.0 {
            step(mt + 0.0015, mt - 0.0015, ly) * step(mb - 0.001, mb + 0.0015, ly) * step(0.032, 0.027, ax) * front
        } else {
            0.0
        };
        Masks { ly, lz, ax, hair, brow, beard, must, front }
    }
    fn skin(&self, x: f64, y: f64, z: f64) -> u32 {
        if let Some((p, c)) = *self.color.borrow() {
            if p == [x, y, z] {
                return c;
            }
        }
        let m = self.masks(x, y, z);
        let mut c = lin_of(SKIN0);
        let warm = 0.8 * g2(m.ax - 0.042, 0.016) * g2(m.ly - 0.07, 0.016) * m.front
            + 0.7 * g2(m.ax, 0.012) * g2(m.ly - 0.062, 0.014) * step(-0.09, -0.11, m.lz)
            + 0.6 * g2(m.ax - 0.077, 0.01) * g2(m.ly - 0.09, 0.03);
        lerp_hex(&mut c, 0xc4806a, 0.32 * m::min(1.0, warm));
        let orbit = g2(m.ax - 0.0324, 0.016) * g2(m.ly - 0.098 + 0.002, 0.011) * m.front;
        lerp_hex(&mut c, 0x8e6754, (0.09 + 0.1 * self.f("age")) * orbit);
        lerp_hex(&mut c, 0x7a6658, 0.24 * m.beard * self.f("beard"));
        if !self.bald {
            lerp_hex(
                &mut c,
                self.f("hair") as u32,
                m::max(m::max(0.94 * m.hair * if m.ly > 0.17 { 1.0 } else { 0.85 }, 0.88 * m.brow), 0.8 * m.must),
            );
        }
        if self.f("age") > 0.5 && !self.bald {
            lerp_hex(&mut c, 0x9a958c, 0.45 * m.hair * step(0.12, 0.05, m.ly) * (1.0 - m.front * 0.5));
        }
        let c = hex_of_lin(c);
        *self.color.borrow_mut() = Some(([x, y, z], c));
        c
    }
    fn hair(&self, x: f64, y: f64, z: f64) -> f64 {
        let m = self.masks(x, y, z);
        m::min(
            1.0,
            m::max(
                m::max(m::max(if self.bald { 0.0 } else { m.hair }, m.brow), m.must),
                0.42 * m.beard * self.f("beard"),
            ),
        )
    }
    fn rough(&self, x: f64, y: f64, z: f64) -> f64 {
        let m = self.masks(x, y, z);
        let tz = m::max(
            g2(m.ax, 0.03) * step(0.12, 0.16, m.ly) * step(0.19, 0.17, m.ly),
            g2(m.ax, 0.011) * g2(m.ly - 0.075, 0.03),
        ) * m.front;
        0.56 - 0.12 * tz + 0.3 * m::max(m::max(m.hair, m.brow), m.must)
    }
}
pub fn head_sdf(fi: usize, low: bool, no_hair: bool) -> SdfKit {
    let f = data()["FACES"][fi % 5].clone();
    let mut sk = SdfKit::new();
    let c = chains();
    let h = at("head", [0.0; 3]);
    let p = |x, y, z| [h[0] + x, h[1] + y, h[2] + z];
    let age = n(&f, "age");
    let style =
        Rc::new(Style { face: f.clone(), h, bald: no_hair, masks: RefCell::new(None), color: RefCell::new(None) });
    let mut skin = material("skin");
    let st = style.clone();
    skin.col = Scalar::Function(Rc::new(move |x, y, z| st.skin(x, y, z) as f64));
    let st = style.clone();
    skin.fold = Scalar::Function(Rc::new(move |x, y, z| st.hair(x, y, z)));
    let st = style.clone();
    skin.rough = Scalar::Function(Rc::new(move |x, y, z| st.rough(x, y, z)));
    let k = |kk| opt(kk, skin.clone(), "head".into());
    let skull = n(&f, "skull");
    let jaw = n(&f, "jaw");
    sk.ellip(p(0.0, 0.126, 0.0065), [0.0755 * skull, 0.093 * skull, 0.0985 * skull], None, k(0.01));
    let w = Curve::new(&[
        [-0.024, 0.014],
        [-0.014, 0.028],
        [0.0, 0.0405 * n(&f, "chin")],
        [0.018, 0.0548 * jaw],
        [0.036, 0.0605 + 0.002 * (jaw - 1.0)],
        [0.06, 0.066 - 0.002 * n(&f, "hollow")],
        [0.085, 0.0695],
        [0.104, 0.066],
        [0.125, 0.0595],
        [0.15, 0.06],
        [0.175, 0.058],
        [0.2, 0.05],
    ]);
    let cz = n(&f, "chinP");
    let d = Curve::new(&[
        [-0.024, 0.06],
        [-0.016, 0.079],
        [-0.006, 0.0895 * cz],
        [0.002, 0.0935 * cz],
        [0.013, 0.0915],
        [0.024, 0.093],
        [0.04, 0.0935],
        [0.053, 0.0945],
        [0.068, 0.0905],
        [0.088, 0.0865],
        [0.104, 0.0885],
        [0.118, 0.0935 + 0.001 * (n(&f, "brow") - 1.0)],
        [0.135, 0.093],
        [0.16, 0.089],
        [0.185, 0.078],
        [0.2, 0.066],
    ]);
    let px = Curve::new(&[
        [-0.02, 2.4],
        [0.0, 2.6],
        [0.02, 2.8],
        [0.04, 2.9],
        [0.07, 3.0],
        [0.098, 3.2],
        [0.115, 3.0],
        [0.15, 2.5],
        [0.2, 2.2],
    ]);
    let zb = Curve::new(&[[-0.02, 0.03], [0.02, 0.045], [0.2, 0.045]]);
    let hollow_amp = 0.0035 * n(&f, "hollow") + 0.0015 * age;
    sk.field(
        Rc::new(move |x, y, z| {
            let lx = x - h[0];
            let ly = y - h[1];
            let lz = z - h[2];
            let w = w.at(ly);
            let zz = lz - 0.02;
            let dd = if zz < 0.0 { d.at(ly) + 0.02 } else { zb.at(ly) };
            let p = px.at(ly);
            let ax = lx.abs() / w;
            let az = zz.abs() / dd;
            let rho = m::pow(m::pow(ax, p) + m::pow(az, p), 1.0 / p);
            let mut distance = (rho - 1.0) * m::min(w, dd) * 0.85;
            distance += hollow_amp
                * m::exp(
                    -(m::pow((lx.abs() - 0.047) / 0.012, 2.0)
                        + m::pow((ly - 0.05) / 0.016, 2.0)
                        + m::pow((lz + 0.05) / 0.02, 2.0)),
                );
            let yb = -0.0185 + 0.036 * step(-0.075, -0.004, lz) + 0.006 * m::pow(lx.abs() / 0.05, 2.0);
            distance = smax(distance, yb - ly, 0.007);
            distance = smax(distance, ly - 0.205, 0.02);
            distance
        }),
        [h[0] - 0.08, h[1] - 0.03, h[2] - 0.105, h[0] + 0.08, h[1] + 0.21, h[2] + 0.07],
        k(0.012),
    );
    for sd in [-1.0, 1.0] {
        sk.ellip(
            p(sd * 0.0485, 0.0815, -0.065),
            [0.0115 * n(&f, "cheek"), 0.0078, 0.0105],
            Some(&[0.0, sd * 0.62, 0.0]),
            k(0.014),
        );
        sk.ellip(p(sd * 0.0515 * jaw, 0.0215, -0.005), [0.0085, 0.013, 0.013], None, k(0.012));
        if age > 0.5 {
            sk.ellip(p(sd * 0.036, 0.012, -0.068), [0.011, 0.009, 0.0095], None, k(0.012));
        }
        if age > 0.3 {
            sk.ellip(
                p(sd * 0.033, 0.058, -0.08),
                [0.0125 * age, 0.0145 * age, 0.0095 * age],
                Some(&[0.0, sd * 0.4, 0.0]),
                k(0.012),
            );
        }
    }
    sk.ellip(p(0.0, 0.034, -0.071), [0.031 * n(&f, "mouthW"), 0.025, 0.0235], None, k(0.014));
    sk.ellip(p(0.0, 0.0005, -0.0868), [0.019 * n(&f, "chin"), 0.0118, 0.0105 * n(&f, "chinP")], None, k(0.012));
    let ew = n(&f, "eyeW");
    for sd in [-1.0, 1.0] {
        sk.ellip(p(sd * 0.0322, 0.0985, -0.0905), [0.0178 * ew, 0.0128, 0.0115], None, sub(0.0065));
        sk.capsule(
            p(sd * 0.014, 0.1168, -0.0922),
            p(sd * 0.05, 0.1155, -0.0775),
            0.0056 * (0.85 + 0.15 * n(&f, "brow")),
            0.0042,
            k(0.012),
        );
        sk.ellip(p(sd * 0.0324, 0.098, -0.0738), [0.0152, 0.0132, 0.0132], None, k(0.004));
    }
    if !low {
        for sd in [-1.0, 1.0] {
            let cx = h[0] + sd * 0.0324;
            let cy = h[1] + 0.098;
            let czz = h[2] - 0.0738;
            let hw = 0.0139 * ew;
            let xc = -0.0008;
            let up_h = 0.0047 * n(&f, "lidH") - 0.0006 * age;
            let lo_h = 0.0052 * n(&f, "lidH");
            sk.field(
                Rc::new(move |x, y, z| {
                    let vx = (x - cx) * sd;
                    let vy = y - cy;
                    let vz = z - czz;
                    let u = (vx - xc) / hw;
                    let sh = m::max(0.0, 1.0 - u * u);
                    let tilt = 0.0011 * u;
                    let up = up_h * m::pow(sh, 0.5) + tilt - 0.0007 * m::max(0.0, u);
                    let lo = -lo_h * m::pow(sh, 0.75) + tilt;
                    m::max(
                        m::max(m::max(m::max(vy - up, lo - vy), (u.abs() - 1.0) * hw), vz - 0.002),
                        m::hypot3(vx, vy, vz) - 0.0185,
                    )
                }),
                [cx - 0.02, cy - 0.02, czz - 0.02, cx + 0.02, cy + 0.02, czz + 0.02],
                sub(0.0018),
            );
            sk.capsule(
                p(sd * 0.019, 0.098 + 0.0072, -0.0862),
                p(sd * 0.0335, 0.098 + 0.0088 - 0.0015 * age, -0.0868),
                0.0007,
                0.0007,
                sub(0.0028 + 0.0015 * age),
            );
            sk.capsule(
                p(sd * 0.0335, 0.098 + 0.0088 - 0.0015 * age, -0.0868),
                p(sd * 0.045, 0.098 + 0.0055 - 0.002 * age, -0.079),
                0.0007,
                0.0007,
                sub(0.0028 + 0.0015 * age),
            );
        }
    }
    let nl = n(&f, "nose");
    let nw = n(&f, "noseW") / 0.0175;
    let np = n(&f, "noseP");
    let tip_y = 0.0625 - 0.004 * (nl - 1.0);
    let tip_z = -0.1125 - 0.007 * (np - 1.0);
    sk.capsule(p(0.0, 0.104, -0.0905), p(0.0, tip_y + 0.005, tip_z - 0.0015), 0.0056, 0.0062, k(0.006));
    for sd in [-1.0, 1.0] {
        sk.capsule(
            p(sd * 0.0052, 0.098, -0.0885),
            p(sd * 0.0102 * nw, tip_y + 0.0015, -0.1025 - 0.004 * (np - 1.0)),
            0.0044,
            0.0066 * nw.sqrt(),
            k(0.008),
        );
    }
    sk.ellip(p(0.0, tip_y, tip_z), [0.0088 * (0.6 + 0.4 * nw), 0.0083, 0.0086], None, k(0.005));
    for sd in [-1.0, 1.0] {
        sk.ellip(
            p(sd * (n(&f, "noseW") - 0.0058 * nw), 0.0573 - 0.003 * (nl - 1.0), -0.1003 - 0.003 * (np - 1.0)),
            [0.0058 * nw, 0.0058, 0.0078],
            Some(&[0.0, sd * 0.42, 0.0]),
            k(0.0028),
        );
    }
    sk.capsule(p(0.0, tip_y - 0.0062, tip_z + 0.0015), p(0.0, 0.0535, -0.1015), 0.0034, 0.0031, k(0.003));
    if !low {
        for sd in [-1.0, 1.0] {
            sk.ellip(
                p(sd * 0.0062 * nw, 0.0566 - 0.002 * (nl - 1.0), -0.1036 - 0.002 * (np - 1.0)),
                [0.0032 * nw, 0.0016, 0.0046],
                Some(&[0.5, sd * 0.35, 0.0]),
                sub(0.0014),
            );
        }
    }
    let lip = n(&f, "lip");
    let mw = n(&f, "mouthW");
    let ul = n(&f, "upLip");
    let mut lm = material("lip");
    lm.col = Scalar::Number(0x8f5d4d as f64);
    lm.rough = 0.42.into();
    let lip_m = opt(0.0034, lm, "head".into());
    let sto = 0.031 - 0.003 * (ul - 1.0);
    sk.ellip(
        p(0.0, 0.0445, -0.091 - 0.001 * (lip - 1.0)),
        [0.0215 * mw, 0.0105 * ul, 0.0108],
        Some(&[0.12, 0.0, 0.0]),
        k(0.008),
    );
    if !low {
        sk.capsule(
            p(0.0, 0.0505, -0.1032),
            p(0.0, sto + 0.0095 * lip, -0.1055 - 0.001 * (lip - 1.0)),
            0.0011,
            0.0013,
            sub(0.0035),
        );
    }
    sk.ellip(
        p(0.0, sto + 0.0038 * lip, -0.0978),
        [0.0258 * mw, 0.0045 * lip, 0.0074 + 0.0018 * (lip - 1.0)],
        Some(&[0.3, 0.0, 0.0]),
        lip_m.clone(),
    );
    sk.ellip(
        p(0.0, sto - 0.0048 * lip, -0.0958),
        [0.0235 * mw, 0.0056 * lip, 0.0079 + 0.0018 * (lip - 1.0)],
        Some(&[-0.32, 0.0, 0.0]),
        lip_m,
    );
    if !low {
        let mut pts = vec![];
        for i in 0..=8 {
            let t = -1.0 + i as f64 / 4.0;
            pts.push(p(t * 0.0272 * mw, sto - 0.0006 * t * t, -0.1022 - 0.001 * (lip - 1.0) + 0.0125 * t * t));
        }
        for i in 0..8 {
            sk.capsule(pts[i], pts[i + 1], 0.00075, 0.00075, sub(0.0022));
        }
        for sd in [-1.0, 1.0] {
            sk.ellip(p(sd * 0.0282 * mw, sto - 0.0004, -0.0892), [0.0016, 0.0019, 0.0016], None, sub(0.0035));
        }
        for sd in [-1.0, 1.0] {
            sk.capsule(
                p(sd * (n(&f, "noseW") + 0.0062), 0.058, -0.094),
                p(sd * 0.0335 * mw, 0.0255, -0.0845),
                0.0003 + 0.0012 * age,
                0.0002 + 0.0009 * age,
                sub(0.004 + 0.0035 * age),
            );
        }
        sk.capsule(p(-0.011, sto - 0.0175, -0.0952), p(0.011, sto - 0.0175, -0.0952), 0.0016, 0.0016, sub(0.006));
    }
    let e = n(&f, "ear");
    for sd in [-1.0, 1.0] {
        let ex = sd * 0.0745;
        let ey = 0.0935;
        let ez = 0.0175;
        let r = [0.26, sd * 0.62, 0.0];
        sk.ellip(p(ex, ey, ez), [0.0042, 0.0305 * e, 0.0172 * e], Some(&r), k(0.0045));
        sk.torus(
            p(ex + sd * 0.0012, ey + 0.002, ez + 0.0012),
            0.0158 * e,
            0.0029,
            Some(&[0.26, sd * 0.62, std::f64::consts::PI / 2.0]),
            k(0.0022),
            1.78,
            1.0,
        );
        sk.ellip(
            p(sd * 0.0738, 0.0665, 0.013),
            [0.0042, 0.0092 * e, 0.0078 * e],
            Some(&[0.2, sd * 0.3, 0.0]),
            k(0.004),
        );
        sk.ellip(p(sd * 0.0752, 0.0915, 0.0028), [0.0042, 0.0052, 0.0042], None, k(0.003));
        if !low {
            sk.ellip(p(sd * 0.0785, 0.0905, 0.0115), [0.0048, 0.0105 * e, 0.0078 * e], Some(&r), sub(0.0024));
            sk.capsule(p(sd * 0.0795, 0.113, 0.019), p(sd * 0.0805, 0.096, 0.0245), 0.0018, 0.0021, k(0.0025));
            sk.ellip(p(sd * 0.081, 0.112, 0.023), [0.0035, 0.009, 0.006], Some(&r), sub(0.002));
        }
    }
    let nk = opt(0.02, skin.clone(), c["neck"].clone());
    sk.capsule(p(0.0, -0.13, 0.016), p(0.0, 0.012, 0.024), 0.058, 0.051, nk.clone());
    sk.ellip(p(0.0, 0.035, 0.045), [0.05, 0.055, 0.04], None, nk.clone());
    for sd in [-1.0, 1.0] {
        sk.capsule(p(sd * 0.056, 0.066, 0.03), p(sd * 0.016, -0.1, -0.042), 0.0125, 0.0115, nk.clone());
    }
    sk.ellip(p(0.0, -0.042, -0.0455), [0.0078, 0.0115, 0.0068], None, Options { k: 0.014, ..nk });
    sk
}
/// Source headTop: use the shipped bank only while its source signature matches; otherwise rebuild the fine head.
pub fn head_top(face: usize, force_build: bool) -> crate::sdfmesh::Surface {
    use crate::{
        headcodec::{self, PackedSurface},
        sdfmesh::MeshOptions,
        sdfsimplify::simplify_surface,
    };
    use std::sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    };
    static BANK: OnceLock<Value> = OnceLock::new();
    static WARNED: AtomicBool = AtomicBool::new(false);
    let bank = BANK.get_or_init(|| serde_json::from_str(include_str!("headbank.data.json")).unwrap());
    if !force_build && bank["key"] == data()["headKey"] {
        if let Some(p) = bank["faces"].get(face) {
            let packed = PackedSurface {
                v: p["v"].as_u64().unwrap() as usize,
                t: p["t"].as_u64().unwrap() as usize,
                c: std::array::from_fn(|i| p["c"][i].as_f64().unwrap()),
                d: p["d"].as_str().unwrap().into(),
            };
            let bones =
                bank["bones"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect::<Vec<_>>();
            return headcodec::unpack_surface(&packed, &bones, 0.0026);
        }
    }
    if !force_build && !WARNED.swap(true, Ordering::Relaxed) {
        eprintln!("[look-faces] head bank is stale or missing: meshing faces at load (run node tools/facebake.mjs)");
    }
    let h = at("head", [0.0; 3]);
    let fine = head_sdf(face, false, false)
        .mesh(
            0.0026,
            &MeshOptions {
                band: Some(1.6),
                iters: 3,
                clip: Some([-1.0, h[1] - 0.095, -1.0, 1.0, 9.0, 1.0]),
                ..Default::default()
            },
        )
        .unwrap();
    simplify_surface(&fine, 7000, None)
}
