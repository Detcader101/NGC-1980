//! game/js/units/wheeled/index.js, the pure half: the registry (`WHEELED_IDS`, spec by id), `makeTerrainEnv` (the
//! vehiclefm env from the game's own terrain functions) and `createWheeledSim` (sim + driver + damage for an id).
//! The model half (`createWheeled`: meshes, interior, `sync`) is the renderer milestone's.

use super::damage::Damage;
use super::driver::{Driver, Mode};
use super::spec::{self, Spec};
use super::tyre::surf;
use super::vehiclefm::{CollideOut, Env, GroundOut, Lod, Rnd, SimOpts, VehicleSim};
use ngc_core::jsmath;
use std::rc::Rc;

/// What `deck(x, z, out)` fills: a moving deck's height and velocity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeckOut {
    pub h: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
}

type F2 = Box<dyn FnMut(f64, f64) -> f64>;
type DeckFn = Box<dyn FnMut(f64, f64, &mut DeckOut) -> bool>;
type CollideFn = Box<dyn FnMut(f64, f64, f64, f64, &mut CollideOut) -> bool>;
type NormalFn = Box<dyn FnMut(f64, f64, &mut GroundOut)>;

/// `makeTerrainEnv({ height, surface, water, deck, collide, normal, g = 9.0, eps = 0.08 })`.
pub struct TerrainEnv {
    pub g: f64,
    pub eps: f64,
    pub height: F2,
    /// a tyre.rs surface index per point (`surface ? surface(x, z) : 'grass'`)
    pub surface: Option<Box<dyn FnMut(f64, f64) -> usize>>,
    pub water: Option<F2>,
    pub deck: Option<DeckFn>,
    pub collide: Option<CollideFn>,
    pub normal: Option<NormalFn>,
    /// the deck query's persistent output object (`d`)
    pub d: DeckOut,
}

impl TerrainEnv {
    pub fn new(height: F2) -> TerrainEnv {
        TerrainEnv {
            g: 9.0,
            eps: 0.08,
            height,
            surface: None,
            water: None,
            deck: None,
            collide: None,
            normal: None,
            d: DeckOut::default(),
        }
    }
}

impl Env for TerrainEnv {
    fn g(&self) -> f64 {
        self.g
    }
    fn ground(&mut self, x: f64, z: f64, out: &mut GroundOut) {
        out.vx = 0.0;
        out.vy = 0.0;
        out.vz = 0.0;
        out.mu = Some(1.0);
        if let Some(deck) = self.deck.as_mut() {
            if deck(x, z, &mut self.d) {
                out.h = self.d.h;
                out.nx = 0.0;
                out.ny = 1.0;
                out.nz = 0.0;
                out.surf = surf::DECK;
                out.vx = or0(self.d.vx);
                out.vy = or0(self.d.vy);
                out.vz = or0(self.d.vz);
                return;
            }
        }
        out.h = (self.height)(x, z);
        if let Some(normal) = self.normal.as_mut() {
            normal(x, z, out);
        } else {
            let eps = self.eps;
            let hx = (self.height)(x + eps, z) - (self.height)(x - eps, z);
            let hz = (self.height)(x, z + eps) - (self.height)(x, z - eps);
            let nx = -hx / (2.0 * eps);
            let nz = -hz / (2.0 * eps);
            let l = jsmath::hypot3(nx, 1.0, nz);
            out.nx = nx / l;
            out.ny = 1.0 / l;
            out.nz = nz / l;
        }
        out.surf = match self.surface.as_mut() {
            Some(s) => s(x, z),
            None => surf::GRASS,
        };
    }
    fn has_water(&self) -> bool {
        self.water.is_some()
    }
    fn water(&mut self, x: f64, z: f64) -> f64 {
        match self.water.as_mut() {
            Some(w) => w(x, z),
            None => f64::NEG_INFINITY,
        }
    }
    fn has_collide(&self) -> bool {
        self.collide.is_some()
    }
    fn collide(&mut self, x: f64, y: f64, z: f64, r: f64, out: &mut CollideOut) -> bool {
        match self.collide.as_mut() {
            Some(c) => c(x, y, z, r, out),
            None => false,
        }
    }
}

#[inline]
fn or0(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 0.0 } else { x }
}

/// `createWheeledSim(id, o)` options.
#[derive(Clone, Debug, Default)]
pub struct WheeledOpts {
    pub mode: Option<Mode>,
    pub sub: Option<f64>,
    pub probes: Option<u32>,
    pub lod: Option<Lod>,
}

/// `createWheeledSim(id, o)`: the sim with its damage model, and the driver.
pub struct WheeledSim {
    pub id: &'static str,
    pub spec: Rc<Spec>,
    pub sim: VehicleSim,
    pub driver: Driver,
}

/// `createWheeledSim(id, o)`; `rnd` stands for `Math.random` (the sim's misfires and the damage model's dice).
pub fn create_wheeled_sim(id: &str, o: &WheeledOpts, rnd: Rnd) -> WheeledSim {
    let id: &'static str =
        spec::WHEELED_IDS.iter().find(|i| **i == id).unwrap_or_else(|| panic!("unknown wheeled vehicle {id}"));
    let spec = Rc::new(spec::by_id(id));
    let mut sim = VehicleSim::new(spec.clone(), SimOpts { sub: o.sub, probes: o.probes }, rnd.clone());
    let driver = Driver::new(spec.clone(), o.mode.unwrap_or(Mode::Auto));
    sim.dmg = Some(Box::new(Damage::new(spec.clone(), rnd)));
    if let Some(l) = o.lod {
        sim.set_lod(l);
    }
    WheeledSim { id, spec, sim, driver }
}
