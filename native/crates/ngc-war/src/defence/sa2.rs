//! units/defence/sam_sa2.js, the battery's logic (`installSiteLogic`): the seized S-75 / SA-2 site on IRONHOLD and the
//! RUNAWAY's radar islands. Six SM-63 launchers in a star seated on the ground, their rails slewed onto the intercept
//! while the FAN SONG's lock builds, the round launched off the best-laid rail, the PR-11 loader driving its ring road
//! to reload an empty rail. The meshes are the renderer's; the nodes the logic reads (each launcher's root, turntable,
//! beam, round; the loader) are in the unit's transform tree, with the model's numbers (`SA2`).

use ngc_core::jsmath::{asin, atan2, cos, hypot2, min, sin};
use ngc_core::three::{Euler, Graph, ObjId, Quaternion, Vector3};

use super::brain::{DefUnit, Defence, DefenceEnv, Foe};
use crate::orders::ang_diff;

const D2R: f64 = std::f64::consts::PI / 180.0;
/// `SA2` (the model's numbers the logic uses).
pub const MSL_L: f64 = 10.6;
pub const BOOST_D: f64 = 0.65;
pub const BOOST_L: f64 = 2.75;
pub const INTER_L: f64 = 0.30;
pub const L_PIVOT_Y: f64 = 2.05;
pub const L_RAIL: f64 = 6.0;
pub const SITE_R: f64 = 30.0;
const AZR: f64 = 0.35;
const ELR: f64 = 0.22;
const RING: f64 = 14.5;
const RELOAD_FETCH: f64 = 14.0;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, ngc_core::jsmath::max(a, v))
}

/// A launcher's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LState {
    Ready,
    Aim,
    Fired,
    Empty,
    Load,
    Off,
}

/// An SM-63 launcher (`ud.launchers[k]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Launcher {
    pub root: ObjId,
    pub az: ObjId,
    pub el: ObjId,
    pub slot: ObjId,
    /// the round on the rail (its node under `slot`)
    pub msl: Option<ObjId>,
    pub az0: f64,
    pub state: LState,
    pub az_a: f64,
    pub el_a: f64,
    pub want: Option<(f64, f64)>,
    pub t: f64,
    pub slide: f64,
    pub ok: bool,
    /// `L.err` (undefined until the first frame: NaN)
    pub err: f64,
    pub lamp_visible: bool,
    pub msl_y: f64,
    pub msl_z: f64,
    pub z_f: f64,
}

/// The loader's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LdState {
    Park,
    Out,
    Back,
    Slide,
    Home,
}

/// The PR-11 (`ud.loader`).
#[derive(Clone, Debug, PartialEq)]
pub struct Loader {
    pub root: ObjId,
    pub state: LdState,
    pub t: f64,
    pub tgt: Option<usize>,
    pub home: Vector3,
    pub home_yaw: f64,
    pub pos: Vector3,
    pub yaw_a: f64,
    pub loaded: bool,
    pub path: Option<Vec<Vector3>>,
}

/// The battery's moving parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub launchers: Vec<Launcher>,
    pub loader: Loader,
    /// `H` set by `seatSite` (the ground, raw)
    pub seated: bool,
    /// the FAN SONG trailer's root (the yaw node's parent), the SPOON REST's radar angle
    pub fan_root: ObjId,
    pub dead: bool,
}

impl Site {
    /// The site's nodes under `root` (`buildSA2Site`): six launchers in a star, the loader at its park.
    pub fn build(g: &mut Graph, root: ObjId, fan_root: ObjId) -> Site {
        let pi = std::f64::consts::PI;
        let mut launchers = Vec::new();
        for k in 0..6 {
            let a = k as f64 * pi / 3.0 + pi / 6.0;
            let (x, z) = (sin(a) * SITE_R, cos(a) * SITE_R);
            let lr = g.create();
            g[lr].position = Vector3::new(x, 0.0, z);
            g[lr].set_rotation(Euler::xyz(0.0, a + pi, 0.0));
            g.add(root, lr);
            let az = g.create();
            g[az].position = Vector3::new(0.0, 0.5, 0.0);
            g.add(lr, az);
            let el = g.create();
            g[el].position = Vector3::new(0.0, L_PIVOT_Y - 0.5, 1.2);
            g.add(az, el);
            let msl_y = 0.33 + BOOST_D / 2.0 + 0.03;
            let msl_z = -(MSL_L / 2.0 - BOOST_L - INTER_L);
            let slot = g.create();
            g[slot].position = Vector3::new(0.0, msl_y, msl_z);
            g.add(el, slot);
            let m = g.create();
            g.add(slot, m);
            launchers.push(Launcher {
                root: lr,
                az,
                el,
                slot,
                msl: Some(m),
                az0: a + pi,
                state: LState::Ready,
                az_a: 0.0,
                el_a: 22.0 * D2R,
                want: None,
                t: 0.0,
                slide: 0.0,
                ok: true,
                err: f64::NAN,
                lamp_visible: false,
                msl_y,
                msl_z,
                z_f: -L_RAIL,
            });
        }
        let ld = g.create();
        g[ld].position = Vector3::new(6.0, 0.0, 13.0);
        g[ld].set_rotation(Euler::xyz(0.0, pi * 0.85, 0.0));
        g.add(root, ld);
        Site {
            launchers,
            loader: Loader {
                root: ld,
                state: LdState::Park,
                t: 0.0,
                tgt: None,
                home: Vector3::new(6.0, 0.0, 13.0),
                home_yaw: pi * 0.85,
                pos: Vector3::new(6.0, 0.0, 13.0),
                yaw_a: pi * 0.85,
                loaded: true,
                path: None,
            },
            seated: false,
            fan_root,
            dead: false,
        }
    }

    /// `ud.samReady()`: a rail laid on the intercept.
    pub fn ready(&self) -> bool {
        self.launchers.iter().any(|l| l.state == LState::Aim && l.err < 0.12)
    }
}

/// `groundAt(lx, lz)`: the ground under a point of the site (site frame), from the site root's height.
fn ground_at(u: &mut DefUnit, h: &dyn Fn(f64, f64) -> f64, lx: f64, lz: f64) -> f64 {
    if !u.site.as_ref().unwrap().seated {
        return 0.0;
    }
    let v = u.g.local_to_world(u.root, Vector3::new(lx, 0.0, lz));
    h(v.x, v.z) - u.g[u.root].position.y
}

/// `ud.seatSite(terrainH)`: each vehicle on the ground under it; a launcher over water or a cliff is not set up.
/// (The SPOON REST and the cabins are seated too: the renderer's; the FAN SONG trailer carries the radar's eye.)
pub fn seat_site(u: &mut DefUnit, h: &dyn Fn(f64, f64) -> f64) {
    u.site.as_mut().unwrap().seated = true;
    u.g.update_matrix_world(u.parent, true);
    let n = u.site.as_ref().unwrap().launchers.len();
    for k in 0..n {
        let lr = u.site.as_ref().unwrap().launchers[k].root;
        let p = u.g[lr].position;
        let y = ground_at(u, h, p.x, p.z);
        let wet = (y + u.g[u.root].position.y) < -0.2;
        let mut slope: f64 = 0.0;
        for (dx, dz) in [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)] {
            slope = ngc_core::jsmath::max(slope, (ground_at(u, h, p.x + dx, p.z + dz) - y).abs() / 3.0);
        }
        let ok = !wet && slope < 0.45;
        let l = &mut u.site.as_mut().unwrap().launchers[k];
        l.ok = ok;
        u.g[lr].position.y = y - 0.05;
        if !ok {
            l.state = LState::Off;
        }
    }
    let fr = u.site.as_ref().unwrap().fan_root;
    u.g[fr].position.y = ground_at(u, h, 0.0, 0.0) - 0.05;
    let lp = u.site.as_ref().unwrap().loader.pos;
    let y = ground_at(u, h, lp.x, lp.z);
    let s = u.site.as_mut().unwrap();
    s.loader.pos.y = y;
    let (ld, pos) = (s.loader.root, s.loader.pos);
    u.g[ld].position = pos;
}

/// `aimLocal(L, dir)`: a world direction as the launcher's local azimuth and elevation.
fn aim_local(g: &mut Graph, root: ObjId, dir: Vector3) -> (f64, f64) {
    let q: Quaternion = g.get_world_quaternion(root).invert();
    let w = dir.apply_quaternion(q);
    (atan2(-w.x, -w.z), asin(clamp(w.y, -1.0, 1.0)))
}

/// `ud.samLaunch(D, f, outPos, outDir)`: the round leaves the best-laid rail (within 0.2 rad), else none.
pub fn sam_launch(u: &mut DefUnit) -> Option<(Vector3, Vector3)> {
    let s = u.site.as_ref().unwrap();
    let mut best: Option<usize> = None;
    for (k, l) in s.launchers.iter().enumerate() {
        if l.state == LState::Aim && best.is_none_or(|b| l.err < s.launchers[b].err) {
            best = Some(k);
        }
    }
    let b = best?;
    if s.launchers[b].err > 0.2 {
        return None;
    }
    Some(fire_rail(u, b))
}

fn fire_rail(u: &mut DefUnit, b: usize) -> (Vector3, Vector3) {
    let l = &mut u.site.as_mut().unwrap().launchers[b];
    let m = l.msl.take().expect("a round on the rail");
    l.state = LState::Fired;
    l.t = 0.0;
    l.lamp_visible = false;
    let el = l.el;
    u.g.update_matrix_world(m, true);
    let p = u.g.get_world_position(m);
    let q = u.g.get_world_quaternion(el);
    let dir = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(q);
    u.g.remove_from_parent(m);
    (p, dir)
}

/// `lead(D, f, eyeW)`: where the next round should be aimed (a mean missile speed, lofted 8 degrees).
fn lead(u: &DefUnit, f: &Foe, eye: Vector3) -> Vector3 {
    let m = u.t.msl.unwrap();
    let d = ngc_core::jsmath::hypot3(f.p.x - eye.x, f.p.y - eye.y, f.p.z - eye.z);
    let tgo = d / ((m.speed + m.speed0) * 0.5);
    let o = Vector3::new(f.p.x + f.v.x * tgo - eye.x, f.p.y + f.v.y * tgo - eye.y, f.p.z + f.v.z * tgo - eye.z);
    let hz = crate::defence::cm::or1(hypot2(o.x, o.z));
    let el = atan2(o.y, hz) + 8.0 * D2R;
    Vector3::new(o.x / hz * cos(el), sin(el), o.z / hz * cos(el))
}

/// `ud.samAnimate(o, D, T, f, dt, t, env)`: the SPOON REST turns; the ready rails slew onto the intercept while the
/// lock builds; fired rails turn in to be reloaded; the loader runs.
pub fn sam_animate(def: &mut Defence, env: &mut dyn DefenceEnv, ui: usize, f: Option<&Foe>, dt: f64, t: f64) {
    let u = &mut def.units[ui];
    u.radar_ry += dt * 0.63;
    let tt = u.t;
    let m = tt.msl.unwrap();
    let locking = f.is_some() && u.los && u.lock_t > tt.lock * 0.35 && u.d < m.range * 1.1;
    let mut want_aim = if locking { m.salvo } else { 0.0 };
    let mut ld = Vector3::default();
    if locking {
        let eye = u.eye();
        ld = lead(u, f.unwrap(), eye);
    }
    let pi = std::f64::consts::PI;
    let n = u.site.as_ref().unwrap().launchers.len();
    for k in 0..n {
        if !u.site.as_ref().unwrap().launchers[k].ok {
            continue;
        }
        let root = u.site.as_ref().unwrap().launchers[k].root;
        let aim =
            if want_aim > 0.0 && matches!(u.site.as_ref().unwrap().launchers[k].state, LState::Ready | LState::Aim) {
                Some(aim_local(&mut u.g, root, ld))
            } else {
                None
            };
        let l = &mut u.site.as_mut().unwrap().launchers[k];
        l.t += dt;
        match l.state {
            LState::Ready | LState::Aim => {
                if want_aim > 0.0 {
                    l.state = LState::Aim;
                    want_aim -= 1.0;
                    let (az, el) = aim.unwrap();
                    l.want = Some((az, clamp(el, 10.0 * D2R, 60.0 * D2R)));
                    l.lamp_visible = (t * 3.0) % 1.0 < 0.5;
                } else {
                    l.state = LState::Ready;
                    l.want = Some((0.0, 22.0 * D2R));
                    l.lamp_visible = false;
                }
            }
            LState::Fired => {
                l.want = if l.t > 2.5 { Some((pi, 0.0)) } else { None };
                if l.t > 2.5 && l.el_a.abs() < 0.02 && ang_diff(l.az_a, pi).abs() < 0.02 {
                    l.state = LState::Empty;
                }
            }
            LState::Empty | LState::Load => l.want = Some((pi, 0.0)),
            LState::Off => {}
        }
        if let Some((waz, wel)) = l.want {
            let da = ang_diff(l.az_a, waz);
            let de = wel - l.el_a;
            l.az_a += clamp(da, -AZR * dt, AZR * dt);
            l.el_a += clamp(de, -ELR * dt, ELR * dt);
        }
        let (az, el, aza, ela) = (l.az, l.el, l.az_a, l.el_a);
        l.err = match l.want {
            Some((waz, wel)) if l.state == LState::Aim => {
                ang_diff(l.az_a, waz).abs() * cos(l.el_a) + (wel - l.el_a).abs()
            }
            _ => 9.0,
        };
        let e = u.g[az].rotation();
        u.g[az].set_rotation(Euler::new(e.x, aza, e.z, e.order));
        let e = u.g[el].rotation();
        u.g[el].set_rotation(Euler::new(ela, e.y, e.z, e.order));
    }
    let h = |x: f64, z: f64| env.terrain_h(x, z);
    loader_step(u, &h, dt);
}

fn ring(a0: f64, a1: f64) -> Vec<Vector3> {
    let d = ang_diff(a0, a1);
    let n = ngc_core::jsmath::max(1.0, (d.abs() / 0.35).ceil());
    let mut out = Vec::new();
    let mut i = 1.0;
    while i <= n {
        let a = a0 + d * i / n;
        out.push(Vector3::new(sin(a) * RING, 0.0, cos(a) * RING));
        i += 1.0;
    }
    out
}

/// `stageOf(L, out, k)`: k m inward of the launcher.
fn stage_of(u: &DefUnit, k: usize, dist: f64) -> Vector3 {
    let l = &u.site.as_ref().unwrap().launchers[k];
    let a = l.az0;
    let p = u.g[l.root].position;
    Vector3::new(p.x + sin(a) * dist, 0.0, p.z + cos(a) * dist)
}

/// One step of the loader's drive towards `to`: true once there and turned to `yaw_want`.
#[allow(clippy::too_many_arguments)]
fn drive(
    u: &mut DefUnit,
    h: &dyn Fn(f64, f64) -> f64,
    to: Vector3,
    yaw_want: f64,
    speed: f64,
    reverse: bool,
    dt: f64,
) -> bool {
    let pi = std::f64::consts::PI;
    let ld = &u.site.as_ref().unwrap().loader;
    let (dx, dz) = (to.x - ld.pos.x, to.z - ld.pos.z);
    let d = hypot2(dx, dz);
    let hd = atan2(-dx, -dz) + if reverse { pi } else { 0.0 };
    let yw = if d > 1.5 { hd } else { yaw_want };
    let ld = &mut u.site.as_mut().unwrap().loader;
    ld.yaw_a += clamp(ang_diff(ld.yaw_a, yw), -0.6 * dt, 0.6 * dt);
    let step = min(d, speed * dt);
    if d > 1e-3 {
        ld.pos.x += dx / d * step;
        ld.pos.z += dz / d * step;
    }
    let (px, pz) = (ld.pos.x, ld.pos.z);
    let y = ground_at(u, h, px, pz);
    let ld = &mut u.site.as_mut().unwrap().loader;
    ld.pos.y = y;
    let (root, pos, ya) = (ld.root, ld.pos, ld.yaw_a);
    u.g[root].position = pos;
    let e = u.g[root].rotation();
    u.g[root].set_rotation(Euler::new(e.x, ya, e.z, e.order));
    d < 0.3 && ang_diff(ya, yaw_want).abs() < 0.08
}

/// The PR-11: one at a time it drives to an empty rail, backs its round onto it, and goes back for the next. `h`: the
/// ground seatSite was given (the host's terrainH).
fn loader_step(u: &mut DefUnit, h: &dyn Fn(f64, f64) -> f64, dt: f64) {
    let pi = std::f64::consts::PI;
    u.site.as_mut().unwrap().loader.t += dt;
    let st = u.site.as_ref().unwrap().loader.state;
    match st {
        LdState::Park => {
            let s = u.site.as_mut().unwrap();
            if !s.loader.loaded {
                if s.loader.t > RELOAD_FETCH {
                    s.loader.loaded = true;
                }
                return;
            }
            let Some(k) = s.launchers.iter().position(|l| l.ok && l.state == LState::Empty) else { return };
            s.loader.tgt = Some(k);
            s.launchers[k].state = LState::Load;
            s.loader.state = LdState::Out;
            s.loader.t = 0.0;
            let lp = u.g[s.launchers[k].root].position;
            let p = s.loader.pos;
            s.loader.path = Some(ring(atan2(p.x, p.z), atan2(lp.x, lp.z)));
        }
        LdState::Out => {
            let k = u.site.as_ref().unwrap().loader.tgt.unwrap();
            let path = u.site.as_ref().unwrap().loader.path.clone().unwrap_or_default();
            if let Some(&w) = path.first() {
                let p = u.site.as_ref().unwrap().loader.pos;
                let yaw = atan2(-(w.x - p.x), -(w.z - p.z));
                let reached = drive(u, h, w, yaw, 3.2, false, dt);
                let p = u.site.as_ref().unwrap().loader.pos;
                if reached || hypot2(w.x - p.x, w.z - p.z) < 1.6 {
                    u.site.as_mut().unwrap().loader.path.as_mut().unwrap().remove(0);
                }
            } else {
                let s = stage_of(u, k, SITE_R - RING);
                let az0 = u.site.as_ref().unwrap().launchers[k].az0;
                if drive(u, h, s, az0 + pi, 2.0, false, dt) {
                    let ld = &mut u.site.as_mut().unwrap().loader;
                    ld.state = LdState::Back;
                    ld.t = 0.0;
                }
            }
        }
        LdState::Back => {
            let k = u.site.as_ref().unwrap().loader.tgt.unwrap();
            let l = &u.site.as_ref().unwrap().launchers[k];
            let (z_f, az0) = (l.z_f, l.az0);
            let s = stage_of(u, k, -z_f - 1.2 + 0.6 + 5.6);
            if drive(u, h, s, az0 + pi, 1.2, true, dt) {
                // the round moves from the trailer's cradle to the rail
                let slot = u.site.as_ref().unwrap().launchers[k].slot;
                let m = u.g.create();
                u.g.add(slot, m);
                let site = u.site.as_mut().unwrap();
                site.loader.state = LdState::Slide;
                site.loader.t = 0.0;
                site.launchers[k].slide = 0.0;
                site.loader.loaded = false;
                site.launchers[k].msl = Some(m);
            }
        }
        LdState::Slide => {
            let site = u.site.as_mut().unwrap();
            let k = site.loader.tgt.unwrap();
            let sl = min(1.0, site.loader.t / 5.0);
            site.launchers[k].slide = sl;
            let m = site.launchers[k].msl.unwrap();
            u.g[m].position = Vector3::new(0.0, -(1.0 - sl) * 0.85, -(1.0 - sl) * 8.5);
            if sl >= 1.0 {
                let site = u.site.as_mut().unwrap();
                site.launchers[k].state = LState::Ready;
                site.loader.state = LdState::Home;
                site.loader.t = 0.0;
                site.loader.path = None;
            }
        }
        LdState::Home => {
            let ld = &mut u.site.as_mut().unwrap().loader;
            if ld.path.is_none() {
                ld.path = Some(ring(atan2(ld.pos.x, ld.pos.z), atan2(ld.home.x, ld.home.z)));
            }
            let path = ld.path.clone().unwrap();
            let (home, home_yaw) = (ld.home, ld.home_yaw);
            if let Some(&w) = path.first() {
                let p = ld.pos;
                let yaw = atan2(-(w.x - p.x), -(w.z - p.z));
                let reached = drive(u, h, w, yaw, 3.2, false, dt);
                let p = u.site.as_ref().unwrap().loader.pos;
                if reached || hypot2(w.x - p.x, w.z - p.z) < 1.6 {
                    u.site.as_mut().unwrap().loader.path.as_mut().unwrap().remove(0);
                }
            } else if drive(u, h, home, home_yaw, 2.0, false, dt) {
                let ld = &mut u.site.as_mut().unwrap().loader;
                ld.state = LdState::Park;
                ld.t = 0.0;
                ld.path = None;
            }
        }
    }
}

/// `ud.setState('destroyed' | 'intact')`: a knocked-out battery stays as a wreck (antennas down).
pub fn set_state(u: &mut DefUnit, dead: bool) {
    let (yaw, pitch) = (u.yaw_node, u.pitch_node);
    let e = u.g[pitch].rotation();
    u.g[pitch].set_rotation(Euler::new(if dead { -0.5 } else { 0.15 }, e.y, e.z, e.order));
    let e = u.g[yaw].rotation();
    u.g[yaw].set_rotation(Euler::new(e.x, e.y, if dead { 0.12 } else { 0.0 }, e.order));
    let s = u.site.as_mut().unwrap();
    s.dead = dead;
    let ls: Vec<(ObjId, ObjId)> = s.launchers.iter().map(|l| (l.el, l.az)).collect();
    for l in &mut s.launchers {
        l.lamp_visible = false;
    }
    if dead {
        for (el, az) in ls {
            let e = u.g[el].rotation();
            u.g[el].set_rotation(Euler::new(-0.05, e.y, e.z, e.order));
            let e = u.g[az].rotation();
            u.g[az].set_rotation(Euler::new(e.x, e.y, 0.08, e.order));
        }
    }
}
