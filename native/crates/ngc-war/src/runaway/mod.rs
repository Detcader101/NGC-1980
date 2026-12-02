//! units/runaway/**: the RUNAWAY ground forces: the hit contract, the world query and the sandbox island, the RW-1
//! STRIDER, the RW-7 hover tank, the seized MBTs, the squad AI and the sandbox host.

pub mod hit;
pub mod hovertank;
pub mod mbt;
pub mod rwworld;
pub mod sandbox;
pub mod squadai;
pub mod strider;

/// What the machines' sims read of the ground (`env`: `{ height(x, z), normal?(x, z) }`).
pub trait Ground {
    fn height(&self, x: f64, z: f64) -> f64;
    /// `env.normal`, when the world has one (else the sims take central differences of the height).
    fn normal(&self, _x: f64, _z: f64) -> Option<[f64; 3]> {
        None
    }
}

/// `TODO(ngc-core)`: `Math.cosh` / `Math.sinh` (V8: fdlibm; here the libm crate's, a musl port).
pub fn cosh(x: f64) -> f64 {
    libm::cosh(x)
}
/// See [`cosh`].
pub fn sinh(x: f64) -> f64 {
    libm::sinh(x)
}

impl<T: Ground + ?Sized> Ground for &T {
    fn height(&self, x: f64, z: f64) -> f64 {
        (**self).height(x, z)
    }
    fn normal(&self, x: f64, z: f64) -> Option<[f64; 3]> {
        (**self).normal(x, z)
    }
}
