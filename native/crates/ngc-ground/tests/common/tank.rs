//! The tracked-vehicle benches' shared helpers (tools/tankbench.mjs, armordmgbench.mjs): grounds as closures, one
//! input for either vehicle, `run` and `speedHold`.
#![allow(dead_code)]

use ngc_core::jsmath;
use ngc_ground::armor::m60a3::M60A3;
use ngc_ground::armor::m113::{M113, Seat};
use ngc_ground::armor::trackfm::{Obstacle, ResetOpts, TEvent, TrackEnv, TrackSim, soil_of_name};
use ngc_ground::wheeled::vehiclefm::seeded_rnd;

pub const DT: f64 = 1.0 / 60.0;
pub const KMH: f64 = 3.6;

pub type HFn = Box<dyn Fn(f64, f64) -> f64>;
/// A ground written as closures (the bench's inline envs).
pub struct E {
    pub h: HFn,
    pub surf: Option<usize>,
    pub water: Option<Option<f64>>,
    pub obstacles: Option<Box<dyn Fn() -> Vec<Obstacle>>>,
}
impl TrackEnv for E {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        (self.h)(x, z)
    }
    fn surface(&mut self, _x: f64, _z: f64) -> usize {
        self.surf.unwrap_or(soil_of_name("dirt"))
    }
    fn has_water(&self) -> bool {
        self.water.is_some()
    }
    fn water(&mut self, _x: f64, _z: f64) -> Option<f64> {
        self.water.unwrap_or(None)
    }
    fn has_obstacles(&self) -> bool {
        self.obstacles.is_some()
    }
    fn obstacles(&mut self, _x: f64, _z: f64, _r: f64) -> Vec<Obstacle> {
        self.obstacles.as_ref().map_or(vec![], |f| f())
    }
}
pub fn env(h: impl Fn(f64, f64) -> f64 + 'static, s: &str) -> E {
    E { h: Box::new(h), surf: Some(soil_of_name(s)), water: None, obstacles: None }
}
pub fn flat(s: &str) -> E {
    env(|_, _| 0.0, s)
}

/// One input for either vehicle (the bench's input objects).
#[derive(Clone, Default)]
pub struct In {
    pub throttle: Option<f64>,
    pub brake: Option<f64>,
    pub steer: Option<f64>,
    pub range: Option<&'static str>,
    pub park: Option<bool>,
    pub starter: bool,
    pub master: Option<bool>,
    pub power: Option<bool>,
    pub stab: Option<bool>,
    pub trav: f64,
    pub elev: f64,
    pub fire: bool,
    pub vane: Option<bool>,
    pub pumps: Option<bool>,
    pub ramp: Option<bool>,
    pub dismount: Option<Seat>,
}
pub fn park() -> In {
    In { park: Some(true), ..In::default() }
}
pub enum V {
    M60(Box<M60A3>),
    M113(Box<M113>),
}
impl V {
    pub fn fm(&self) -> &TrackSim {
        match self {
            V::M60(t) => &t.fm,
            V::M113(t) => &t.fm,
        }
    }
    pub fn fm_mut(&mut self) -> &mut TrackSim {
        match self {
            V::M60(t) => &mut t.fm,
            V::M113(t) => &mut t.fm,
        }
    }
    pub fn step(&mut self, e: &mut dyn TrackEnv, i: &In) -> Vec<TEvent> {
        match self {
            V::M60(t) => {
                let inp = ngc_ground::armor::m60a3::Input {
                    throttle: i.throttle,
                    brake: i.brake,
                    steer: i.steer,
                    range: i.range,
                    park: i.park,
                    starter: i.starter,
                    master: i.master,
                    power: i.power,
                    stab: i.stab,
                    trav: i.trav,
                    elev: i.elev,
                    fire: i.fire,
                    ..Default::default()
                };
                t.step(DT, e, &inp).to_vec()
            }
            V::M113(t) => {
                let inp = ngc_ground::armor::m113::Input {
                    throttle: i.throttle,
                    brake: i.brake,
                    steer: i.steer,
                    range: i.range,
                    park: i.park,
                    starter: i.starter,
                    vane: i.vane,
                    pumps: i.pumps,
                    ramp: i.ramp,
                    dismount: i.dismount,
                    ..Default::default()
                };
                t.step(DT, e, &inp).to_vec()
            }
        }
    }
    pub fn reset(&mut self, x: f64, z: f64, yaw: f64, e: Option<&mut dyn TrackEnv>, o: &ResetOpts) {
        match self {
            V::M60(t) => t.reset(x, z, yaw, e, o, false),
            V::M113(t) => t.reset(x, z, yaw, e, o, false, false, false),
        }
    }
}
pub fn make(veh: &str) -> V {
    if veh == "m113" {
        V::M113(Box::new(M113::new(None, None, None)))
    } else {
        V::M60(Box::new(M60A3::new(None, None, seeded_rnd(3))))
    }
}
/// `run(T, env, secs, ctl, each)`: false from `each` stops; returns the time it stopped at.
pub fn run(
    t: &mut V,
    e: &mut dyn TrackEnv,
    secs: f64,
    mut ctl: impl FnMut(&V, f64) -> In,
    mut each: impl FnMut(&V, f64, &[TEvent]) -> bool,
) -> f64 {
    let mut tt = 0.0;
    while tt < secs {
        let c = ctl(t, tt);
        let ev = t.step(e, &c);
        if !each(t, tt, &ev) {
            return tt;
        }
        tt += DT;
    }
    secs
}
pub fn go(_: &V, _: f64, _: &[TEvent]) -> bool {
    true
}
pub fn low(veh: &str) -> &'static str {
    if veh == "m60" { "L" } else { "1" }
}
/// `speedHold(target, veh, steer)`.
pub fn speed_hold(target: f64, veh: &str, steer: f64) -> impl FnMut(&V, f64) -> In {
    let mut range = low(veh);
    let m60 = veh == "m60";
    move |t, _| {
        let v = t.fm().out.fwd;
        let e = target - v;
        if m60 && range == "L" && v * KMH > 11.0 && target * KMH > 13.0 {
            range = "H";
        }
        if !m60 {
            range = if target * KMH > 20.0 { "1-3" } else { "1-2" };
        }
        In {
            throttle: Some(jsmath::max(0.0, jsmath::min(1.0, 0.35 + e * 0.8))),
            brake: Some(if e < -1.5 { 0.4 } else { 0.0 }),
            range: Some(range),
            steer: Some(steer),
            park: Some(false),
            ..In::default()
        }
    }
}
pub fn r0() -> ResetOpts {
    ResetOpts::default()
}
