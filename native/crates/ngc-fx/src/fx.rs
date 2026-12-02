//! fx.js `createFx`: the effects system. Pools with hard caps (oldest or a random one recycled), so a long battle costs
//! the same per frame as a short one; the recipes (`flash`, `hit`, `explode`, `splash`, `impact`, ...); the emitters
//! that burn for minutes (`burn`) or for ever (`chimney`); and, in the RenderKit build (`look`), the streaks, the brass
//! and the GPU emitters' slots.
//!
//! `Math.random` is the caller's [`Dice`], drawn in the JS order (arguments left to right, a full pool's slot after
//! them). The ground and the sea are the caller's [`Host`].

use ngc_core::dice::Dice;
use ngc_core::jsmath::{cos, exp, hypot3, max, min, round, sin};
use ngc_core::three::Vector3;

use crate::debris::Debris;
use crate::decals::{DecalSpec, Decals};
use crate::gamefx::GameParticles;
use crate::pool::{Motion, Pool};
use crate::streaks::{StreakMotion, Streaks, weapon};
use crate::{r1, r2};

/// What a burning emitter follows (`e.follow`: a unit's position object) or a decal drifts with (`d.follow`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follow {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vz: f64,
    /// the followed thing is gone: the emitter stays where it is from then on
    pub gone: bool,
}

/// The world the effects sit in (`createFx(scene, { groundY, isWater, normalAt })`) and the things they follow.
pub trait Host {
    fn ground_y(&self, x: f64, z: f64) -> f64;
    fn is_water(&self, x: f64, z: f64) -> bool;
    fn normal_at(&self, x: f64, z: f64) -> Vector3;
    /// The followed thing for a key given to `burn` or a decal; `None` = unknown (the emitter keeps its place).
    fn follow(&self, _key: u64) -> Option<Follow> {
        None
    }
}

/// A handle on an emitter (the JS returns the object; callers keep it and set `off`, `smoulder`, `ox` ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EmitterId(pub u64);

/// One emitter: a fire (`burn`) or a chimney.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter {
    pub id: EmitterId,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// seconds of fire left (a chimney: infinite)
    pub t: f64,
    /// seconds of smoke after the fire (a chimney: NaN, the JS's undefined)
    pub smoulder: f64,
    pub s: f64,
    pub acc: f64,
    pub follow: Option<u64>,
    /// `e.ox`, `e.oy`, `e.oz`: the offset from what it follows (`|| 0`)
    pub ox: f64,
    pub oy: f64,
    pub oz: f64,
    pub chimney: bool,
    /// a chimney switched off
    pub off: bool,
    /// the GPU fire slot burning for it (RenderKit build)
    pub rk: Option<usize>,
    /// `e.rkD`: the squared horizontal distance to the camera at the last slot assignment
    pub rk_d: Option<f64>,
}

/// `fx.explode`'s options (`o`), and a `WEAPON` preset's. `None` = absent (`??` takes the default; a truthy test
/// takes false).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExplodeOpts {
    pub debris: Option<f64>,
    pub crater: Option<f64>,
    pub shake: Option<f64>,
    /// seconds of fire left burning (truthy: 0 = none)
    pub fire: Option<f64>,
    pub dust: Option<f64>,
    pub heat: Option<f64>,
    pub soot: Option<f64>,
    pub color: Option<u32>,
    pub slow: Option<bool>,
    pub air: Option<bool>,
    pub oil: Option<bool>,
}

impl ExplodeOpts {
    /// `{ ...p, ...o }`
    pub fn over(p: &ExplodeOpts, o: &ExplodeOpts) -> ExplodeOpts {
        ExplodeOpts {
            debris: o.debris.or(p.debris),
            crater: o.crater.or(p.crater),
            shake: o.shake.or(p.shake),
            fire: o.fire.or(p.fire),
            dust: o.dust.or(p.dust),
            heat: o.heat.or(p.heat),
            soot: o.soot.or(p.soot),
            color: o.color.or(p.color),
            slow: o.slow.or(p.slow),
            air: o.air.or(p.air),
            oil: o.oil.or(p.oil),
        }
    }
}

fn truthy(v: Option<f64>) -> Option<f64> {
    v.filter(|v| *v != 0.0 && !v.is_nan())
}

/// What a bullet hit (`fx.impact`'s kind): anything but ground or water is metal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Impact {
    Ground,
    Water,
    Metal,
}

const fn mo(grav: f64, drag: f64, wind: f64) -> Motion {
    Motion { grav, drag, wind, heat: 0.0, hd: 0.0 }
}

/// `fx.splash(x, z, s)`: spray thrown up off the sea, a ring and a foam patch (also used by debris that falls in).
pub fn splash(mix: &mut Pool, water: &mut Decals, d: &mut dyn Dice, x: f64, z: f64, s: f64) {
    let mut i = 0;
    while (i as f64) < 10.0 + 14.0 * s {
        let a = r1(d, 6.283);
        let r = r2(d, 0.0, 1.0) * s;
        let up = r2(d, 6.0, 16.0) * s.sqrt();
        let vx = cos(a) * r2(d, 1.0, 4.0);
        let vz = sin(a) * r2(d, 1.0, 4.0);
        let life = r2(d, 0.9, 1.9);
        let pos = [x + cos(a) * r, 0.3, z + sin(a) * r];
        mix.spawn(
            d,
            pos,
            [vx, up, vz],
            life,
            0.6 * s + 0.4,
            2.4 * s + 1.0,
            [0.85, 0.92, 0.97, 0.75],
            mo(15.0, 0.8, 0.0),
        );
        i += 1;
    }
    let ring = DecalSpec {
        x,
        y: 0.1,
        z,
        size: 2.0 * s,
        grow: Some(7.0 * s),
        a: Some(0.7),
        life: Some(2.2),
        tile: 1.0,
        pow: Some(1.5),
        ..DecalSpec::default()
    };
    water.add(d, ring);
    let foam = DecalSpec {
        x,
        y: 0.11,
        z,
        size: 3.0 * s,
        grow: Some(1.2),
        a: Some(0.8),
        life: Some(9.0),
        tile: 2.0,
        ..DecalSpec::default()
    };
    water.add(d, foam);
}

/// The effects system.
#[derive(Clone, Debug)]
pub struct Fx {
    /// the RenderKit build (`RK.on('fx')`, the game's default); false = the classic build (`?rk=0`)
    pub look: bool,
    /// additive pool (fire, sparks, flashes), 5000
    pub add: Pool,
    /// normal-blended pool (smoke, dust, spray), 6000
    pub mix: Pool,
    /// scorch marks and craters, 450 (drawn first)
    pub scorch: Decals,
    /// rings, foam, oil, 900
    pub water: Decals,
    pub debris: Debris,
    /// RenderKit build: tracers, flashes, sparks, 900
    pub streaks: Option<Streaks>,
    /// RenderKit build: the door gun's brass, 160
    pub casings: Option<Debris>,
    /// RenderKit build: the GPU emitters' slots (`fx.rk`)
    pub rk: Option<GameParticles>,
    pub emitters: Vec<Emitter>,
    pub next_id: u64,
    /// `fx.wind` (x, z)
    pub wind: [f64; 2],
    /// camera shake, 0..1.5, decaying
    pub shake: f64,
    pub time: f64,
    pub dt_last: f64,
    /// the listener (the camera): near explosions shake
    pub ear: Vector3,
}

impl Fx {
    /// `createFx(...)`. `look`: the RenderKit build; `reduced_motion`: `prefers-reduced-motion` (no embers).
    pub fn new(look: bool, reduced_motion: bool) -> Fx {
        Fx {
            look,
            add: Pool::new(5000, true),
            mix: Pool::new(6000, false),
            scorch: Decals::new(450),
            water: Decals::new(900),
            debris: Debris::new(700),
            streaks: look.then(|| Streaks::new(900)),
            casings: look.then(|| Debris::new(160)),
            rk: look.then(|| GameParticles::new(reduced_motion)),
            emitters: Vec::new(),
            next_id: 0,
            wind: [1.2, 0.5],
            shake: 0.0,
            time: 0.0,
            dt_last: 1.0 / 60.0,
            ear: Vector3::new(0.0, 0.0, 0.0),
        }
    }

    pub fn reduced_motion(&self) -> bool {
        self.rk.as_ref().is_some_and(|r| r.reduced_motion)
    }

    pub fn emitter(&self, id: EmitterId) -> Option<&Emitter> {
        self.emitters.iter().find(|e| e.id == id)
    }
    /// The emitter, to set `off`, `smoulder`, `ox` ... as the JS's callers do on the object `burn` returned.
    pub fn emitter_mut(&mut self, id: EmitterId) -> Option<&mut Emitter> {
        self.emitters.iter_mut().find(|e| e.id == id)
    }

    /// `setView`'s simulation part: the camera's position and the fog (the GPU slots' distance fade). The uniforms
    /// (`uScale`, the fog, the sun) are the program's.
    pub fn set_view(&mut self, cam: Vector3, fog_near: f64, fog_far: f64) {
        if let Some(rk) = self.rk.as_mut() {
            rk.set_view(cam, Some((fog_near, fog_far)));
        }
    }

    /// `downwash(x, y, z, k, wet)`: rotor downwash under a hovering helicopter (k 0..1, wet = over water).
    pub fn downwash(&mut self, x: f64, y: f64, z: f64, k: f64, wet: bool) {
        if let Some(rk) = self.rk.as_mut() {
            rk.downwash(x, y, z, k, wet);
        }
    }

    /// `flash(x, y, z, s)`. RenderKit build: a rifle's flash (s <= 0.1) is a brief star; bigger flashes get a hot core.
    pub fn flash(&mut self, d: &mut dyn Dice, x: f64, y: f64, z: f64, s: f64) {
        if self.look && s <= 0.1 {
            let life = max(0.05, self.dt_last * 1.2);
            let st = self.streaks.as_mut().expect("look build");
            st.spawn(
                d,
                [x, y, z],
                [0.0; 3],
                0.45 + s * 3.0,
                [1.0, 0.8, 0.45, 1.0],
                life,
                StreakMotion { tile: 1.0, ..Default::default() },
            );
            return;
        }
        let life = if self.look { 0.2 + 0.1 * s } else { 0.16 };
        self.add.spawn(d, [x, y, z], [0.0; 3], life, 5.0 * s, 10.0 * s, [1.0, 0.85, 0.55, 1.0], Motion::default());
        if self.look {
            self.add.spawn(
                d,
                [x, y, z],
                [0.0; 3],
                0.1 + 0.06 * s,
                2.5 * s,
                4.0 * s,
                [1.0, 0.97, 0.85, 1.0],
                Motion::default(),
            );
        }
    }

    /// `hit(kind, x, y, z, o)`: an explosion by weapon (renderkit/fxlook.js `WEAPON`; an unknown kind is a 105 mm shell).
    pub fn hit(&mut self, d: &mut dyn Dice, host: &dyn Host, kind: &str, x: f64, y: f64, z: f64, o: &ExplodeOpts) {
        let p = weapon(kind);
        let merged = ExplodeOpts::over(&p.o, o);
        self.explode(d, host, x, y, z, p.s, &merged);
    }

    /// `muzzleLook(x, y, z, dx, dy, dz, s)`: a gun's muzzle flash along the barrel (dir unit); s ~0.5 for an MG, 2.5
    /// for a 105 mm. The JS throws in the classic build (no streaks; no caller reaches it there): a no-op here.
    #[allow(clippy::too_many_arguments)]
    pub fn muzzle_look(&mut self, d: &mut dyn Dice, x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64, s: f64) {
        if self.streaks.is_none() {
            return;
        }
        let life = max(0.05, self.dt_last * 1.2);
        let l = (0.5 + 0.7 * s) * r2(d, 0.8, 1.2);
        let st = self.streaks.as_mut().expect("look build");
        let w = (0.3 + 0.35 * s) * r2(d, 0.8, 1.2);
        st.spawn(
            d,
            [x, y, z],
            [0.0; 3],
            w,
            [1.0, 0.85, 0.55, 0.75],
            life,
            StreakMotion { tile: 1.0, ..Default::default() },
        );
        st.spawn(
            d,
            [x + dx * l, y + dy * l, z + dz * l],
            [dx * l, dy * l, dz * l],
            0.12 + 0.2 * s,
            [1.0, 0.75, 0.4, 0.8],
            life,
            StreakMotion::default(),
        );
        if s >= 1.5 {
            // a big gun: the smoke ring and the dust blown off the ground
            let mut i = 0;
            while (i as f64) < 6.0 * s {
                let a = r1(d, 6.283);
                let r = r2(d, 0.5, 1.5) * s;
                let px = x + dx * 2.0 * s + cos(a) * r;
                let py = y + r2(d, -0.3, 0.3) * s;
                let pz = z + dz * 2.0 * s + sin(a) * r;
                let vx = dx * r2(d, 3.0, 9.0) + cos(a) * 3.0;
                let vy = r2(d, 0.5, 2.5);
                let vz = dz * r2(d, 3.0, 9.0) + sin(a) * 3.0;
                let life = r2(d, 2.0, 4.0);
                self.mix.spawn(
                    d,
                    [px, py, pz],
                    [vx, vy, vz],
                    life,
                    0.8 * s,
                    4.0 * s,
                    [0.72, 0.68, 0.6, 0.55],
                    mo(-0.2, 1.4, 0.6),
                );
                i += 1;
            }
        }
    }

    /// `fx.tracer` exists in the RenderKit build only (war.js keeps its classic sparks when it is missing).
    pub fn has_tracer(&self) -> bool {
        self.look
    }

    /// `tracer(b, x, y, z, px, py, pz)`: a round in flight this frame, one streak from where it was to where it is.
    /// `col`: the round's colour (`b.col`), `own`: `b.side === 1`. A no-op in the classic build (the JS has none).
    #[allow(clippy::too_many_arguments)]
    pub fn tracer(
        &mut self,
        d: &mut dyn Dice,
        col: Option<[f64; 3]>,
        own: bool,
        x: f64,
        y: f64,
        z: f64,
        px: f64,
        py: f64,
        pz: f64,
    ) {
        let Some(st) = self.streaks.as_mut() else { return };
        let (dx, dy, dz) = (x - px, y - py, z - pz);
        let dl = hypot3(dx, dy, dz);
        if dl < 1e-3 {
            return;
        }
        let l = max(3.5, min(14.0, dl * 1.2)) * (if col.is_some() { 1.4 } else { 1.0 });
        let f = l / dl;
        let (r, g, bl) = match col {
            Some(k) => (k[0], k[1], k[2]),
            None if own => (0.55, 1.0, 1.0),
            None => (1.0, 0.6, 0.25),
        };
        let w = if col.is_some() { 0.45 } else { 0.22 };
        let life = max(0.05, self.dt_last * 1.3);
        st.spawn(
            d,
            [x, y, z],
            [dx * f, dy * f, dz * f],
            w,
            [r, g, bl, 1.0],
            life,
            StreakMotion { fade: 0.0, ..Default::default() },
        );
    }

    /// `fx.muzzle`: `muzzleLook` in the RenderKit build; absent (a no-op) in the classic one.
    #[allow(clippy::too_many_arguments)]
    pub fn muzzle(&mut self, d: &mut dyn Dice, x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64, s: f64) {
        if self.look {
            self.muzzle_look(d, x, y, z, dx, dy, dz, s);
        }
    }

    /// `casing(x, y, z, vx, vy, vz)`: an ejected case (RenderKit build).
    pub fn casing(&mut self, d: &mut dyn Dice, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64) {
        if let Some(c) = self.casings.as_mut() {
            c.add(d, [x, y, z], [vx, vy, vz], 0.03, 0xb8923c, false);
        }
    }

    fn debris_and_after(
        &mut self,
        d: &mut dyn Dice,
        x: f64,
        y: f64,
        z: f64,
        s: f64,
        rs: f64,
        low: bool,
        gy: f64,
        o: &ExplodeOpts,
    ) {
        let nd = o.debris.unwrap_or_else(|| round(4.0 * s));
        let mut i = 0;
        while (i as f64) < nd {
            let a = r1(d, 6.283);
            let sp = r2(d, 5.0, 14.0) * rs;
            let vy = r2(d, 6.0, 16.0) * rs;
            let size = r2(d, 0.25, 0.6) * rs;
            let vel = [cos(a) * sp, vy, sin(a) * sp];
            self.debris.add(d, [x, y + 0.5, z], vel, size, o.color.unwrap_or(0x3a3530), (i as f64) < nd / 3.0);
            i += 1;
        }
        if let Some(fire) = truthy(o.fire) {
            self.burn(x, if low { gy } else { y }, z, fire, s, None);
        }
        let near = max(0.0, 1.0 - hypot3(x - self.ear.x, y - self.ear.y, z - self.ear.z) / (50.0 * rs));
        self.shake = min(1.5, self.shake + 0.35 * s * near * o.shake.unwrap_or(1.0));
    }

    fn ground_marks(&mut self, d: &mut dyn Dice, host: &dyn Host, x: f64, z: f64, s: f64, gy: f64, o: &ExplodeOpts) {
        let n = host.normal_at(x, z);
        let scorch = DecalSpec {
            x,
            y: gy + 0.08,
            z,
            size: o.crater.unwrap_or(3.2) * s,
            a: Some(0.9),
            tile: 0.0,
            n: Some(n),
            ..DecalSpec::default()
        };
        self.scorch.add(d, scorch);
        let n = host.normal_at(x, z);
        let ring = DecalSpec {
            x,
            y: gy + 0.25,
            z,
            size: 2.0 * s,
            grow: Some(40.0 * s),
            a: Some(0.5),
            life: Some(0.45),
            tile: 1.0,
            n: Some(n),
            pow: Some(2.0),
            ..DecalSpec::default()
        };
        self.water.add(d, ring);
    }

    fn oil(&mut self, d: &mut dyn Dice, x: f64, z: f64, s: f64) {
        let oil = DecalSpec {
            x,
            y: 0.12,
            z,
            size: 6.0 * s,
            grow: Some(0.15),
            a: Some(0.8),
            life: Some(150.0),
            tile: 3.0,
            fade_in: Some(1.0),
            ..DecalSpec::default()
        };
        self.water.add(d, oil);
    }

    /// The sparks, unless the GPU takes the burst (`!rk?.burst(x, y, z, s)`).
    fn sparks(&mut self, d: &mut dyn Dice, x: f64, y: f64, z: f64, s: f64) {
        if self.rk.as_mut().is_some_and(|rk| rk.burst(x, y, z, s)) {
            return;
        }
        let mut i = 0;
        while (i as f64) < 8.0 + 10.0 * s {
            let a = r1(d, 6.283);
            let e = r2(d, -0.2, 1.0);
            let sp = r2(d, 12.0, 30.0);
            let h = (1.0 - e * e).sqrt();
            let life = r2(d, 0.5, 1.3);
            let g = r2(d, 0.6, 0.9);
            let vel = [cos(a) * h * sp, e * sp, sin(a) * h * sp];
            self.add.spawn(d, [x, y, z], vel, life, 0.35, 0.2, [1.0, g, 0.3, 1.0], mo(16.0, 0.6, 0.0));
            i += 1;
        }
    }

    /// `explode(x, y, z, s, o)`: the RenderKit build's is `explodeLook`; the classic recipe otherwise.
    #[allow(clippy::too_many_arguments)]
    pub fn explode(&mut self, d: &mut dyn Dice, host: &dyn Host, x: f64, y: f64, z: f64, s: f64, o: &ExplodeOpts) {
        if self.look {
            return self.explode_look(d, host, x, y, z, s, o);
        }
        let gy = host.ground_y(x, z);
        let wet = host.is_water(x, z);
        let low = y - gy < 2.5 + 2.0 * s;
        let rs = s.sqrt();
        self.flash(d, x, y, z, s);
        let mut i = 0;
        while (i as f64) < 6.0 + 8.0 * s {
            // fireball
            let a = r1(d, 6.283);
            let e = r2(d, -0.3, 1.0);
            let sp = r2(d, 1.5, 6.0) * rs;
            let h = (1.0 - e * e).sqrt();
            let px = x + r2(d, -0.5, 0.5) * s;
            let py = y + r2(d, -0.3, 0.5) * s;
            let pz = z + r2(d, -0.5, 0.5) * s;
            let vel = [cos(a) * h * sp, e * sp + 1.0, sin(a) * h * sp];
            let life = r2(d, 0.35, 0.8);
            let g = r2(d, 0.45, 0.7);
            let b = r2(d, 0.1, 0.25);
            self.add.spawn(d, [px, py, pz], vel, life, 1.6 * s, 4.2 * s, [1.0, g, b, 0.85], mo(-2.0, 2.5, 0.0));
            i += 1;
        }
        // sparks / burning bits
        self.sparks(d, x, y, z, s);
        let mut i = 0;
        while (i as f64) < 5.0 + 6.0 * s {
            // smoke left hanging over the spot
            let sh = r2(d, 0.08, 0.2);
            let px = x + r2(d, -1.0, 1.0) * s;
            let py = y + r2(d, 0.0, 1.0) * s;
            let pz = z + r2(d, -1.0, 1.0) * s;
            let vx = r2(d, -1.5, 1.5);
            let vy = r2(d, 1.0, 4.0);
            let vz = r2(d, -1.5, 1.5);
            let life = r2(d, 3.0, 7.0);
            let rgba = [sh, sh * 0.95, sh * 0.9, 0.55];
            self.mix.spawn(d, [px, py, pz], [vx, vy, vz], life, 1.5 * s, 7.0 * s + 4.0, rgba, mo(-0.5, 1.2, 1.0));
            i += 1;
        }
        if wet && low {
            splash(&mut self.mix, &mut self.water, d, x, z, s);
            if o.oil == Some(true) {
                self.oil(d, x, z, s);
            }
        } else if low {
            let mut i = 0;
            while (i as f64) < 10.0 + 6.0 * s {
                // dust kicked out along the ground
                let a = r1(d, 6.283);
                let sp = r2(d, 6.0, 14.0) * rs;
                let vy = r2(d, 0.3, 2.0);
                let life = r2(d, 1.2, 2.6);
                let vel = [cos(a) * sp, vy, sin(a) * sp];
                self.mix.spawn(d, [x, gy + 0.6, z], vel, life, s, 4.0 * s, [0.45, 0.38, 0.28, 0.5], mo(0.5, 2.0, 0.6));
                i += 1;
            }
            self.ground_marks(d, host, x, z, s, gy, o);
        }
        self.debris_and_after(d, x, y, z, s, rs, low, gy, o);
    }

    /// `explodeLook(x, y, z, s, o)`: the explosion as 1980 film shows it (RenderKit build). `o.heat` scales the fireball
    /// (0 = a dark burst), `o.soot` the column, `o.dust` the skirt, `o.slow` a lazy fuel fireball, `o.air` an airburst.
    #[allow(clippy::too_many_arguments)]
    pub fn explode_look(&mut self, d: &mut dyn Dice, host: &dyn Host, x: f64, y: f64, z: f64, s: f64, o: &ExplodeOpts) {
        let gy = host.ground_y(x, z);
        let wet = host.is_water(x, z);
        let low = y - gy < 2.5 + 2.0 * s;
        let heat = o.heat.unwrap_or(0.8);
        let soot = o.soot.unwrap_or(1.0);
        let rs = s.sqrt();
        self.flash(d, x, y, z, s);
        let slow = o.slow == Some(true);
        let n_f = round((5.0 + 4.0 * s) * min(1.5, heat + 0.3));
        let tau = (0.45 + 0.3 * s) * (if slow { 1.8 } else { 1.0 });
        let air = o.air == Some(true);
        let sc = if air { 2.2 } else { 1.0 };
        let mut i = 0;
        while (i as f64) < n_f {
            // the fireball that rolls into the column (an airburst: thrown wider, a greyer, ragged puff)
            let a = r1(d, 6.283);
            let e = if air { r2(d, -1.0, 1.0) } else { r2(d, -0.2, 1.0) };
            let sp = r2(d, 1.5, 5.5) * rs * (if slow { 0.6 } else { 1.0 }) * sc;
            let h = (1.0 - e * e).sqrt();
            let dd = (if air { r2(d, 0.3, 0.42) } else { r2(d, 0.3, 0.45) }) / soot.sqrt();
            let px = x + r2(d, -0.6, 0.6) * s * sc;
            let py = y + r2(d, -0.3, 0.6) * s * sc;
            let pz = z + r2(d, -0.6, 0.6) * s * sc;
            let vel = [cos(a) * h * sp, e * sp + (if air { 0.0 } else { 2.0 + rs }), sin(a) * h * sp];
            let life = r2(d, 5.0, 9.0) * (0.6 + 0.4 * rs) * soot;
            let ht = min(1.0, heat * r2(d, 0.7, 1.1));
            let hd = 1.0 / (tau * r2(d, 0.7, 1.4));
            let rgba = [dd, dd * 0.88, dd * 0.78, 0.55];
            let m = Motion { grav: -1.4, drag: 1.6, wind: 1.0, heat: ht, hd };
            self.mix.spawn(d, [px, py, pz], vel, life, 1.2 * s + 0.4 * s * s, (4.0 + 2.0 * soot) * s + 2.0, rgba, m);
            i += 1;
        }
        let mut i = 0;
        while (i as f64) < 3.0 + 3.0 * s {
            // the hot gas round the core
            let px = x + r2(d, -0.4, 0.4) * s;
            let py = y + r2(d, -0.2, 0.5) * s;
            let pz = z + r2(d, -0.4, 0.4) * s;
            let vx = r2(d, -1.0, 1.0);
            let vy = r2(d, 1.0, 3.0);
            let vz = r2(d, -1.0, 1.0);
            let life = r2(d, 0.25, 0.5);
            let g = r2(d, 0.6, 0.8);
            self.add.spawn(
                d,
                [px, py, pz],
                [vx, vy, vz],
                life,
                1.8 * s,
                3.5 * s,
                [1.0, g, 0.3, 0.9],
                mo(-2.0, 2.0, 0.0),
            );
            i += 1;
        }
        self.sparks(d, x, y, z, s);
        let mut i = 0;
        while (i as f64) < 3.0 + 4.0 * s {
            // burning fragments: streaks on ballistic arcs
            let a = r1(d, 6.283);
            let e = r2(d, 0.2, 1.0);
            let sp = r2(d, 14.0, 34.0) * rs;
            let h = (1.0 - e * e).sqrt();
            let (vx, vy, vz) = (cos(a) * h * sp, e * sp, sin(a) * h * sp);
            let life = r2(d, 0.6, 1.6);
            let st = self.streaks.as_mut().expect("look build");
            let m = StreakMotion { tile: 0.0, vel: [vx, vy, vz], grav: 11.0, fade: 1.0 };
            st.spawn(d, [x, y, z], [vx * 0.06, vy * 0.06, vz * 0.06], 0.12 * rs, [1.0, 0.75, 0.35, 1.0], life, m);
            i += 1;
        }
        let mut i = 0;
        while (i as f64) < 4.0 + 5.0 * s {
            // the column: slower, darker, long-lived smoke over the spot
            let sh = r2(d, 0.18, 0.3) / soot.sqrt();
            let px = x + r2(d, -1.0, 1.0) * s;
            let py = y + r2(d, 0.0, 1.5) * s;
            let pz = z + r2(d, -1.0, 1.0) * s;
            let vx = r2(d, -1.5, 1.5);
            let vy = r2(d, 2.0, 5.0);
            let vz = r2(d, -1.5, 1.5);
            let life = r2(d, 7.0, 14.0) * (0.6 + 0.4 * rs);
            let rgba = [sh, sh * 0.93, sh * 0.85, 0.5];
            self.mix.spawn(d, [px, py, pz], [vx, vy, vz], life, 1.5 * s, 6.0 * s + 4.0, rgba, mo(-0.6, 1.1, 1.1));
            i += 1;
        }
        if wet && low {
            splash(&mut self.mix, &mut self.water, d, x, z, s);
            let mut i = 0;
            while (i as f64) < 6.0 + 6.0 * s {
                // the spray column
                let a = r1(d, 6.283);
                let r = r2(d, 0.0, 0.8) * s;
                let pos = [x + cos(a) * r, 0.5, z + sin(a) * r];
                let vx = cos(a) * r2(d, 0.5, 2.0);
                let vy = r2(d, 12.0, 24.0) * rs;
                let vz = sin(a) * r2(d, 0.5, 2.0);
                let life = r2(d, 1.5, 2.6);
                let rgba = [0.9, 0.94, 0.97, 0.8];
                self.mix.spawn(d, pos, [vx, vy, vz], life, 1.2 * s, 3.0 * s + 1.0, rgba, mo(14.0, 1.2, 0.0));
                i += 1;
            }
            // the pressure ring
            let ring = DecalSpec {
                x,
                y: 0.12,
                z,
                size: 3.0 * s,
                grow: Some(26.0 * s),
                a: Some(0.55),
                life: Some(1.6),
                tile: 1.0,
                pow: Some(2.0),
                ..DecalSpec::default()
            };
            self.water.add(d, ring);
            if o.oil == Some(true) {
                self.oil(d, x, z, s);
            }
        } else if low {
            let dust = o.dust.unwrap_or(1.0);
            let mut i = 0;
            while (i as f64) < (10.0 + 8.0 * s) * dust {
                // the dust skirt along the ground
                let a = r1(d, 6.283);
                let sp = r2(d, 6.0, 16.0) * rs;
                let dc = r2(d, 0.85, 1.1);
                let vy = r2(d, 0.3, 2.5);
                let life = r2(d, 1.5, 3.2);
                let vel = [cos(a) * sp, vy, sin(a) * sp];
                let rgba = [0.5 * dc, 0.42 * dc, 0.3 * dc, 0.55];
                self.mix.spawn(d, [x, gy + 0.6, z], vel, life, s, (4.0 + dust) * s, rgba, mo(0.4, 2.0, 0.6));
                i += 1;
            }
            self.ground_marks(d, host, x, z, s, gy, o);
        }
        self.debris_and_after(d, x, y, z, s, rs, low, gy, o);
    }

    /// `burn(x, y, z, secs, s, follow)`: a fire that burns for `secs`, then smoulders half as long again and 30 s
    /// more (wrecks, hit fuel tanks). Past 70 emitters the oldest goes.
    pub fn burn(&mut self, x: f64, y: f64, z: f64, secs: f64, s: f64, follow: Option<u64>) -> EmitterId {
        if self.emitters.len() > 70 {
            self.emitters.remove(0);
        }
        let id = EmitterId(self.next_id);
        self.next_id += 1;
        self.emitters.push(Emitter {
            id,
            x,
            y,
            z,
            t: secs,
            smoulder: secs * 1.5 + 30.0,
            s,
            acc: 0.0,
            follow,
            ox: 0.0,
            oy: 0.0,
            oz: 0.0,
            chimney: false,
            off: false,
            rk: None,
            rk_d: None,
        });
        id
    }

    /// `chimney(x, y, z, s)`: smoke for ever (no cap).
    pub fn chimney(&mut self, x: f64, y: f64, z: f64, s: f64) -> EmitterId {
        let id = EmitterId(self.next_id);
        self.next_id += 1;
        self.emitters.push(Emitter {
            id,
            x,
            y,
            z,
            t: f64::INFINITY,
            smoulder: f64::NAN,
            s,
            acc: 0.0,
            follow: None,
            ox: 0.0,
            oy: 0.0,
            oz: 0.0,
            chimney: true,
            off: false,
            rk: None,
            rk_d: None,
        });
        id
    }

    pub fn splash(&mut self, d: &mut dyn Dice, x: f64, z: f64, s: f64) {
        splash(&mut self.mix, &mut self.water, d, x, z, s);
    }

    /// `impact(x, y, z, kind)`: a bullet hitting something.
    pub fn impact(&mut self, d: &mut dyn Dice, host: &dyn Host, x: f64, y: f64, z: f64, kind: Impact) {
        if kind == Impact::Water {
            for _ in 0..5 {
                let vx = r2(d, -1.0, 1.0);
                let vy = r2(d, 3.0, 7.0);
                let vz = r2(d, -1.0, 1.0);
                let life = r2(d, 0.5, 0.9);
                self.mix.spawn(
                    d,
                    [x, 0.2, z],
                    [vx, vy, vz],
                    life,
                    0.4,
                    1.1,
                    [0.85, 0.92, 0.97, 0.7],
                    mo(14.0, 0.5, 0.0),
                );
            }
            let ring = DecalSpec {
                x,
                y: 0.1,
                z,
                size: 0.6,
                grow: Some(3.0),
                a: Some(0.6),
                life: Some(1.2),
                tile: 1.0,
                ..DecalSpec::default()
            };
            self.water.add(d, ring);
            return;
        }
        for _ in 0..5 {
            let vx = r2(d, -6.0, 6.0);
            let vy = r2(d, 2.0, 8.0);
            let vz = r2(d, -6.0, 6.0);
            let life = r2(d, 0.15, 0.4);
            self.add.spawn(d, [x, y, z], [vx, vy, vz], life, 0.3, 0.15, [1.0, 0.8, 0.4, 1.0], mo(14.0, 0.5, 0.0));
        }
        // RenderKit build: a ricochet now and then: a spark that bounces off on a shallow arc with a streak behind it
        if self.look && d.random() < 0.35 {
            let a = r1(d, 6.283);
            let sp = r2(d, 18.0, 40.0);
            let e = r2(d, 0.15, 0.7);
            let h = (1.0 - e * e).sqrt();
            let (vx, vy, vz) = (cos(a) * h * sp, e * sp, sin(a) * h * sp);
            let life = r2(d, 0.25, 0.5);
            let st = self.streaks.as_mut().expect("look build");
            let m = StreakMotion { tile: 0.0, vel: [vx, vy, vz], grav: 12.0, fade: 1.0 };
            st.spawn(d, [x, y + 0.1, z], [vx * 0.03, vy * 0.03, vz * 0.03], 0.07, [1.0, 0.85, 0.5, 1.0], life, m);
        }
        if kind == Impact::Ground {
            for _ in 0..3 {
                let vx = r2(d, -1.0, 1.0);
                let vy = r2(d, 1.0, 3.0);
                let vz = r2(d, -1.0, 1.0);
                let life = r2(d, 0.8, 1.6);
                self.mix.spawn(
                    d,
                    [x, y + 0.2, z],
                    [vx, vy, vz],
                    life,
                    0.5,
                    2.0,
                    [0.45, 0.38, 0.28, 0.5],
                    mo(1.0, 1.5, 0.5),
                );
            }
            if d.random() < 0.15 {
                let n = host.normal_at(x, z);
                let sc = DecalSpec {
                    x,
                    y: y + 0.06,
                    z,
                    size: 0.7,
                    a: Some(0.6),
                    tile: 0.0,
                    n: Some(n),
                    ..DecalSpec::default()
                };
                self.scorch.add(d, sc);
            }
        } else {
            self.mix.spawn(d, [x, y, z], [0.0, 1.0, 0.0], 0.8, 0.4, 1.6, [0.2, 0.2, 0.2, 0.4], mo(-0.5, 1.0, 0.0));
        }
    }

    /// `flak(x, y, z)`: an anti-aircraft burst, a flash and a hanging black puff.
    pub fn flak(&mut self, d: &mut dyn Dice, x: f64, y: f64, z: f64) {
        self.add.spawn(d, [x, y, z], [0.0; 3], 0.12, 3.0, 5.0, [1.0, 0.8, 0.5, 1.0], Motion::default());
        for _ in 0..5 {
            let px = x + r2(d, -0.6, 0.6);
            let py = y + r2(d, -0.6, 0.6);
            let pz = z + r2(d, -0.6, 0.6);
            let vx = r2(d, -1.0, 1.0);
            let vy = r2(d, -1.0, 1.0);
            let vz = r2(d, -1.0, 1.0);
            let life = r2(d, 2.5, 4.5);
            self.mix.spawn(d, [px, py, pz], [vx, vy, vz], life, 1.4, 4.5, [0.07, 0.07, 0.07, 0.75], mo(-0.2, 1.5, 0.7));
        }
        for _ in 0..6 {
            let vx = r2(d, -14.0, 14.0);
            let vy = r2(d, -14.0, 14.0);
            let vz = r2(d, -14.0, 14.0);
            let life = r2(d, 0.2, 0.4);
            self.add.spawn(d, [x, y, z], [vx, vy, vz], life, 0.3, 0.2, [1.0, 0.7, 0.3, 1.0], mo(8.0, 0.5, 0.0));
        }
    }

    /// `wake(x, z, s)`: a ship's wake, a foam patch left on the water behind the stern.
    pub fn wake(&mut self, d: &mut dyn Dice, x: f64, z: f64, s: f64) {
        let px = x + r2(d, -1.0, 1.0) * s;
        let pz = z + r2(d, -1.0, 1.0) * s;
        let foam = DecalSpec {
            x: px,
            y: 0.1,
            z: pz,
            size: 3.0 * s,
            grow: Some(0.9 * s),
            a: Some(0.55),
            life: Some(22.0),
            tile: 2.0,
            pow: Some(1.3),
            ..DecalSpec::default()
        };
        self.water.add(d, foam);
    }

    /// `trail(x, y, z, k)`: a puff of a smoke trail.
    pub fn trail(&mut self, d: &mut dyn Dice, x: f64, y: f64, z: f64, k: f64) {
        let vx = r2(d, -0.3, 0.3);
        let vy = r2(d, 0.2, 0.8);
        let vz = r2(d, -0.3, 0.3);
        let life = r2(d, 1.5, 3.0) * k;
        self.mix.spawn(d, [x, y, z], [vx, vy, vz], life, 0.6, 2.6 * k, [0.3, 0.3, 0.3, 0.5], mo(-0.3, 1.0, 0.6));
    }

    /// `update(dt)`: the emitters, the pools, the decals, the debris, the GPU slots, the shake.
    pub fn update(&mut self, d: &mut dyn Dice, host: &dyn Host, dt: f64) {
        self.time += dt;
        if let Some(rk) = self.rk.as_mut() {
            // the nearest fires burn on the GPU (flames + embers)
            rk.assign_fires(&mut self.emitters);
        }
        self.wind = [1.4 * cos(self.time * 0.013) + 0.6, 1.4 * sin(self.time * 0.011)];
        let look = self.look;
        let mut i = self.emitters.len() as isize - 1;
        while i >= 0 {
            let iu = i as usize;
            i -= 1;
            let mut e = self.emitters[iu];
            if let Some(k) = e.follow
                && let Some(f) = host.follow(k)
            {
                e.x = f.x + e.ox;
                e.y = f.y + e.oy;
                e.z = f.z + e.oz;
                if f.gone {
                    e.follow = None;
                }
            }
            if e.chimney {
                if e.off {
                    self.emitters[iu] = e;
                    continue;
                }
                e.acc += dt * 7.0 * e.s;
                while e.acc > 1.0 {
                    e.acc -= 1.0;
                    let g = r2(d, 0.62, 0.78);
                    let px = e.x + r2(d, -0.3, 0.3);
                    let pz = e.z + r2(d, -0.3, 0.3);
                    let vx = r2(d, -0.3, 0.3);
                    let vy = r2(d, 2.0, 3.0);
                    let vz = r2(d, -0.3, 0.3);
                    let life = r2(d, 6.0, 10.0);
                    let rgba = [g, g, g * 1.03, 0.32];
                    self.mix.spawn(d, [px, e.y, pz], [vx, vy, vz], life, 1.2, 7.0 * e.s, rgba, mo(-0.12, 0.6, 1.3));
                }
                self.emitters[iu] = e;
                continue;
            }
            let burning = e.t > 0.0;
            e.t -= dt;
            if !burning {
                e.smoulder -= dt;
            }
            if !burning && e.smoulder <= 0.0 {
                self.emitters.remove(iu);
                continue;
            }
            e.acc += dt * (if burning { 14.0 } else { 4.0 }) * e.s.sqrt();
            while e.acc > 1.0 {
                e.acc -= 1.0;
                if burning {
                    if e.rk.is_none() {
                        let px = e.x + r2(d, -0.7, 0.7) * e.s;
                        let py = e.y + r2(d, 0.0, 0.4);
                        let pz = e.z + r2(d, -0.7, 0.7) * e.s;
                        let vx = r2(d, -0.5, 0.5);
                        let vy = r2(d, 2.0, 4.5);
                        let vz = r2(d, -0.5, 0.5);
                        let life = r2(d, 0.35, 0.8);
                        let g = r2(d, 0.4, 0.65);
                        let rgba = [1.0, g, 0.12, 0.8];
                        self.add.spawn(
                            d,
                            [px, py, pz],
                            [vx, vy, vz],
                            life,
                            1.3 * e.s,
                            0.4 * e.s,
                            rgba,
                            mo(-1.5, 1.0, 0.3),
                        );
                    }
                    if look {
                        // hot tongues of burning fuel over the flames (heat sprites) and a tall black column
                        if d.random() < 0.5 {
                            let dd = r2(d, 0.1, 0.18);
                            let px = e.x + r2(d, -0.5, 0.5) * e.s;
                            let pz = e.z + r2(d, -0.5, 0.5) * e.s;
                            let vx = r2(d, -0.4, 0.4);
                            let vy = r2(d, 2.5, 4.5);
                            let vz = r2(d, -0.4, 0.4);
                            let life = r2(d, 2.5, 4.0);
                            let heat = r2(d, 0.5, 0.9);
                            let hd = r2(d, 0.9, 1.6);
                            let m = Motion { grav: -1.2, drag: 1.2, wind: 0.8, heat, hd };
                            let pos = [px, e.y + 0.6 * e.s, pz];
                            self.mix.spawn(
                                d,
                                pos,
                                [vx, vy, vz],
                                life,
                                1.2 * e.s,
                                4.0 * e.s + 1.0,
                                [dd, dd, dd, 0.6],
                                m,
                            );
                        }
                        if d.random() < 0.3 {
                            let dd = r2(d, 0.1, 0.2);
                            let vx = r2(d, -0.5, 0.5);
                            let vy = r2(d, 3.5, 6.0);
                            let vz = r2(d, -0.5, 0.5);
                            let life = r2(d, 18.0, 30.0);
                            let pos = [e.x, e.y + 2.0 * e.s, e.z];
                            let rgba = [dd, dd * 0.95, dd * 0.9, 0.45];
                            self.mix.spawn(
                                d,
                                pos,
                                [vx, vy, vz],
                                life,
                                2.5 * e.s,
                                10.0 * e.s + 5.0,
                                rgba,
                                mo(-0.3, 0.15, 0.8),
                            );
                        }
                    } else if d.random() < 0.6 {
                        let dd = r2(d, 0.05, 0.13);
                        let vx = r2(d, -0.4, 0.4);
                        let vy = r2(d, 3.0, 5.0);
                        let vz = r2(d, -0.4, 0.4);
                        let life = r2(d, 6.0, 11.0);
                        let pos = [e.x, e.y + 1.2 * e.s, e.z];
                        self.mix.spawn(
                            d,
                            pos,
                            [vx, vy, vz],
                            life,
                            1.4 * e.s,
                            9.0 * e.s + 3.0,
                            [dd, dd, dd, 0.6],
                            mo(-0.25, 0.4, 1.4),
                        );
                    }
                } else {
                    let g = r2(d, 0.2, 0.3);
                    let px = e.x + r2(d, -0.5, 0.5);
                    let pz = e.z + r2(d, -0.5, 0.5);
                    let vx = r2(d, -0.2, 0.2);
                    let vy = r2(d, 1.2, 2.2);
                    let vz = r2(d, -0.2, 0.2);
                    let life = if look { r2(d, 9.0, 16.0) } else { r2(d, 5.0, 9.0) };
                    let s1 = (if look { 9.0 } else { 5.0 }) * e.s + 2.0;
                    let pos = [px, e.y + 0.3, pz];
                    self.mix.spawn(d, pos, [vx, vy, vz], life, 0.8 * e.s, s1, [g, g, g, 0.35], mo(-0.15, 0.5, 1.4));
                }
            }
            self.emitters[iu] = e;
        }
        let [wx, wz] = self.wind;
        self.add.update(dt, wx, wz);
        self.mix.update(dt, wx, wz);
        let vel = |k: u64| host.follow(k).map_or((0.0, 0.0), |f| (f.vx, f.vz));
        self.scorch.update(dt, &vel);
        self.water.update(dt, &vel);
        self.debris.update(dt, d, host, &mut self.mix, &mut self.water);
        if look {
            self.streaks.as_mut().expect("look build").update(dt);
            self.casings.as_mut().expect("look build").update(dt, d, host, &mut self.mix, &mut self.water);
            if dt > 0.0 {
                self.dt_last = dt;
            }
        }
        if let Some(rk) = self.rk.as_mut() {
            // its clock is this dt (the game passes 0 while paused)
            rk.update(dt, &self.emitters);
        }
        self.shake *= exp(-4.0 * dt);
    }

    /// `clear()`: everything but the chimneys.
    pub fn clear(&mut self) {
        self.add.n = 0;
        self.mix.n = 0;
        self.emitters.retain(|e| e.chimney);
        if let Some(rk) = self.rk.as_mut() {
            rk.clear(&mut self.emitters);
        }
        self.scorch.clear();
        self.water.clear();
        self.debris.clear();
        if let Some(s) = self.streaks.as_mut() {
            s.clear();
        }
        if let Some(c) = self.casings.as_mut() {
            c.clear();
        }
    }
}
