//! Erosion of a height grid by flowing water and by slope failure: the native terrain generator's process (no JS
//! counterpart). Run once per region at a working resolution; the result is stored and sampled under the detail of
//! the source ground (`native`).
//!
//! Each step:
//! 1. **Routing** (`hydro::route`, priority flood): every cell drains to the sea or the border; closed hollows are
//!    crossed at their spill height. Cells inside a hollow are left alone this step (still water does not cut).
//! 2. **Stream power**, implicit (Braun and Willett 2013, "A very efficient O(n), implicit and parallel method to
//!    solve the stream power equation governing fluvial incision and landscape evolution"): `dh/dt = -K A^m S`, with
//!    m = 0.5 (a square root: no transcendental, so the result is the same bits on every machine) and n = 1, solved
//!    from the outlets upstream so that a cell is lowered towards its receiver's new height and never below it.
//!    Rivers cut into the large drainage areas, the divides between them become ridgelines and spurs.
//! 3. **Hillslopes**: soil creep (linear diffusion, which rounds the convex tops of soil-covered hills) and slope
//!    failure (where a slope exceeds its material's angle of repose the excess slides to the lowest neighbour: scree
//!    aprons under crags; cliffs stand where the angle allowed is high).
//!
//! Fixed cells (the sea, the pinned ground under sites, roads and platforms) keep their heights throughout: they are
//! both the base level and the constraints the rest of the land is shaped around.
//!
//! Only `+ - * / sqrt` and comparisons: deterministic to the bit on any IEEE machine.

use crate::hydro::{D8, route};

/// The working grid and what each cell is made of.
pub struct Grid {
    pub nx: usize,
    pub nz: usize,
    pub cell: f64,
    pub h: Vec<f64>,
    /// Kept as it is (the sea, the constraints).
    pub fixed: Vec<bool>,
    /// Water leaves the grid here (the sea).
    pub outlet: Vec<bool>,
    /// Erodibility multiplier (1 = the parameters' K).
    pub k: Vec<f64>,
    /// The steepest slope (rise / run) the ground holds before it slides.
    pub talus: Vec<f64>,
    /// Soil creep multiplier (0 on bare rock).
    pub creep: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub steps: usize,
    /// K * dt of one step (stream power with A in m2 and the slope as rise / run: metres of cut per sqrt(m2)).
    pub k_dt: f64,
    /// Soil creep per step as D * dt / cell^2 (stable under 0.25).
    pub creep: f64,
    /// Slope-failure passes per step and the share of the excess moved in each.
    pub slide_passes: usize,
    pub slide_rate: f64,
}

/// What a run did: (step, cells in still water, metres cut in total, metres slid).
pub type Log = Vec<(usize, usize, f64, f64)>;

impl Grid {
    pub fn new(nx: usize, nz: usize, cell: f64, h: Vec<f64>) -> Grid {
        let n = nx * nz;
        Grid {
            nx,
            nz,
            cell,
            h,
            fixed: vec![false; n],
            outlet: vec![false; n],
            k: vec![1.0; n],
            talus: vec![0.8; n],
            creep: vec![1.0; n],
        }
    }

    /// Runs the erosion. Returns a short log.
    pub fn erode(&mut self, p: &Params) -> Log {
        let (nx, nz, n) = (self.nx, self.nz, self.nx * self.nz);
        let a_cell = self.cell * self.cell;
        let mut log = Vec::new();
        let mut scratch = vec![0.0; n];
        for step in 0..p.steps {
            // 1. routing on the ground as it stands
            let flow = {
                let outlet = &self.outlet;
                route(nx, nz, &self.h, &|k| outlet[k], 0.0)
            };
            let area = flow.accumulate(None);
            // 2. stream power, outlets first
            let mut cut = 0.0;
            let mut still = 0usize;
            for &k in &flow.order {
                let k = k as usize;
                let r = flow.recv[k] as usize;
                if r == k || self.fixed[k] {
                    continue;
                }
                if flow.filled[k] > self.h[k] {
                    still += 1;
                    continue;
                }
                let hr = self.h[r];
                let h0 = self.h[k];
                if h0 <= hr {
                    continue;
                }
                let len = flow.step_len(k) * self.cell;
                let f = p.k_dt * self.k[k] * (area[k] * a_cell).sqrt() / len;
                let h1 = (h0 + f * hr) / (1.0 + f);
                cut += h0 - h1;
                self.h[k] = h1;
            }
            // 3a. soil creep (Jacobi, edge neighbours)
            if p.creep > 0.0 {
                scratch.copy_from_slice(&self.h);
                for j in 1..nz - 1 {
                    for i in 1..nx - 1 {
                        let k = j * nx + i;
                        if self.fixed[k] || self.creep[k] == 0.0 {
                            continue;
                        }
                        let lap =
                            scratch[k - 1] + scratch[k + 1] + scratch[k - nx] + scratch[k + nx] - 4.0 * scratch[k];
                        self.h[k] = scratch[k] + p.creep * self.creep[k] * lap;
                    }
                }
            }
            // 3b. slope failure: the excess over the angle of repose to the lowest neighbour
            let mut slid = 0.0;
            for _ in 0..p.slide_passes {
                scratch.iter_mut().for_each(|v| *v = 0.0);
                for j in 1..nz - 1 {
                    for i in 1..nx - 1 {
                        let k = j * nx + i;
                        if self.fixed[k] {
                            continue;
                        }
                        let hk = self.h[k];
                        let (mut best, mut bq, mut bd) = (0.0, usize::MAX, 0.0);
                        for (q, &(di, dj)) in D8.iter().enumerate() {
                            let qk = (j as isize + dj) as usize * nx + (i as isize + di) as usize;
                            let d = if q < 4 { self.cell } else { self.cell * std::f64::consts::SQRT_2 };
                            let s = (hk - self.h[qk]) / d;
                            if s > best {
                                (best, bq, bd) = (s, qk, d);
                            }
                        }
                        if bq == usize::MAX {
                            continue;
                        }
                        let ex = (best - self.talus[k]) * bd;
                        if ex <= 0.0 {
                            continue;
                        }
                        let mv = ex * 0.5 * p.slide_rate;
                        scratch[k] -= mv;
                        if !self.fixed[bq] {
                            scratch[bq] += mv;
                        }
                        slid += mv;
                    }
                }
                for k in 0..n {
                    self.h[k] += scratch[k];
                }
            }
            if step % 10 == 0 || step + 1 == p.steps {
                log.push((step, still, cut, slid));
            }
        }
        log
    }

    /// The steady state of uplift against stream power, with hillslopes at their threshold angle (as in Cordonnier,
    /// Braun, Cani et al. 2016, "Large Scale Terrain Generation from Tectonic Uplift and Fluvial Erosion"): along the
    /// drainage tree, each cell stands above its receiver by the slope at which the river there cuts as fast as the
    /// ground rises, `u / sqrt(A)`, or the angle of repose where that is steeper (the hillslopes up to the divides).
    /// The tree is routed again on the result `iters` times; it settles into ridges, spurs and valleys. Fixed cells
    /// keep their heights.
    pub fn steady(&mut self, u: &[f64], iters: usize) {
        let a_cell = self.cell * self.cell;
        for _ in 0..iters {
            let flow = {
                let outlet = &self.outlet;
                route(self.nx, self.nz, &self.h, &|k| outlet[k], 0.0)
            };
            let area = flow.accumulate(None);
            for &k in &flow.order {
                let k = k as usize;
                let r = flow.recv[k] as usize;
                if r == k || self.fixed[k] {
                    continue;
                }
                let s = u[k] / (area[k] * a_cell).sqrt();
                let s = if s < self.talus[k] { s } else { self.talus[k] };
                self.h[k] = self.h[r] + s * flow.step_len(k) * self.cell;
            }
        }
    }

    /// Fills what closed hollows are left, to a gentle slope towards their outlet (`eps` m a cell): alluvial flats
    /// and lake beds. Fixed cells are not raised.
    pub fn fill_hollows(&mut self, eps: f64, max_depth: f64) {
        let outlet = &self.outlet;
        let flow = route(self.nx, self.nz, &self.h, &|k| outlet[k], eps);
        for k in 0..self.h.len() {
            let d = flow.filled[k] - self.h[k];
            if !self.fixed[k] && d > 0.0 && d <= max_depth {
                self.h[k] = flow.filled[k];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A noise cone in the sea: erosion cuts valleys into it, keeps it standing, and drains its hollows.
    #[test]
    fn a_cone_grows_valleys() {
        let (nx, cell) = (161usize, 10.0);
        let mut h = vec![0.0; nx * nx];
        for j in 0..nx {
            for i in 0..nx {
                let (x, z) = ((i as f64 - 80.0) * cell, (j as f64 - 80.0) * cell);
                let r = (x * x + z * z).sqrt();
                h[j * nx + i] =
                    (300.0 * (1.0 - r / 600.0)).max(-10.0) + 8.0 * crate::noise::fbm(x / 120.0, z / 120.0, 4);
            }
        }
        let mut g = Grid::new(nx, nx, cell, h.clone());
        for k in 0..nx * nx {
            g.outlet[k] = h[k] <= 0.0;
            g.fixed[k] = h[k] <= 0.0;
        }
        let p = Params { steps: 30, k_dt: 0.004, creep: 0.02, slide_passes: 2, slide_rate: 0.5 };
        let log = g.erode(&p);
        let top0 = h.iter().cloned().fold(f64::MIN, f64::max);
        let top1 = g.h.iter().cloned().fold(f64::MIN, f64::max);
        assert!(top1 > top0 * 0.7, "the peak stands: {top0} -> {top1}");
        assert!(log.last().unwrap().2 > 0.0);
        // the same run twice: the same bits
        let mut g2 = Grid::new(nx, nx, cell, h.clone());
        g2.outlet.clone_from(&g.outlet);
        g2.fixed.clone_from(&g.fixed);
        g2.erode(&p);
        assert!(g.h.iter().zip(&g2.h).all(|(a, b)| a.to_bits() == b.to_bits()));
        // nothing cut below the sea bed it drains to (creep and slides may carry the shore down to it)
        let floor = h.iter().cloned().fold(f64::MAX, f64::min);
        assert!(g.h.iter().all(|a| *a >= floor - 1e-9));
    }
}
