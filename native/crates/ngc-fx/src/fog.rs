//! game/js/fog.js, the fog of war: a coarse grid over the map. `vis` is recomputed a few times a second from
//! everything that can see (sight circles), `exp` remembers everywhere ever seen. Both go to the GPU as one small
//! RGBA8 texture, `data` (R = visible, G = explored, B = A = 0; linear filtering, clamped): the terrain, trees and
//! buildings darken where never seen and dim where not seen now. The shading (`FOG_GLSL`, `fogPatch`) is the program's.

use ngc_core::jsmath::{hypot2, max, min, to_int32};

/// A sight circle (`{ x, z, r }`), or a photo-intel circle that holds until `until` (seconds of the clock the caller
/// passes to [`Fog::update`]: the JS's `performance.now() / 1000`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub until: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fog {
    pub n: usize,
    pub bound: f64,
    pub cell: f64,
    pub vis: Vec<f32>,
    pub exp: Vec<f32>,
    /// the texture's bytes, N x N RGBA
    pub data: Vec<u8>,
    pub enabled: bool,
    /// photo-intel circles (craftsr71.js); expired ones are dropped at the next update
    pub intel: Vec<Sight>,
}

/// `Uint8Array` store: ToUint8 (truncate, modulo 256).
fn u8_store(v: f64) -> u8 {
    to_int32(v) as u8
}

impl Fog {
    /// `createFog(bound, N = 112)`.
    pub fn new(bound: f64, n: usize) -> Fog {
        Fog {
            n,
            bound,
            cell: 2.0 * bound / n as f64,
            vis: vec![0.0; n * n],
            exp: vec![0.0; n * n],
            data: vec![0; n * n * 4],
            enabled: true,
            intel: Vec::new(),
        }
    }

    fn ij(&self, x: f64, z: f64) -> (f64, f64) {
        (((x + self.bound) / self.cell).floor(), ((z + self.bound) / self.cell).floor())
    }

    fn stamp(&mut self, s: (f64, f64, f64)) {
        let (sx, sz, sr) = s;
        let n = self.n as f64;
        let (ci, cj) = self.ij(sx, sz);
        let rc = (sr / self.cell).ceil() + 1.0;
        let soft = self.cell * 2.2;
        let mut j = max(0.0, cj - rc);
        while j <= min(n - 1.0, cj + rc) {
            let mut i = max(0.0, ci - rc);
            while i <= min(n - 1.0, ci + rc) {
                let x = -self.bound + (i + 0.5) * self.cell;
                let z = -self.bound + (j + 0.5) * self.cell;
                let d = hypot2(x - sx, z - sz);
                let v = min(1.0, max(0.0, (sr - d) / soft));
                let k = (j * n + i) as usize;
                if v > self.vis[k] as f64 {
                    self.vis[k] = v as f32;
                }
                i += 1.0;
            }
            j += 1.0;
        }
    }

    /// `update(sources)` at the clock `now` (s): the intel circles still holding are added after the sources.
    pub fn update(&mut self, sources: &[(f64, f64, f64)], now: f64) {
        self.vis.fill(0.0);
        if !self.intel.is_empty() {
            self.intel.retain(|s| s.until > now);
        }
        for &s in sources {
            self.stamp(s);
        }
        for i in 0..self.intel.len() {
            let s = self.intel[i];
            self.stamp((s.x, s.z, s.r));
        }
        for k in 0..self.n * self.n {
            if self.vis[k] > self.exp[k] {
                self.exp[k] = self.vis[k];
            }
            self.data[k * 4] = if self.enabled { u8_store(self.vis[k] as f64 * 255.0) } else { 255 };
            self.data[k * 4 + 1] = if self.enabled { u8_store(self.exp[k] as f64 * 255.0) } else { 255 };
        }
    }

    pub fn reset(&mut self) {
        self.exp.fill(0.0);
        self.vis.fill(0.0);
        self.intel.clear();
    }

    fn at(&self, a: &[f32], x: f64, z: f64) -> bool {
        if !self.enabled {
            return true;
        }
        let (i, j) = self.ij(x, z);
        let n = self.n as f64;
        i >= 0.0 && j >= 0.0 && i < n && j < n && a[(j * n + i) as usize] as f64 > 0.3
    }

    pub fn visible_at(&self, x: f64, z: f64) -> bool {
        self.at(&self.vis, x, z)
    }

    pub fn explored_at(&self, x: f64, z: f64) -> bool {
        self.at(&self.exp, x, z)
    }

    /// `explore(x, z, r)`: an update with that one circle (and the intel).
    pub fn explore(&mut self, x: f64, z: f64, r: f64, now: f64) {
        self.update(&[(x, z, r)], now);
    }
}
