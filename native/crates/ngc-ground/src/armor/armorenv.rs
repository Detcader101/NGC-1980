//! game/js/units/armor/armorenv.js: the trackfm environment from a game world's own functions (height, sea level,
//! paved / forest predicates, obstacles, raycast). The surface classes come from the height, the slope and a hash
//! noise (sand by the sea, rock on steep or high ground, mud in wet hollows, grass / dirt in patches).

use super::trackfm::{Obstacle, TrackEnv, soil};
use ngc_core::jsmath;

fn hash(x: f64, z: f64) -> f64 {
    let h = jsmath::sin(x * 12.9898 + z * 78.233) * 43758.5453;
    h - h.floor()
}
/// armorenv.js `vnoise`.
pub fn vnoise(x: f64, z: f64) -> f64 {
    let xi = x.floor();
    let zi = z.floor();
    let xf = x - xi;
    let zf = z - zi;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = zf * zf * (3.0 - 2.0 * zf);
    let a = hash(xi, zi);
    let b = hash(xi + 1.0, zi);
    let c = hash(xi, zi + 1.0);
    let d = hash(xi + 1.0, zi + 1.0);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

type F2 = Box<dyn Fn(f64, f64) -> f64>;
type P2 = Box<dyn Fn(f64, f64) -> bool>;
type ObsFn = Box<dyn FnMut(f64, f64, f64) -> Vec<Obstacle>>;
type RayFn = Box<dyn FnMut(&[f64; 3], &[f64; 3], f64) -> Option<f64>>;

/// `makeArmorEnv(o)`.
pub struct ArmorEnv {
    pub height: F2,
    pub sea: f64,
    pub paved: Option<P2>,
    pub forest: Option<P2>,
    pub obstacles: Option<ObsFn>,
    pub raycast: Option<RayFn>,
}
impl ArmorEnv {
    pub fn new(height: F2) -> ArmorEnv {
        ArmorEnv { height, sea: 0.0, paved: None, forest: None, obstacles: None, raycast: None }
    }
    fn slope(&self, x: f64, z: f64) -> f64 {
        let e = 1.0;
        let h = &self.height;
        let dx = (h(x + e, z) - h(x - e, z)) / (2.0 * e);
        let dz = (h(x, z + e) - h(x, z - e)) / (2.0 * e);
        jsmath::hypot2(dx, dz)
    }
    /// `surface(x, z)` as a soil index.
    pub fn surface_at(&self, x: f64, z: f64) -> usize {
        if self.paved.as_ref().is_some_and(|p| p(x, z)) {
            return soil::PAVED;
        }
        let h = (self.height)(x, z);
        if h < self.sea + 1.2 {
            return soil::SAND;
        }
        if self.slope(x, z) > 0.7 || h > 60.0 {
            return soil::ROCK;
        }
        if self.forest.as_ref().is_some_and(|f| f(x, z)) {
            return soil::GRASS;
        }
        let n = vnoise(x * 0.04, z * 0.04);
        if h < self.sea + 4.0 && n > 0.72 {
            return soil::MUD;
        }
        if n > 0.45 { soil::GRASS } else { soil::DIRT }
    }
}
impl TrackEnv for ArmorEnv {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        (self.height)(x, z)
    }
    fn surface(&mut self, x: f64, z: f64) -> usize {
        self.surface_at(x, z)
    }
    fn has_water(&self) -> bool {
        true
    }
    fn water(&mut self, x: f64, z: f64) -> Option<f64> {
        Some(if (self.height)(x, z) < self.sea { self.sea } else { f64::NEG_INFINITY })
    }
    fn has_obstacles(&self) -> bool {
        self.obstacles.is_some()
    }
    fn obstacles(&mut self, x: f64, z: f64, r: f64) -> Vec<Obstacle> {
        self.obstacles.as_mut().map_or(vec![], |f| f(x, z, r))
    }
    fn has_raycast(&self) -> bool {
        self.raycast.is_some()
    }
    fn raycast(&mut self, o: &[f64; 3], d: &[f64; 3], max: f64) -> Option<f64> {
        self.raycast.as_mut().and_then(|f| f(o, d, max))
    }
}
