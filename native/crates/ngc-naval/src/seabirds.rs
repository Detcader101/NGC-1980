//! `game/js/units/naval/seabirds.js`: the seabirds over the sea (yellow-legged gulls, common terns, northern gannets).
//! They come in from out of sight to where the sea gives food away (a bait ball at the top, pilchard dimpling it, dead
//! fish after a blast, a boat's discards, a wake), circle it, feed (the gannet's plunge, the tern's hover and dip, the
//! gull's pick and sit), ride the swell when they sit, flush off the water from a low aircraft or a boat, and leave
//! when the food is gone. A point mass that banks to turn and flaps to climb. `B.write` (packing the instances for the
//! renderer) is the renderer's.

use crate::seamotion::Lcg;
use ngc_core::jsmath::{self, atan, atan2, cos, exp, hypot2, hypot3, min, sin, tan};

const TAU: f64 = std::f64::consts::PI * 2.0;
const G: f64 = 9.81;
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
#[inline]
fn or1(v: f64) -> f64 {
    if v == 0.0 || v.is_nan() { 1.0 } else { v }
}
#[inline]
fn or0(v: Option<f64>) -> f64 {
    match v {
        Some(x) if !x.is_nan() => x,
        _ => 0.0,
    }
}

/// A row of `BIRD_SPECIES`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BirdSpecies {
    pub key: &'static str,
    pub name: &'static str,
    pub span: f64,
    pub len: f64,
    pub cruise: f64,
    pub flap_hz: f64,
    pub orbit: [f64; 2],
    /// 'pick' | 'hover' | 'plunge'
    pub feed: &'static str,
    pub sits: bool,
}
pub const BIRD_SPECIES: [BirdSpecies; 3] = [
    BirdSpecies {
        key: "gull",
        name: "YELLOW-LEGGED GULL",
        span: 1.4,
        len: 0.6,
        cruise: 10.0,
        flap_hz: 3.0,
        orbit: [8.0, 16.0],
        feed: "pick",
        sits: true,
    },
    BirdSpecies {
        key: "tern",
        name: "COMMON TERN",
        span: 0.8,
        len: 0.36,
        cruise: 9.0,
        flap_hz: 3.4,
        orbit: [5.0, 10.0],
        feed: "hover",
        sits: false,
    },
    BirdSpecies {
        key: "gannet",
        name: "NORTHERN GANNET",
        span: 1.75,
        len: 0.95,
        cruise: 14.0,
        flap_hz: 3.6,
        orbit: [14.0, 28.0],
        feed: "plunge",
        sits: true,
    },
];
/// `BIRDS`: the most birds, the spawn distance band, where they are dropped, the fade-in.
pub const MAX: usize = 64;
pub const SPAWN_D: [f64; 2] = [170.0, 230.0];
pub const GONE_D: f64 = 330.0;
pub const FADE: f64 = 1.2;

/// A bird's state (`BIRD_STATE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BirdState {
    Fly,
    Plunge,
    Under,
    Sit,
    Takeoff,
    Hover,
    Dive,
    Pick,
    Leave,
}
pub const BIRD_STATE: [&str; 9] = ["fly", "plunge", "under", "sit", "takeoff", "hover", "dive", "pick", "leave"];
impl BirdState {
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn from_index(i: usize) -> BirdState {
        [
            BirdState::Fly,
            BirdState::Plunge,
            BirdState::Under,
            BirdState::Sit,
            BirdState::Takeoff,
            BirdState::Hover,
            BirdState::Dive,
            BirdState::Pick,
            BirdState::Leave,
        ][i]
    }
}

/// A bird.
#[derive(Clone, Debug, PartialEq)]
pub struct Bird {
    pub sp: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub st: BirdState,
    pub t: f64,
    /// the focus it came for (`f.id`)
    pub f: f64,
    pub fx: f64,
    pub fz: f64,
    pub ph: f64,
    pub amp: f64,
    pub fold: f64,
    pub roll: f64,
    pub fade: f64,
    pub orbit: f64,
    pub dir: f64,
    pub alt: f64,
    pub u: f64,
    pub next: f64,
    pub sit_y: f64,
    pub flush_t: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub ex: f64,
    pub ez: f64,
    pub tx: f64,
    pub tz: f64,
    pub hy: f64,
    pub dep: f64,
    pub sit_t: f64,
}

/// Where the food is (`foci[i]`): 'ball' (k 0..1), 'top', 'dead' (k), 'boat', 'wake' (moving: vx, vz), its size `r`.
#[derive(Clone, Debug, PartialEq)]
pub struct Focus {
    pub id: f64,
    pub kind: String,
    pub x: f64,
    pub z: f64,
    pub k: f64,
    pub r: Option<f64>,
    pub vx: Option<f64>,
    pub vz: Option<f64>,
}
/// Something that flushes birds (a low aircraft, a boat coming): where, and how far it frightens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BirdThreat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
}
/// An event out (sealife.js draws it): 'plunge', 'surface', 'patter', 'dip'.
#[derive(Clone, Debug, PartialEq)]
pub struct BirdEvent {
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub s: f64,
    pub sp: usize,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BirdStats {
    pub spawned: u32,
    pub plunges: u32,
    pub dips: u32,
    pub flushed: u32,
    pub left: u32,
}
/// The live sea's elevation and slope at a point (`surf(x, z, out)`).
pub type Surf<'a> = &'a dyn Fn(f64, f64) -> (f64, f64, f64);

/// `createSeaBirds({ seed, surf })`'s state.
#[derive(Clone, Debug, PartialEq)]
pub struct SeaBirds {
    pub birds: Vec<Bird>,
    pub t: f64,
    pub events: Vec<BirdEvent>,
    pub light: f64,
    pub sea: f64,
    pub max: usize,
    pub stats: BirdStats,
    /// `B.spawnT` (undefined until the first update)
    pub spawn_t: Option<f64>,
    pub r: Lcg,
}

impl SeaBirds {
    pub fn new(seed: f64) -> SeaBirds {
        SeaBirds {
            birds: Vec::new(),
            t: 0.0,
            events: Vec::new(),
            light: 1.0,
            sea: 0.5,
            max: MAX,
            stats: BirdStats::default(),
            spawn_t: None,
            r: Lcg::new(seed),
        }
    }
    fn event(&mut self, kind: &'static str, x: f64, y: f64, z: f64, s: f64, sp: usize) {
        if self.events.len() >= 64 {
            return;
        }
        self.events.push(BirdEvent { kind, x, y, z, s, sp });
    }
    /// `wants(f)`: how many gulls, terns, gannets a focus draws (`None`: none at night or of no kind).
    pub fn wants(&self, f: &Focus) -> Option<[f64; 3]> {
        if self.light < 0.25 {
            return None; // (they roost at night)
        }
        let storm = if self.sea > 0.8 { 0.4 } else { 1.0 };
        let r = jsmath::round;
        match f.kind.as_str() {
            "ball" => {
                let n = r((4.0 + 14.0 * f.k) * storm);
                Some([r(n * 0.35), r(n * 0.3), n - r(n * 0.35) - r(n * 0.3)])
            }
            "top" => Some([r(2.0 * storm), r(3.0 * storm), 0.0]),
            "dead" => Some([r((3.0 + 8.0 * min(1.0, f.k)) * storm), 0.0, 0.0]),
            "boat" => Some([r(6.0 * storm), 0.0, 0.0]),
            "wake" => Some([r(3.0 * storm), 0.0, 0.0]),
            _ => None,
        }
    }
    fn spawn(&mut self, spi: usize, f: &Focus, cam: (f64, f64)) {
        if self.birds.len() >= self.max {
            return;
        }
        let sp = BIRD_SPECIES[spi];
        let r = &mut self.r;
        // from out of sight: 170-230 m from the focus, on the far side from the camera (or off to one side)
        let ax = f.x - cam.0;
        let az = f.z - cam.1;
        let al = or1(hypot2(ax, az));
        let side = (r.draw() - 0.5) * 2.2;
        let ux = ax / al * cos(side) - az / al * sin(side);
        let uz = az / al * cos(side) + ax / al * sin(side);
        let d = SPAWN_D[0] + r.draw() * (SPAWN_D[1] - SPAWN_D[0]);
        let (mut x, mut z) = (f.x + ux * d, f.z + uz * d);
        if hypot2(x - cam.0, z - cam.1) < 150.0 {
            x = f.x - ux * d;
            z = f.z - uz * d;
        }
        let y = 18.0 + r.draw() * 22.0;
        let hx = f.x - x;
        let hz = f.z - z;
        let hl = or1(hypot2(hx, hz));
        let ph = r.draw() * TAU;
        let orbit = sp.orbit[0] + r.draw() * (sp.orbit[1] - sp.orbit[0]);
        let dir = if r.draw() < 0.5 { 1.0 } else { -1.0 };
        let u = r.draw();
        let next = 3.0 + r.draw() * 8.0;
        let alt = if spi == 2 {
            15.0 + r.draw() * 15.0
        } else if spi == 1 {
            5.0 + r.draw() * 5.0
        } else {
            7.0 + r.draw() * 9.0
        };
        self.birds.push(Bird {
            sp: spi,
            x,
            y,
            z,
            vx: hx / hl * sp.cruise,
            vy: 0.0,
            vz: hz / hl * sp.cruise,
            st: BirdState::Fly,
            t: 0.0,
            f: f.id,
            fx: f.x,
            fz: f.z,
            ph,
            amp: 1.0,
            fold: 0.0,
            roll: 0.0,
            fade: 0.0,
            orbit,
            dir,
            alt,
            u,
            next,
            sit_y: 0.0,
            flush_t: 0.0,
            yaw: atan2(hx, hz),
            pitch: 0.0,
            ex: 0.5,
            ez: 0.5,
            tx: f.x + 0.5,
            tz: f.z + 0.5,
            hy: 5.5,
            dep: 2.5,
            sit_t: 4.5,
        });
        self.stats.spawned += 1;
    }

    /// `steer(b, sp, tx, ty, tz, v, h, climb = 3)`: the velocity towards the point at speed v, bank-limited.
    fn steer(b: &mut Bird, tx: f64, ty: f64, tz: f64, v: f64, h: f64, climb: f64) -> f64 {
        let dx = tx - b.x;
        let dz = tz - b.z;
        let dl = or1(hypot2(dx, dz));
        let mut hs = hypot2(b.vx, b.vz);
        if hs == 0.0 || hs.is_nan() {
            hs = 1e-3;
        }
        let want = atan2(dx, dz);
        let cur = atan2(b.vx, b.vz);
        let mut da = want - cur;
        da = atan2(sin(da), cos(da));
        let max_w = G * tan(0.9) / jsmath::max(hs, 3.0);
        let w = clamp(da * 2.0, -max_w, max_w); // up to ~50 deg of bank
        let nh = cur + w * h;
        let ns = hs + (v - hs) * min(1.0, h * 0.8);
        b.vx = sin(nh) * ns;
        b.vz = cos(nh) * ns;
        b.vy += (clamp((ty - b.y) * 0.8, -climb * 1.5, climb) - b.vy) * min(1.0, h * 2.0);
        b.roll += (clamp(atan(w * hs / G), -0.9, 0.9) - b.roll) * min(1.0, h * 4.0);
        dl
    }

    /// `B.update(dt, cam, { foci, threats })`: recruit, then the flight in steps of at most 1/30 s (dt capped at 0.25).
    pub fn update(&mut self, dt: f64, cam: (f64, f64), foci: &[Focus], threats: &[BirdThreat], surf: Option<Surf>) {
        self.events.clear();
        self.t += dt;
        let top = |x: f64, z: f64| -> (f64, f64, f64) { surf.map_or((0.0, 0.0, 0.0), |s| s(x, z)) };
        let by_id = |id: f64| foci.iter().rev().find(|f| f.id == id); // (byId: the last focus of an id)
        // recruit: each focus near enough to matter draws its birds in, one every ~0.4 s
        self.spawn_t = Some(
            match self.spawn_t {
                Some(v) if v != 0.0 && !v.is_nan() => v,
                _ => 0.0,
            } - dt,
        );
        if self.spawn_t.unwrap() <= 0.0 {
            self.spawn_t = Some(0.4);
            for f in foci {
                if hypot2(f.x - cam.0, f.z - cam.1) > 600.0 {
                    continue;
                }
                let Some(w) = self.wants(f) else { continue };
                let mut have = [0.0; 3];
                for b in &self.birds {
                    if b.f == f.id && b.st != BirdState::Leave {
                        have[b.sp] += 1.0;
                    }
                }
                for s in 0..3 {
                    if have[s] < w[s] {
                        self.spawn(s, f, cam);
                        break;
                    }
                }
            }
        }
        // a bird is drawn only after it has flown in: fade 0 -> 1 over FADE s
        let mut left = min(dt, 0.25);
        while left > 1e-6 {
            let h = min(1.0 / 30.0, left);
            left -= h;
            let mut i = self.birds.len();
            while i > 0 {
                i -= 1;
                let sp = BIRD_SPECIES[self.birds[i].sp];
                {
                    let b = &mut self.birds[i];
                    b.t += h;
                    b.fade = min(1.0, b.fade + h / FADE);
                }
                let f = by_id(self.birds[i].f);
                if let Some(f) = f {
                    self.birds[i].fx = f.x;
                    self.birds[i].fz = f.z;
                }
                if f.is_none() && self.birds[i].st == BirdState::Fly {
                    self.birds[i].st = BirdState::Leave;
                    self.birds[i].t = 0.0;
                    self.stats.left += 1;
                }
                // flush: a low aircraft or a boat coming at it - up off the water, away and climbing
                let thr = {
                    let b = &self.birds[i];
                    threats.iter().find(|t| hypot3(b.x - t.x, b.y - t.y, b.z - t.z) < t.r).copied()
                };
                if let Some(thr) = thr
                    && (self.birds[i].flush_t <= 0.0 || self.birds[i].st == BirdState::Sit)
                {
                    self.birds[i].flush_t = 3.0 + self.r.draw() * 2.0;
                    self.stats.flushed += 1;
                    let b = &mut self.birds[i];
                    if b.st == BirdState::Sit {
                        b.st = BirdState::Takeoff;
                        b.t = 0.0;
                    } else if b.st != BirdState::Under && b.st != BirdState::Takeoff {
                        b.st = BirdState::Fly;
                        b.t = 0.0;
                    }
                    b.ex = b.x - thr.x;
                    b.ez = b.z - thr.z;
                }
                self.birds[i].flush_t -= h;
                let (surf_y, sx, sz) = top(self.birds[i].x, self.birds[i].z);
                #[allow(unused_assignments)] // (the JS default; every state sets its own)
                let mut flap = 0.45; // how hard the wings beat 0..1 (0: a glide)
                match self.birds[i].st {
                    BirdState::Leave => {
                        // off out of sight, climbing a little
                        let b = &mut self.birds[i];
                        let ax = b.x - cam.0;
                        let az = b.z - cam.1;
                        let al = or1(hypot2(ax, az));
                        let (tx, tz) = (b.x + ax / al * 100.0, b.z + az / al * 100.0);
                        Self::steer(b, tx, 30.0, tz, sp.cruise * 1.1, h, 3.0);
                        if al > GONE_D {
                            self.birds.remove(i);
                            continue;
                        }
                        flap = 0.6;
                    }
                    BirdState::Fly => 'fly: {
                        let b = &mut self.birds[i];
                        if b.flush_t > 0.0 {
                            let el = or1(hypot2(b.ex, b.ez));
                            let (tx, ty, tz) = (b.x + b.ex / el * 50.0, b.y + 15.0, b.z + b.ez / el * 50.0);
                            Self::steer(b, tx, ty, tz, sp.cruise * 1.3, h, 5.0);
                            flap = 1.0;
                            break 'fly;
                        }
                        // circle the focus: an orbit point running round it (boats and wakes: astern, moving with them)
                        let (mut cx, mut cz, mut rad, mut alt) = (b.fx, b.fz, b.orbit, b.alt);
                        if let Some(f) = f
                            && (f.kind == "boat" || f.kind == "wake")
                        {
                            let fl = or1(hypot2(or0(f.vx), or0(f.vz)));
                            cx -= or0(f.vx) / fl * (12.0 + 20.0 * b.u);
                            cz -= or0(f.vz) / fl * (12.0 + 20.0 * b.u);
                            rad = 5.0 + 8.0 * b.u;
                            alt = 4.0 + 8.0 * b.u;
                        }
                        let ang = b.t * (sp.cruise / jsmath::max(rad, 4.0)) * 0.8 * b.dir + b.u * TAU;
                        let tx = cx + cos(ang) * rad;
                        let tz = cz + sin(ang) * rad;
                        let d = Self::steer(b, tx, surf_y + alt, tz, sp.cruise, h, 3.0);
                        flap = if b.vy > 0.6 {
                            1.0
                        } else if sin(b.t * 0.9 + b.u * 7.0) > 0.2 {
                            0.55
                        } else {
                            0.0
                        }; // flap-and-glide
                        // feed: when over the food and it is at the top
                        b.next -= h;
                        let near = hypot2(b.x - b.fx, b.z - b.fz) < rad + 6.0 && d < 40.0;
                        if let Some(f) = f
                            && near
                            && b.next <= 0.0
                            && b.flush_t <= 0.0
                        {
                            let r = &mut self.r;
                            b.next = 4.0 + r.draw() * 9.0;
                            let ok = if f.kind == "ball" { f.k > 0.25 } else { f.kind != "wake" || r.draw() < 0.4 };
                            if ok {
                                let fr = match f.r {
                                    Some(v) if v != 0.0 && !v.is_nan() => v,
                                    _ => 3.0,
                                };
                                b.tx = b.fx + (r.draw() - 0.5) * fr * 1.6;
                                b.tz = b.fz + (r.draw() - 0.5) * fr * 1.6;
                                if f.kind == "boat" || f.kind == "wake" {
                                    let fl = or1(hypot2(or0(f.vx), or0(f.vz)));
                                    b.tx = b.fx - or0(f.vx) / fl * (10.0 + 25.0 * r.draw());
                                    b.tz = b.fz - or0(f.vz) / fl * (10.0 + 25.0 * r.draw());
                                }
                                if sp.feed == "plunge" && f.kind == "ball" {
                                    b.st = BirdState::Plunge;
                                    b.t = 0.0;
                                } else if sp.feed == "hover" {
                                    b.st = BirdState::Hover;
                                    b.t = 0.0;
                                    b.hy = surf_y + 4.0 + 4.0 * r.draw();
                                } else {
                                    b.st = BirdState::Pick;
                                    b.t = 0.0;
                                }
                            }
                        }
                    }
                    BirdState::Plunge => {
                        // gannet: tip over, fall, sweep the wings back, fold, in
                        let b = &mut self.birds[i];
                        let dx = b.tx - b.x;
                        let dz = b.tz - b.z;
                        let hd = or1(hypot2(dx, dz));
                        let hs = hypot2(b.vx, b.vz);
                        let k = min(1.0, h * 2.5);
                        b.vx += (dx / hd * min(hs, 6.0) - b.vx) * k;
                        b.vz += (dz / hd * min(hs, 6.0) - b.vz) * k;
                        b.vy -= G * h * (if b.t < 0.4 { 0.5 } else { 1.0 });
                        b.vy = jsmath::max(b.vy, -26.0);
                        b.fold = clamp((-b.vy - 6.0) / 12.0, 0.25, 1.0);
                        flap = 0.0;
                        b.roll *= 0.9;
                        if b.y <= surf_y {
                            let (x, z, spi) = (b.x, b.z, b.sp);
                            b.st = BirdState::Under;
                            b.t = 0.0;
                            b.dep = 2.0 + 3.0 * self.r.draw();
                            b.vy = jsmath::max(b.vy, -20.0);
                            self.stats.plunges += 1;
                            self.event("plunge", x, surf_y, z, 1.0, spi);
                        }
                    }
                    BirdState::Under => {
                        // under: the momentum takes it down, it pursues for a few s, then floats up
                        let b = &mut self.birds[i];
                        b.vx *= exp(-h * 3.0);
                        b.vz *= exp(-h * 3.0);
                        let ty = surf_y - b.dep;
                        b.vy += ((if b.t < 1.2 { (ty - b.y) * 4.0 } else { (surf_y + 0.2 - b.y) * 1.5 }) - b.vy)
                            * min(1.0, h * 3.0);
                        b.fold = 1.0;
                        flap = 0.0;
                        if b.t > 1.2 && b.y > surf_y - 0.1 {
                            let (x, z, spi) = (b.x, b.z, b.sp);
                            b.st = BirdState::Sit;
                            b.t = 0.0;
                            b.sit_t = 2.0 + 6.0 * self.r.draw();
                            self.event("surface", x, surf_y, z, 0.4, spi);
                        }
                    }
                    BirdState::Sit => {
                        // on the water, riding the swell, drifting a little; then up again
                        let b = &mut self.birds[i];
                        b.vx *= exp(-h * 2.0);
                        b.vz *= exp(-h * 2.0);
                        b.vy = 0.0;
                        b.y += (surf_y + 0.04 - b.y) * min(1.0, if b.t < 0.4 { h * 10.0 } else { 1.0 });
                        b.fold = min(1.0, b.fold + h * 3.0);
                        flap = 0.0;
                        b.sit_t -= h;
                        if b.sit_t <= 0.0 || (f.is_none() && b.t > 2.0) {
                            b.st = BirdState::Takeoff;
                            b.t = 0.0;
                        }
                    }
                    BirdState::Takeoff => {
                        // run along the top flapping hard, then climb away (into the circle again)
                        let b = &mut self.birds[i];
                        let hs = hypot2(b.vx, b.vz);
                        let cur = if hs > 0.2 { atan2(b.vx, b.vz) } else { b.yaw };
                        let ns = min(sp.cruise, hs + h * 6.0);
                        b.vx = sin(cur) * ns;
                        b.vz = cos(cur) * ns;
                        b.fold = jsmath::max(0.0, b.fold - h * 4.0);
                        flap = 1.0;
                        let mut patter = None;
                        if b.t < 0.9 {
                            b.y = surf_y + 0.06;
                            b.vy = 0.0;
                            if jsmath::to_int32(b.t * 8.0) != jsmath::to_int32((b.t - h) * 8.0) {
                                patter = Some((b.x, b.z, b.sp));
                            }
                        } else {
                            b.vy += (2.5 - b.vy) * min(1.0, h * 3.0);
                        }
                        if b.t > 2.2 {
                            b.st = BirdState::Fly;
                            b.t = 0.0;
                        }
                        if let Some((x, z, spi)) = patter {
                            self.event("patter", x, surf_y, z, 0.2, spi);
                        }
                    }
                    BirdState::Hover => {
                        // tern: hang over the spot, head to wind, then drop
                        let b = &mut self.birds[i];
                        b.vx *= exp(-h * 3.0);
                        b.vz *= exp(-h * 3.0);
                        b.vy += ((b.hy - b.y) * 2.0 - b.vy) * min(1.0, h * 3.0);
                        flap = 1.0;
                        b.amp = 1.3;
                        let dx = b.tx - b.x;
                        let dz = b.tz - b.z;
                        b.vx += dx * h * 2.0;
                        b.vz += dz * h * 2.0;
                        if b.t > 1.2 + b.u * 2.0 {
                            b.st = BirdState::Dive;
                            b.t = 0.0;
                        }
                    }
                    BirdState::Dive => {
                        // tern's shallow plunge: in up to the shoulders and straight out again
                        let b = &mut self.birds[i];
                        b.vy -= G * h * 1.2;
                        b.fold = clamp(b.t * 3.0, 0.0, 0.8);
                        flap = 0.0;
                        b.vx += (b.tx - b.x) * h * 3.0 - b.vx * h;
                        b.vz += (b.tz - b.z) * h * 3.0 - b.vz * h;
                        if b.y <= surf_y + 0.05 {
                            let (x, z, spi) = (b.x, b.z, b.sp);
                            b.st = BirdState::Takeoff;
                            b.t = 1.0;
                            b.y = surf_y + 0.1;
                            b.vy = 2.0;
                            b.fold = 0.3;
                            self.stats.dips += 1;
                            self.event("dip", x, surf_y, z, 0.5, spi);
                        }
                    }
                    BirdState::Pick => {
                        // gull: a steep glide down to the top, a dip of the bill, up; sometimes it settles there
                        let b = &mut self.birds[i];
                        let (tx, tz) = (b.tx, b.tz);
                        let d = Self::steer(b, tx, surf_y + 0.25, tz, sp.cruise * 0.7, h, 4.0);
                        flap = if b.t < 0.4 { 0.6 } else { 0.1 };
                        if d < 2.5 && b.y < surf_y + 0.8 {
                            let (x, z, spi) = (b.x, b.z, b.sp);
                            self.stats.dips += 1;
                            self.event("dip", x, surf_y, z, 0.3, spi);
                            let b = &mut self.birds[i];
                            if sp.sits
                                && f.is_some_and(|f| f.kind != "boat")
                                && b.y < surf_y + 0.35
                                && self.r.draw() < 0.35
                            {
                                b.st = BirdState::Sit;
                                b.t = 0.0;
                                b.sit_t = 3.0 + 8.0 * self.r.draw();
                                b.vx *= 0.4;
                                b.vz *= 0.4;
                            } else {
                                b.st = BirdState::Fly;
                                b.t = 0.0;
                                b.vy = 3.0;
                            }
                        }
                        let b = &mut self.birds[i];
                        if b.t > 8.0 {
                            b.st = BirdState::Fly;
                            b.t = 0.0;
                        }
                    }
                }
                {
                    let b = &mut self.birds[i];
                    if !matches!(b.st, BirdState::Sit | BirdState::Under | BirdState::Plunge | BirdState::Dive) {
                        b.fold = jsmath::max(0.0, b.fold - h * 2.0);
                    }
                }
                // keep apart (a flock, not one bird)
                for j in 0..self.birds.len() {
                    if j == i {
                        continue;
                    }
                    let o = &self.birds[j];
                    let b = &self.birds[i];
                    let ex = b.x - o.x;
                    let ey = b.y - o.y;
                    let ez = b.z - o.z;
                    let d2 = ex * ex + ey * ey + ez * ez;
                    if d2 < 9.0 && d2 > 1e-4 {
                        let k = (9.0 - d2) / 9.0 * h * 4.0;
                        let b = &mut self.birds[i];
                        b.vx += ex * k;
                        b.vz += ez * k;
                        if b.st == BirdState::Fly {
                            b.vy += ey * k;
                        }
                    }
                }
                let b = &mut self.birds[i];
                b.x += b.vx * h;
                b.y += b.vy * h;
                b.z += b.vz * h;
                if matches!(b.st, BirdState::Fly | BirdState::Leave | BirdState::Hover) {
                    b.y = jsmath::max(b.y, surf_y + 1.5); // flying birds never touch the water
                }
                b.amp += ((if flap > 0.0 { 1.0 } else { 0.0 }) - b.amp) * min(1.0, h * 5.0);
                b.ph = (b.ph + TAU * sp.flap_hz * (if flap > 0.0 { 0.8 + 0.4 * flap } else { 0.0 }) * h) % TAU;
                if flap <= 0.0 && sin(b.ph).abs() > 0.15 {
                    b.ph = (b.ph + TAU * sp.flap_hz * h) % TAU; // a glide: finish the stroke, wings level
                }
                let hs = hypot2(b.vx, b.vz);
                if hs > 0.3 {
                    b.yaw = atan2(b.vx, b.vz);
                }
                b.pitch = if b.st == BirdState::Sit {
                    atan(-(sx * sin(b.yaw) + sz * cos(b.yaw)))
                } else {
                    atan2(b.vy, jsmath::max(hs, 0.5))
                        * (if matches!(b.st, BirdState::Plunge | BirdState::Dive) { 1.0 } else { 0.5 })
                };
                if b.st == BirdState::Sit {
                    b.roll = atan(sx * cos(b.yaw) - sz * sin(b.yaw));
                }
            }
        }
    }

    /// `B.hash()`.
    pub fn hash(&self) -> i32 {
        let mut h: i32 = 0;
        for b in &self.birds {
            for v in [b.x, b.y, b.z, b.vx, b.vy, b.vz, b.st.index() as f64] {
                h = jsmath::to_int32(jsmath::imul(h, 31) as f64 + jsmath::round(v * 1000.0));
            }
        }
        h
    }
}
