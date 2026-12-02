//! Rigid body for the AI rotorcraft (CH-46, MV-22, RW-3): port of `game/js/units/air/rotary/rb.js`. 6-DOF in body
//! axes, gear / skid contacts on the ground and on moving decks. The JS works on `[x, y, z]` arrays with its own
//! quaternion helpers (an older three.js formula for the rotation, a 4-argument `Math.hypot` to normalise); they are
//! ported as they are, not replaced by `ngc_core::three`, because their expressions differ from three r170's.
//!
//! Frames as hueyfm.js: the world three.js style, the quaternion maps three body axes to the world, dynamics in FRD.
//! The closure state (gear slip anchors, `wasDown`, the previous load sum) is kept in [`Body`].

use crate::{max, min};
use ngc_core::jsmath as m;

pub type V3 = [f64; 3];
pub type Q4 = [f64; 4];

/// rb.js `clamp`: `v < a ? a : v > b ? b : v`.
#[inline]
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
#[inline]
pub fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
#[inline]
pub fn wrap(a: f64) -> f64 {
    m::atan2(m::sin(a), m::cos(a))
}
/// three body -> FRD
#[inline]
pub fn to_f(v: V3) -> V3 {
    [-v[2], v[0], -v[1]]
}
/// FRD -> three body
#[inline]
pub fn from_f(f: V3) -> V3 {
    [f[1], -f[2], -f[0]]
}
#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn len(a: V3) -> f64 {
    m::hypot3(a[0], a[1], a[2])
}
/// `Math.hypot(a, b, c, d)` as V8 computes it: `ngc_core::jsmath::hypot4` since the integration of this crate.
pub use ngc_core::jsmath::hypot4;
fn qrot4(qx: f64, qy: f64, qz: f64, qw: f64, v: V3) -> V3 {
    let (x, y, z) = (v[0], v[1], v[2]);
    let ix = qw * x + qy * z - qz * y;
    let iy = qw * y + qz * x - qx * z;
    let iz = qw * z + qx * y - qy * x;
    let iw = -qx * x - qy * y - qz * z;
    [
        ix * qw + iw * -qx + iy * -qz - iz * -qy,
        iy * qw + iw * -qy + iz * -qx - ix * -qz,
        iz * qw + iw * -qz + ix * -qy - iy * -qx,
    ]
}
/// `qrot(q, v)`: q v q*.
#[inline]
pub fn qrot(q: Q4, v: V3) -> V3 {
    qrot4(q[0], q[1], q[2], q[3], v)
}
/// `qinv(q, v)`: q* v q.
#[inline]
pub fn qinv(q: Q4, v: V3) -> V3 {
    qrot4(-q[0], -q[1], -q[2], q[3], v)
}
pub fn qmul(a: Q4, b: Q4) -> Q4 {
    let (ax, ay, az, aw, bx, by, bz, bw) = (a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]);
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}
pub fn qnorm(q: Q4) -> Q4 {
    let n = hypot4(q[0], q[1], q[2], q[3]);
    let n = if crate::truthy(n) { n } else { 1.0 };
    [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
}
/// `qFromYPR(yaw, pitch, roll)`: three.js Euler 'YXZ' with x = pitch, z = -roll.
pub fn q_from_ypr(yaw: f64, pitch: f64, roll: f64) -> Q4 {
    let c1 = m::cos(yaw / 2.0);
    let s1 = m::sin(yaw / 2.0);
    let c2 = m::cos(pitch / 2.0);
    let s2 = m::sin(pitch / 2.0);
    let c3 = m::cos(-roll / 2.0);
    let s3 = m::sin(-roll / 2.0);
    [s2 * c1 * c3 + c2 * s1 * s3, c2 * s1 * c3 - s2 * c1 * s3, c2 * c1 * s3 - s2 * s1 * c3, c2 * c1 * c3 + s2 * s1 * s3]
}
/// `attitude(q)`: yaw like three's rotation.y (0 = nose to -z, + = left), pitch + nose up, roll + right wing down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Att {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}
pub fn attitude(q: Q4) -> Att {
    let f = qrot(q, [0.0, 0.0, -1.0]);
    let r = qrot(q, [1.0, 0.0, 0.0]);
    let yaw = m::atan2(-f[0], -f[2]);
    let pitch = m::asin(clamp(f[1], -1.0, 1.0));
    let hl = m::hypot2(f[0], f[2]);
    let hl = if crate::truthy(hl) { hl } else { 1.0 };
    let rx = -f[2] / hl;
    let rz = f[0] / hl;
    Att { yaw, pitch, roll: m::atan2(-r[1], r[0] * rx + r[2] * rz) }
}

/// A gear / skid contact: position (FRD from the CG), spring, damper, friction along / across (`muS ?? mu`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gear {
    pub at: V3,
    pub k: f64,
    pub c: f64,
    pub mu: f64,
    pub mu_s: Option<f64>,
}
/// A deck's surface velocity (`env.surfVel`): `{ vx, vz, w, cx, cz }` (rb.js ignores vy).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surf {
    pub vx: f64,
    pub vz: f64,
    pub w: f64,
    pub cx: f64,
    pub cz: f64,
}
/// The ground the body stands on (`env`).
pub struct Ground<'a> {
    pub ground_y: &'a dyn Fn(f64, f64) -> f64,
    pub water: Option<&'a dyn Fn(f64, f64) -> bool>,
    pub surf_vel: Option<&'a dyn Fn(f64, f64) -> Option<Surf>>,
}
/// A touchdown (`B.touch`): sink rate and ground speed of the first contact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub vy: f64,
    pub hs: f64,
}

/// `createBody(P)`: P's mass is passed to `integrate`, its inertia and gear live here.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub i: V3,
    pub gear: Vec<Gear>,
    pub pos: V3,
    pub vel: V3,
    pub q: Q4,
    /// FRD body rates (p, q, r)
    pub w: V3,
    /// FRD force / moment accumulators (cleared by integrate)
    pub f: V3,
    pub m: V3,
    pub contacts: f64,
    pub load: f64,
    pub landed: bool,
    pub agl: f64,
    pub touch: Option<Touch>,
    pub wet: bool,
    pub gear_down: bool,
    pub max_sink: f64,
    pub obstructed: bool,
    // the JS closure's own state
    pub slip: Vec<[f64; 2]>,
    pub was_down: bool,
    pub nsum_prev: f64,
}

impl Body {
    pub fn new(i: V3, gear: Vec<Gear>) -> Body {
        let n = gear.len();
        Body {
            i,
            gear,
            pos: [0.0; 3],
            vel: [0.0; 3],
            q: [0.0, 0.0, 0.0, 1.0],
            w: [0.0; 3],
            f: [0.0; 3],
            m: [0.0; 3],
            contacts: 0.0,
            load: 0.0,
            landed: false,
            agl: 0.0,
            touch: None,
            wet: false,
            gear_down: true,
            max_sink: 0.0,
            obstructed: false,
            slip: vec![[0.0; 2]; n],
            was_down: true,
            nsum_prev: 0.0,
        }
    }
    fn surf_vel(env: &Ground, x: f64, z: f64) -> V3 {
        match env.surf_vel.and_then(|f| f(x, z)) {
            Some(sv) => [sv.vx + sv.w * (z - sv.cz), 0.0, sv.vz - sv.w * (x - sv.cx)],
            None => [0.0; 3],
        }
    }
    /// `reset(pos, yaw, onGround, env)`: on the ground (with an env) it stands on the gear at the highest ground below it.
    pub fn reset(&mut self, pos: V3, yaw: f64, on_ground: bool, env: Option<&Ground>) {
        self.pos = pos;
        self.vel = [0.0; 3];
        self.w = [0.0; 3];
        self.q = q_from_ypr(yaw, 0.0, 0.0);
        self.landed = on_ground;
        self.touch = None;
        self.obstructed = false;
        self.slip.fill([0.0, 0.0]);
        self.was_down = on_ground;
        if on_ground && let Some(env) = env {
            let mut g = -1e9;
            let mut low = 0.0;
            for i in 0..self.gear.len() {
                let at = self.gear[i].at;
                let p = self.world_point(at);
                g = max(g, (env.ground_y)(p[0], p[2]));
                low = max(low, at[2]);
            }
            self.pos[1] = g + low - 0.02;
            self.vel = Self::surf_vel(env, self.pos[0], self.pos[2]);
            self.vel[1] = 0.0;
        }
    }
    pub fn world_point(&self, fr: V3) -> V3 {
        let o = qrot(self.q, from_f(fr));
        [o[0] + self.pos[0], o[1] + self.pos[1], o[2] + self.pos[2]]
    }
    pub fn world_dir(&self, fr: V3) -> V3 {
        qrot(self.q, from_f(fr))
    }
    /// FRD velocity
    pub fn body_vel(&self) -> V3 {
        to_f(qinv(self.q, self.vel))
    }
    pub fn to_body(&self, vw: V3) -> V3 {
        to_f(qinv(self.q, vw))
    }
    /// `integrate(h, env, g)`: F, M (FRD) from the caller + gravity + gear, one substep (the JS default g is 9.81).
    pub fn integrate(&mut self, h: f64, env: &Ground, mass: f64, g: f64) {
        let [ixx, iyy, izz] = self.i;
        let mut fw = [0.0; 3];
        let mut tw = [0.0; 3];
        self.obstructed = false;
        if self.gear_down {
            self.gear_forces(h, env, mass, &mut fw, &mut tw);
        } else {
            self.contacts = 0.0;
        }
        let mut f = qrot(self.q, from_f(self.f));
        f[0] += fw[0];
        f[1] += fw[1] - mass * g;
        f[2] += fw[2];
        for i in 0..3 {
            self.vel[i] += f[i] * h / mass;
            self.pos[i] += self.vel[i] * h;
        }
        let r = to_f(qinv(self.q, tw));
        self.m[0] += r[0];
        self.m[1] += r[1];
        self.m[2] += r[2];
        let (p, q, r) = (self.w[0], self.w[1], self.w[2]);
        self.w[0] += (self.m[0] + (iyy - izz) * q * r) / ixx * h;
        self.w[1] += (self.m[1] + (izz - ixx) * p * r) / iyy * h;
        self.w[2] += (self.m[2] + (ixx - iyy) * p * q) / izz * h;
        let t = from_f(self.w);
        let ang = len(t) * h;
        if ang > 1e-12 {
            let s = m::sin(ang / 2.0) / (len(t) * h) * h;
            let dq = [t[0] * s, t[1] * s, t[2] * s, m::cos(ang / 2.0)];
            self.q = qnorm(qmul(self.q, dq));
        }
        self.f = [0.0; 3];
        self.m = [0.0; 3];
    }
    fn eff_mass(&self, r: V3, d: V3, mass: f64) -> f64 {
        let eb = to_f(qinv(self.q, cross(r, d)));
        let [ixx, iyy, izz] = self.i;
        1.0 / (1.0 / mass + eb[0] * eb[0] / ixx + eb[1] * eb[1] / iyy + eb[2] * eb[2] / izz)
    }
    fn gear_forces(&mut self, h: f64, env: &Ground, mass: f64, fw: &mut V3, tw: &mut V3) {
        let ow = qrot(self.q, from_f(self.w));
        let (mut n, mut nsum, mut first, mut fvy, mut fhs, mut gmin) = (0.0, 0.0, false, 0.0, 0.0, 1e9);
        self.wet = false;
        let mut fwd = qrot(self.q, [0.0, 0.0, -1.0]);
        fwd[1] = 0.0;
        {
            let l = m::hypot2(fwd[0], fwd[2]);
            let l = if crate::truthy(l) { l } else { 1.0 };
            fwd[0] /= l;
            fwd[2] /= l;
        }
        let lat = [-fwd[2], 0.0, fwd[0]];
        let ng = self.gear.len() as f64;
        for i in 0..self.gear.len() {
            let g = self.gear[i];
            let r = qrot(self.q, from_f(g.at));
            let p = [r[0] + self.pos[0], r[1] + self.pos[1], r[2] + self.pos[2]];
            let gy = (env.ground_y)(p[0], p[2]);
            let pen = gy - p[1];
            if -pen < gmin {
                gmin = -pen;
            }
            if pen <= 0.0 {
                self.slip[i] = [0.0, 0.0];
                continue;
            }
            if pen > 2.0 {
                self.obstructed = true;
            }
            if env.water.is_some_and(|w| w(p[0], p[2])) {
                self.wet = true;
            }
            let mut w = cross(ow, r);
            let sv = Self::surf_vel(env, p[0], p[2]);
            w[0] += self.vel[0] - sv[0];
            w[1] += self.vel[1];
            w[2] += self.vel[2] - sv[2];
            if !first {
                first = true;
                fvy = w[1];
                fhs = m::hypot2(w[0], w[2]);
            }
            let mut nf = g.k * min(pen, 0.3) - g.c * w[1] * (if w[1] < 0.0 { 1.0 } else { 0.3 })
                + (if pen > 0.3 { 40.0 * g.k * (pen - 0.3) } else { 0.0 });
            nf = clamp(nf, 0.0, mass * 9.81 * 8.0 / ng);
            n += 1.0;
            nsum += nf;
            let vl = dot(w, fwd);
            let vs = dot(w, lat);
            let share = nf / max(max(nf, self.nsum_prev), 1.0) * 0.5 / h;
            self.slip[i][0] += vl * h;
            self.slip[i][1] += vs * h;
            let fl = -(vl + self.slip[i][0] * 6.0) * self.eff_mass(r, fwd, mass) * share;
            let fs = -(vs + self.slip[i][1] * 6.0) * self.eff_mass(r, lat, mass) * share;
            let ml = g.mu * nf;
            let ms = g.mu_s.unwrap_or(g.mu) * nf;
            if fl.abs() > ml {
                self.slip[i][0] = 0.0;
            }
            if fs.abs() > ms {
                self.slip[i][1] = 0.0;
            }
            let fll = clamp(fl, -ml, ml);
            let fss = clamp(fs, -ms, ms);
            let f = [fwd[0] * fll + lat[0] * fss, nf, fwd[2] * fll + lat[2] * fss];
            fw[0] += f[0];
            fw[1] += f[1];
            fw[2] += f[2];
            let c = cross(r, f);
            tw[0] += c[0];
            tw[1] += c[1];
            tw[2] += c[2];
        }
        self.agl = max(0.0, gmin);
        self.contacts = n;
        self.nsum_prev = nsum;
        self.load = nsum;
        if crate::truthy(n) && !self.was_down && first {
            self.touch = Some(Touch { vy: fvy, hs: fhs });
            if -fvy > self.max_sink {
                self.max_sink = -fvy;
            }
        }
        self.was_down = n > 0.0;
        let sv = Self::surf_vel(env, self.pos[0], self.pos[2]);
        self.landed = n >= 2.0
            && nsum > 0.15 * mass * 9.81
            && m::hypot3(self.vel[0] - sv[0], self.vel[1], self.vel[2] - sv[2]) < 2.0;
    }
}
