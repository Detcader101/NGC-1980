//! game/js/units/infantry/ballistics.js. Scalar f64 expressions in original order; f32 LUT storage is explicit.
use ngc_core::{jsmath as m, rng::Mulberry32};
use std::sync::LazyLock;
const PI: f64 = std::f64::consts::PI;
pub const G0: f64 = 9.80665;
pub const KGM2_PER_LBIN2: f64 = 703.0696;
pub const MOA: f64 = PI / (180.0 * 60.0);
pub const MIL: f64 = 1.0 / 1000.0;
#[derive(Clone, Debug)]
pub struct Blast {
    pub r: f64,
    pub r_max: f64,
    pub armour: f64,
}
#[derive(Clone, Debug)]
pub struct Round {
    pub key: String,
    pub name: String,
    pub cal: f64,
    pub mass: f64,
    pub cart: f64,
    pub mv: f64,
    pub mv_sd: f64,
    pub model: String,
    pub bc: Option<f64>,
    pub cd: Option<f64>,
    pub pen: Option<f64>,
    pub dmg: Option<f64>,
    pub max_range: Option<f64>,
    pub tracer: Option<f64>,
    pub arm: Option<[f64; 2]>,
    pub blast: Option<Blast>,
    pub explosive: bool,
    pub area: f64,
    pub bc_si: f64,
    pub k_cd: f64,
    pub k_g: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub res: f64,
    pub ricochet: f64,
    pub keep: f64,
}
include!("ballistics_data.rs");
pub static ROUNDS: LazyLock<Vec<Round>> = LazyLock::new(|| {
    let mut rounds = round_constants();
    for r in &mut rounds {
        r.area = PI * r.cal * r.cal / 4.0;
        r.bc_si = if r.model == "CD" { 0.0 } else { r.bc.unwrap() * KGM2_PER_LBIN2 };
        r.k_cd = if r.model == "CD" { r.cd.unwrap() * r.area / (2.0 * r.mass) } else { 0.0 };
        r.k_g = if r.model == "CD" { 0.0 } else { PI / (8.0 * r.bc_si) };
    }
    rounds
});
pub static MATERIALS: LazyLock<Vec<(String, Material)>> = LazyLock::new(material_constants);
pub fn round(key: &str) -> &'static Round {
    ROUNDS.iter().find(|r| r.key == key).expect("known round")
}
pub fn material(key: &str) -> Material {
    MATERIALS.iter().find(|(k, _)| k == key).unwrap_or_else(|| MATERIALS.iter().find(|(k, _)| k == "soil").unwrap()).1
}
fn build_lut(table: &[[f64; 2]]) -> Vec<f32> {
    let mut out = vec![0.0; 1001];
    let mut j = 0;
    for (i, value) in out.iter_mut().enumerate() {
        let mach = i as f64 * 0.005;
        while j < table.len() - 2 && table[j + 1][0] < mach {
            j += 1;
        }
        let [m0, c0] = table[j];
        let [m1, c1] = table[j + 1];
        *value = (c0 + (c1 - c0) * m::min(1.0, m::max(0.0, (mach - m0) / (m1 - m0)))) as f32;
    }
    out
}
static G1: LazyLock<Vec<f32>> = LazyLock::new(|| build_lut(G1T));
static G7: LazyLock<Vec<f32>> = LazyLock::new(|| build_lut(G7T));
pub fn cd_std(model: &str, mach: f64) -> f64 {
    let l = match model {
        "G1" => &*G1,
        "G7" => &*G7,
        _ => panic!("unknown drag model"),
    };
    let f = m::min(1001.0 - 1.001, m::max(0.0, mach / 0.005));
    let i = m::to_int32(f) as usize;
    let a = f - i as f64;
    l[i] as f64 + (l[i + 1] as f64 - l[i] as f64) * a
}
pub fn air_density(t: f64, p_hpa: f64, rh: f64) -> f64 {
    let tk = t + 273.15;
    let es = 6.1078 * m::pow(10.0, 7.5 * t / (t + 237.3));
    let pv = rh * es * 100.0;
    let pd = p_hpa * 100.0 - pv;
    pd / (287.058 * tk) + pv / (461.495 * tk)
}
pub fn speed_of_sound(t: f64) -> f64 {
    331.3 * (1.0 + t / 273.15).sqrt()
}
#[derive(Clone, Debug)]
pub struct Atmosphere {
    pub t: f64,
    pub p: f64,
    pub rh: f64,
    pub rho: f64,
    pub c: f64,
    pub wind: [f64; 3],
    pub g: f64,
}
pub fn atmosphere(t: f64, p: f64, rh: f64, alt: f64, wind: [f64; 3], g: f64) -> Atmosphere {
    let ta = t - 0.0065 * alt;
    let pa = p * m::pow(1.0 - 0.0065 * alt / (t + 273.15), 5.2559);
    Atmosphere { t: ta, p: pa, rh, rho: air_density(ta, pa, rh), c: speed_of_sound(ta), wind, g }
}
pub fn std_atmos() -> Atmosphere {
    atmosphere(15.0, 1013.25, 0.0, 0.0, [0.0; 3], G0)
}
#[derive(Clone, Copy, Debug, Default)]
pub struct ProjectileOptions {
    pub owner: Option<u64>,
    pub side: u32,
    pub id: u64,
    pub max_t: Option<f64>,
    pub arm_dist: Option<f64>,
}
#[derive(Clone, Debug)]
pub struct Projectile {
    pub round: Round,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub px: f64,
    pub py: f64,
    pub pz: f64,
    pub ox: f64,
    pub oy: f64,
    pub oz: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub v: f64,
    pub t: f64,
    pub dist: f64,
    pub alive: bool,
    pub armed: bool,
    pub pens: u32,
    pub rics: u32,
    pub owner: Option<u64>,
    pub side: u32,
    pub tracer: bool,
    pub id: u64,
    pub max_t: f64,
    pub arm_dist: f64,
}
pub fn create_projectile(r: &Round, p: [f64; 3], d: [f64; 3], v: Option<f64>, o: ProjectileOptions) -> Projectile {
    let n = m::hypot3(d[0], d[1], d[2]);
    let n = if n != 0.0 && !n.is_nan() { n } else { 1.0 };
    let sp = v.unwrap_or(r.mv);
    Projectile {
        round: r.clone(),
        x: p[0],
        y: p[1],
        z: p[2],
        px: p[0],
        py: p[1],
        pz: p[2],
        ox: p[0],
        oy: p[1],
        oz: p[2],
        vx: d[0] / n * sp,
        vy: d[1] / n * sp,
        vz: d[2] / n * sp,
        v: sp,
        t: 0.0,
        dist: 0.0,
        alive: true,
        armed: r.arm.is_none(),
        pens: 0,
        rics: 0,
        owner: o.owner,
        side: o.side,
        tracer: r.tracer.is_some_and(|v| v != 0.0),
        id: o.id,
        max_t: o.max_t.unwrap_or(30.0),
        arm_dist: r.arm.map(|arm| o.arm_dist.unwrap_or((arm[0] + arm[1]) / 2.0)).unwrap_or(0.0),
    }
}
fn accel(r: &Round, vx: f64, vy: f64, vz: f64, at: &Atmosphere) -> [f64; 3] {
    let rx = vx - at.wind[0];
    let ry = vy - at.wind[1];
    let rz = vz - at.wind[2];
    let v = m::hypot3(rx, ry, rz);
    let k = if r.model == "CD" { r.k_cd * at.rho * v } else { r.k_g * at.rho * v * cd_std(&r.model, v / at.c) };
    [-k * rx, -k * ry - at.g, -k * rz]
}
pub fn step_projectile(p: &mut Projectile, dt: f64, at: &Atmosphere, max_h: f64) {
    p.px = p.x;
    p.py = p.y;
    p.pz = p.z;
    let n = m::max(1.0, (dt / max_h).ceil());
    let h = dt / n;
    let r = &p.round;
    for _ in 0..n as usize {
        let a1 = accel(r, p.vx, p.vy, p.vz, at);
        let ex = p.vx + a1[0] * h;
        let ey = p.vy + a1[1] * h;
        let ez = p.vz + a1[2] * h;
        let a2 = accel(r, ex, ey, ez, at);
        let nx = p.vx + 0.5 * (a1[0] + a2[0]) * h;
        let ny = p.vy + 0.5 * (a1[1] + a2[1]) * h;
        let nz = p.vz + 0.5 * (a1[2] + a2[2]) * h;
        let sx = 0.5 * (p.vx + nx) * h;
        let sy = 0.5 * (p.vy + ny) * h;
        let sz = 0.5 * (p.vz + nz) * h;
        p.x += sx;
        p.y += sy;
        p.z += sz;
        p.vx = nx;
        p.vy = ny;
        p.vz = nz;
        p.dist += m::hypot3(sx, sy, sz);
    }
    p.t += dt;
    p.v = m::hypot3(p.vx, p.vy, p.vz);
    if !p.armed && r.arm.is_some() && p.dist >= p.arm_dist {
        p.armed = true;
    }
    if p.t > p.max_t {
        p.alive = false;
    }
}
pub fn energy(r: &Round, v: f64) -> f64 {
    0.5 * r.mass * v * v
}
#[derive(Clone, Debug)]
pub struct TrajectoryOptions {
    pub angle: f64,
    pub sight_height: f64,
    pub mv: Option<f64>,
    pub atmos: Atmosphere,
    pub x_max: f64,
    pub every: f64,
    pub cross_wind: f64,
    pub los_angle: f64,
    pub h: f64,
}
impl Default for TrajectoryOptions {
    fn default() -> Self {
        Self {
            angle: 0.0,
            sight_height: 0.0,
            mv: None,
            atmos: std_atmos(),
            x_max: 1000.0,
            every: 25.0,
            cross_wind: 0.0,
            los_angle: 0.0,
            h: 1.0 / 2000.0,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub v: f64,
    pub energy: f64,
    pub t: f64,
    pub drift: f64,
}
pub fn trajectory(r: &Round, o: &TrajectoryOptions) -> Vec<Sample> {
    let mut at = o.atmos.clone();
    at.wind = [0.0, 0.0, o.cross_wind];
    let mut p = create_projectile(
        r,
        [0.0, -o.sight_height, 0.0],
        [m::cos(o.angle), m::sin(o.angle), 0.0],
        o.mv,
        ProjectileOptions::default(),
    );
    let cl = m::cos(o.los_angle);
    let sl = m::sin(o.los_angle);
    let mut out = Vec::new();
    let mut next = 0.0;
    let gx = -at.g * sl;
    let gy = -at.g * cl;
    let mut at0 = at.clone();
    at0.g = 0.0;
    while p.t < 60.0 {
        if p.x >= next - 1e-9 {
            out.push(Sample { x: next, y: p.y, v: p.v, energy: energy(r, p.v), t: p.t, drift: p.z });
            next += o.every;
            if next > o.x_max + 1e-9 {
                break;
            }
        }
        let mut a1 = accel(r, p.vx, p.vy, p.vz, &at0);
        a1[0] += gx;
        a1[1] += gy;
        let ex = p.vx + a1[0] * o.h;
        let ey = p.vy + a1[1] * o.h;
        let ez = p.vz + a1[2] * o.h;
        let mut a2 = accel(r, ex, ey, ez, &at0);
        a2[0] += gx;
        a2[1] += gy;
        let nx = p.vx + 0.5 * (a1[0] + a2[0]) * o.h;
        let ny = p.vy + 0.5 * (a1[1] + a2[1]) * o.h;
        let nz = p.vz + 0.5 * (a1[2] + a2[2]) * o.h;
        let x0 = p.x;
        let y0 = p.y;
        let z0 = p.z;
        p.x += 0.5 * (p.vx + nx) * o.h;
        p.y += 0.5 * (p.vy + ny) * o.h;
        p.z += 0.5 * (p.vz + nz) * o.h;
        p.vx = nx;
        p.vy = ny;
        p.vz = nz;
        p.t += o.h;
        p.v = m::hypot3(nx, ny, nz);
        if p.x >= next && x0 < next {
            let f = (next - x0) / (p.x - x0);
            out.push(Sample {
                x: next,
                y: y0 + (p.y - y0) * f,
                v: p.v,
                energy: energy(r, p.v),
                t: p.t - o.h * (1.0 - f),
                drift: z0 + (p.z - z0) * f,
            });
            next += o.every;
            if next > o.x_max + 1e-9 {
                break;
            }
        }
        if p.y < -5000.0 || p.vx <= 0.0 {
            break;
        }
    }
    out
}
fn height_at(r: &Round, angle: f64, x: f64, o: &TrajectoryOptions) -> f64 {
    let mut o = o.clone();
    o.angle = angle;
    o.x_max = x;
    o.every = x;
    let tr = trajectory(r, &o);
    if tr.len() > 1 { tr.last().unwrap().y } else { -1e9 }
}
pub fn zero_angle(r: &Round, range: f64, o: &TrajectoryOptions) -> f64 {
    let mut a0 = 0.0;
    let mut a1 = 0.02;
    let mut f0 = height_at(r, a0, range, o);
    let mut f1 = height_at(r, a1, range, o);
    for _ in 0..40 {
        if f1.abs() <= 1e-5 || f1.is_nan() {
            break;
        }
        let a2 = a1 - f1 * (a1 - a0) / (f1 - f0);
        a0 = a1;
        f0 = f1;
        a1 = m::max(-0.2, m::min(0.7, a2));
        f1 = height_at(r, a1, range, o);
    }
    a1
}
#[derive(Clone, Debug)]
pub struct RangeOptions {
    pub mv: Option<f64>,
    pub atmos: Atmosphere,
    pub h: f64,
}
impl Default for RangeOptions {
    fn default() -> Self {
        Self { mv: None, atmos: std_atmos(), h: 1.0 / 1000.0 }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct RangeInfo {
    pub t: f64,
    pub v: f64,
    pub apex: f64,
    pub angle_impact: f64,
}
pub fn ground_range(r: &Round, a: f64, o: &RangeOptions) -> (f64, Option<RangeInfo>) {
    let mut p = create_projectile(r, [0.0; 3], [m::cos(a), m::sin(a), 0.0], o.mv, ProjectileOptions::default());
    p.max_t = 1e9;
    let mut apex = 0.0;
    while p.t < 200.0 {
        let px = p.x;
        let py = p.y;
        step_projectile(&mut p, o.h, &o.atmos, o.h);
        apex = m::max(apex, p.y);
        if p.y < 0.0 && p.vy < 0.0 {
            let f = py / (py - p.y);
            let x = px + (p.x - px) * f;
            return (
                x,
                Some(RangeInfo { t: p.t - o.h * (1.0 - f), v: p.v, apex, angle_impact: m::atan2(-p.vy, p.vx) }),
            );
        }
    }
    (p.x, None)
}
pub fn elevation_for(r: &Round, range: f64, o: &RangeOptions) -> Option<f64> {
    let mut lo = 0.0005;
    let mut hi = PI / 4.0;
    if ground_range(r, hi, o).0 < range {
        return None;
    }
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if ground_range(r, mid, o).0 < range {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}
pub fn max_range(r: &Round, o: &RangeOptions) -> (f64, f64) {
    let mut a = 0.2;
    let mut b = 1.1;
    let g = (5.0f64.sqrt() - 1.0) / 2.0;
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let mut fc = ground_range(r, c, o).0;
    let mut fd = ground_range(r, d, o).0;
    for _ in 0..30 {
        if fc > fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = ground_range(r, c, o).0;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = ground_range(r, d, o).0;
        }
    }
    (m::max(fc, fd), (a + b) / 2.0)
}
pub fn power(r: &Round, v: f64) -> f64 {
    r.pen.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(0.0) * m::max(0.0, v / r.mv)
}
pub fn penetration(r: &Round, v: f64, material: Material) -> f64 {
    power(r, v) * 100.0 / material.res
}
#[derive(Clone, Debug)]
pub struct Impact {
    pub result: &'static str,
    pub v0: f64,
    pub v1: f64,
    pub grazing: f64,
}
pub fn impact(
    p: &mut Projectile,
    n: [f64; 3],
    material: Material,
    thickness: f64,
    rng: &mut impl FnMut() -> f64,
) -> Impact {
    let r = &p.round;
    let v0 = if p.v != 0.0 && !p.v.is_nan() { p.v } else { m::hypot3(p.vx, p.vy, p.vz) };
    let ux = p.vx / v0;
    let uy = p.vy / v0;
    let uz = p.vz / v0;
    let cos_i = -(ux * n[0] + uy * n[1] + uz * n[2]);
    let grazing = 90.0 - m::acos(m::max(-1.0, m::min(1.0, cos_i))) * 180.0 / PI;
    let mut out = Impact { result: "stop", v0, v1: 0.0, grazing };
    if r.explosive {
        p.alive = false;
        out.result = if p.armed { "detonate" } else { "dud" };
        return out;
    }
    if material.ricochet > 0.0 && grazing < material.ricochet * 1.5 {
        let pr = if grazing < material.ricochet {
            0.85 - 0.5 * grazing / material.ricochet
        } else {
            0.35 * (1.5 - grazing / material.ricochet) / 0.5
        };
        if rng() < pr {
            let d = 2.0 * (ux * n[0] + uy * n[1] + uz * n[2]);
            let mut rx = ux - d * n[0];
            let mut ry = uy - d * n[1];
            let mut rz = uz - d * n[2];
            let dn = (rx * n[0] + ry * n[1] + rz * n[2]) * 0.5;
            rx -= n[0] * dn;
            ry -= n[1] * dn;
            rz -= n[2] * dn;
            rx += (rng() - 0.5) * 0.12;
            ry += (rng() - 0.5) * 0.06;
            rz += (rng() - 0.5) * 0.12;
            let rn = m::hypot3(rx, ry, rz);
            let v1 = v0 * material.keep * (0.8 + 0.2 * rng());
            p.vx = rx / rn * v1;
            p.vy = ry / rn * v1;
            p.vz = rz / rn * v1;
            p.v = v1;
            p.rics += 1;
            out.result = "ricochet";
            out.v1 = v1;
            return out;
        }
    }
    let t_eff = thickness / m::max(0.2, cos_i);
    let t_max = penetration(r, v0, material);
    if t_max > t_eff {
        let v1 = v0 * (1.0 - t_eff / t_max);
        let s = 0.04 + 0.1 * (t_eff / t_max);
        let rx = ux + (rng() - 0.5) * s;
        let ry = uy + (rng() - 0.5) * s;
        let rz = uz + (rng() - 0.5) * s;
        let rn = m::hypot3(rx, ry, rz);
        p.vx = rx / rn * v1;
        p.vy = ry / rn * v1;
        p.vz = rz / rn * v1;
        p.v = v1;
        p.pens += 1;
        out.result = "pen";
        out.v1 = v1;
        return out;
    }
    p.alive = false;
    out
}
pub fn rng_seeded(seed: u32) -> Mulberry32 {
    Mulberry32::new(seed)
}
pub fn gauss(rng: &mut impl FnMut() -> f64) -> f64 {
    let mut u = 0.0;
    while u == 0.0 {
        u = rng();
    }
    (-2.0 * m::log(u)).sqrt() * m::cos(2.0 * PI * rng())
}

#[derive(Clone, Debug)]
pub struct ArmourHit {
    pub material: String,
    pub thickness: f64,
    pub stopped: Option<bool>,
}
#[derive(Clone, Debug, Default)]
pub struct HitExtra {
    pub kind: Option<String>,
    pub armour: Vec<ArmourHit>,
    pub stopped: bool,
}
#[derive(Clone, Debug)]
pub struct HitInfo {
    pub kind: String,
    pub round: String,
    pub name: String,
    pub calibre: f64,
    pub velocity: f64,
    pub dmg: f64,
    pub dir: [f64; 3],
    pub point: [f64; 3],
    pub range: f64,
    pub part: String,
    pub armour: Vec<ArmourHit>,
    pub stopped: bool,
    pub tracer: bool,
    pub owner_id: Option<u64>,
    pub side: u32,
    pub time: f64,
}
pub fn make_hit_info(p: &Projectile, part: &str, point: [f64; 3], extra: HitExtra) -> HitInfo {
    let r = &p.round;
    let v = p.v;
    HitInfo {
        kind: extra.kind.filter(|s| !s.is_empty()).unwrap_or_else(|| "bullet".into()),
        round: r.key.clone(),
        name: r.name.clone(),
        calibre: r.cal,
        velocity: v,
        dmg: r.dmg.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(1.0) * m::min(1.1, v / r.mv),
        dir: [p.vx / v, p.vy / v, p.vz / v],
        point,
        range: p.dist,
        part: part.into(),
        armour: extra.armour,
        stopped: extra.stopped,
        tracer: r.tracer.is_some_and(|t| t != 0.0),
        owner_id: p.owner,
        side: p.side,
        time: p.t,
    }
}
#[derive(Clone, Debug)]
pub struct ExplosionInfo {
    pub kind: &'static str,
    pub round: String,
    pub name: String,
    pub point: [f64; 3],
    pub dud: bool,
    pub radius: f64,
    pub radius_max: f64,
    pub armour_damage: f64,
    pub owner_id: Option<u64>,
    pub side: u32,
}
pub fn explosion_info(p: &Projectile, point: [f64; 3]) -> ExplosionInfo {
    let r = &p.round;
    let b = r.blast.clone().unwrap_or(Blast { r: 0.0, r_max: 0.0, armour: 0.0 });
    ExplosionInfo {
        kind: "explosion",
        round: r.key.clone(),
        name: r.name.clone(),
        point,
        dud: !p.armed,
        radius: if p.armed { b.r } else { 0.0 },
        radius_max: if p.armed { b.r_max } else { 0.0 },
        armour_damage: if p.armed { b.armour } else { 0.0 },
        owner_id: p.owner,
        side: p.side,
    }
}
