//! Terrain instruments: a height function sampled on a grid and measured the way a geomorphologist would measure a
//! digital elevation model. A native module (no JS counterpart), used by `examples/terrain_survey.rs` (maps and
//! numbers for the findings) and by the native generator's tests.
//!
//! What it measures, on the land (height above `LAND` m):
//! - the slope distribution (degrees), its mean and the share over 35 degrees (where loose rock will not stay; real
//!   temperate islands: a few per cent, all of it cliffs and crags);
//! - the roughness spectrum: the variogram `gamma(L)` = RMS height difference between points `L` apart, and the
//!   local Hurst exponent between successive lags (real eroded terrain: about 0.7 to 0.9 at hillslope scales, falling
//!   towards 0.3 to 0.5 at the scale of whole ranges);
//! - drainage: closed depressions (the area a flood fill raises by over half a metre; real fluvial land has almost
//!   none, karst some), pits per square kilometre, and the drainage density (km of channel per km2 of land) for a
//!   channel-head area of 0.05 and 0.5 km2;
//! - the hypsometric integral (mean - min) / (max - min) and the height percentiles.

use crate::hydro::{Flow, route};

/// Land is ground above this height (m): the sea's edge and the swash zone are left out.
pub const LAND: f64 = 0.5;

/// A height grid: `nx` by `nz` points, `cell` metres apart, point (0, 0) at (`x0`, `z0`), row-major in z.
#[derive(Clone)]
pub struct Field {
    pub nx: usize,
    pub nz: usize,
    pub x0: f64,
    pub z0: f64,
    pub cell: f64,
    pub h: Vec<f64>,
}

impl Field {
    /// Samples `f` at every grid point.
    pub fn sample(x0: f64, z0: f64, nx: usize, nz: usize, cell: f64, f: &mut dyn FnMut(f64, f64) -> f64) -> Field {
        let mut h = Vec::with_capacity(nx * nz);
        for j in 0..nz {
            let z = z0 + j as f64 * cell;
            for i in 0..nx {
                h.push(f(x0 + i as f64 * cell, z));
            }
        }
        Field { nx, nz, x0, z0, cell, h }
    }

    #[inline]
    pub fn at(&self, i: usize, j: usize) -> f64 {
        self.h[j * self.nx + i]
    }

    /// The gradient (rise per metre) at each point: central differences, one-sided on the border.
    pub fn gradient(&self) -> Vec<(f64, f64)> {
        let (nx, nz) = (self.nx, self.nz);
        let mut g = Vec::with_capacity(nx * nz);
        for j in 0..nz {
            let (ju, jd) = (j.saturating_sub(1), (j + 1).min(nz - 1));
            for i in 0..nx {
                let (il, ir) = (i.saturating_sub(1), (i + 1).min(nx - 1));
                let gx = (self.at(ir, j) - self.at(il, j)) / ((ir - il) as f64 * self.cell);
                let gz = (self.at(i, jd) - self.at(i, ju)) / ((jd - ju) as f64 * self.cell);
                g.push((gx, gz));
            }
        }
        g
    }

    /// Slope in degrees at each point.
    pub fn slope_deg(&self) -> Vec<f64> {
        self.gradient().iter().map(|&(gx, gz)| (gx * gx + gz * gz).sqrt().atan().to_degrees()).collect()
    }

    /// Hillshade 0..1: the sun from the north-west (the cartographer's convention: north is -z, the map's top) at
    /// 45 degrees, `zf` vertical exaggeration.
    pub fn hillshade(&self, zf: f64) -> Vec<f64> {
        let alt = 45f64.to_radians();
        // towards the light in (x east, y up, z south): the north-west is (-x, -z)
        let c = alt.cos() * std::f64::consts::FRAC_1_SQRT_2;
        let (lx, ly, lz) = (-c, alt.sin(), -c);
        self.gradient()
            .iter()
            .map(|&(gx, gz)| {
                let (nx, ny, nz) = (-gx * zf, 1.0, -gz * zf);
                let l = (nx * nx + ny * ny + nz * nz).sqrt();
                ((nx * lx + ny * ly + nz * lz) / l).max(0.0)
            })
            .collect()
    }

    /// The drainage tree with the sea (height <= 0) and the border as outlets; depressions flat-filled.
    pub fn flow(&self) -> Flow {
        let h = &self.h;
        route(self.nx, self.nz, h, &|k| h[k] <= 0.0, 0.0)
    }
}

/// The measurements of one field (see the module comment).
#[derive(Clone, Debug, Default)]
pub struct Survey {
    pub cell: f64,
    pub land_km2: f64,
    pub h_max: f64,
    pub h_pct: [f64; 5],
    pub hyps: f64,
    pub slope_mean: f64,
    /// Shares of the land by slope band (edges in `SLOPE_BANDS`).
    pub slope_hist: Vec<f64>,
    pub over35: f64,
    pub over45: f64,
    /// (lag m, gamma m, local Hurst exponent from the previous lag).
    pub variogram: Vec<(f64, f64, f64)>,
    pub hollow_share: f64,
    pub hollow_depth_mean: f64,
    pub pits_km2: f64,
    /// (channel-head area km2, drainage density km / km2).
    pub density: Vec<(f64, f64)>,
}

/// Slope band edges (degrees).
pub const SLOPE_BANDS: [f64; 12] = [0.0, 2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 90.0];

/// Measures a field. `mask(k)` keeps a point in the land statistics (true: everywhere the field is land).
pub fn survey(f: &Field, flow: &Flow, mask: &dyn Fn(usize) -> bool) -> Survey {
    let n = f.nx * f.nz;
    let land: Vec<bool> = (0..n).map(|k| f.h[k] > LAND && mask(k)).collect();
    let nl = land.iter().filter(|&&b| b).count();
    let a_cell = f.cell * f.cell;
    let mut s = Survey { cell: f.cell, land_km2: nl as f64 * a_cell / 1e6, ..Default::default() };
    if nl == 0 {
        return s;
    }
    // heights
    let mut hs: Vec<f64> = (0..n).filter(|&k| land[k]).map(|k| f.h[k]).collect();
    hs.sort_by(f64::total_cmp);
    let pct = |p: f64| hs[((hs.len() - 1) as f64 * p) as usize];
    s.h_pct = [pct(0.1), pct(0.5), pct(0.9), pct(0.99), pct(0.999)];
    s.h_max = *hs.last().unwrap();
    let mean = hs.iter().sum::<f64>() / hs.len() as f64;
    s.hyps = (mean - hs[0]) / (s.h_max - hs[0]).max(1e-9);
    // slopes
    let sl = f.slope_deg();
    let mut hist = vec![0usize; SLOPE_BANDS.len() - 1];
    let mut sum = 0.0;
    let (mut o35, mut o45) = (0usize, 0usize);
    for k in (0..n).filter(|&k| land[k]) {
        let d = sl[k];
        sum += d;
        o35 += (d > 35.0) as usize;
        o45 += (d > 45.0) as usize;
        let b = SLOPE_BANDS.windows(2).position(|w| d >= w[0] && d < w[1]).unwrap_or(hist.len() - 1);
        hist[b] += 1;
    }
    s.slope_mean = sum / nl as f64;
    s.slope_hist = hist.iter().map(|&c| c as f64 / nl as f64).collect();
    s.over35 = o35 as f64 / nl as f64;
    s.over45 = o45 as f64 / nl as f64;
    // the variogram along both axes, land pairs only
    let mut prev: Option<(f64, f64)> = None;
    let mut lag = 1usize;
    while lag < f.nx.min(f.nz) / 3 {
        let (mut acc, mut cnt) = (0.0, 0usize);
        // a sparse lattice of start points keeps the cost flat across lags
        let stride = (lag / 4).max(1);
        for j in (0..f.nz).step_by(stride) {
            for i in (0..f.nx).step_by(stride) {
                let k = j * f.nx + i;
                if !land[k] {
                    continue;
                }
                if i + lag < f.nx && land[k + lag] {
                    let d = f.h[k + lag] - f.h[k];
                    acc += d * d;
                    cnt += 1;
                }
                if j + lag < f.nz && land[k + lag * f.nx] {
                    let d = f.h[k + lag * f.nx] - f.h[k];
                    acc += d * d;
                    cnt += 1;
                }
            }
        }
        if cnt > 100 {
            let l = lag as f64 * f.cell;
            let g = (acc / cnt as f64).sqrt();
            let hu = prev.map_or(f64::NAN, |(pl, pg)| (g / pg).ln() / (l / pl).ln());
            s.variogram.push((l, g, hu));
            prev = Some((l, g));
        }
        lag *= 2;
    }
    // drainage
    let (mut hol, mut hol_d) = (0usize, 0.0);
    for k in (0..n).filter(|&k| land[k]) {
        let d = flow.filled[k] - f.h[k];
        if d > 0.5 {
            hol += 1;
            hol_d += d;
        }
    }
    s.hollow_share = hol as f64 / nl as f64;
    s.hollow_depth_mean = if hol > 0 { hol_d / hol as f64 } else { 0.0 };
    let mut pits = 0usize;
    for j in 1..f.nz - 1 {
        for i in 1..f.nx - 1 {
            let k = j * f.nx + i;
            if !land[k] {
                continue;
            }
            let hk = f.h[k];
            if crate::hydro::D8.iter().all(|&(di, dj)| {
                let q = ((j as isize + dj) as usize) * f.nx + (i as isize + di) as usize;
                f.h[q] > hk
            }) {
                pits += 1;
            }
        }
    }
    s.pits_km2 = pits as f64 / s.land_km2;
    let acc = flow.accumulate(None);
    for head_km2 in [0.05, 0.5] {
        let cells = head_km2 * 1e6 / a_cell;
        let mut len = 0.0;
        for k in (0..n).filter(|&k| land[k]) {
            if acc[k] >= cells {
                len += flow.step_len(k) * f.cell;
            }
        }
        s.density.push((head_km2, len / 1000.0 / s.land_km2));
    }
    s
}

impl std::fmt::Display for Survey {
    fn fmt(&self, o: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            o,
            "land {:.2} km2 at {} m; height max {:.1} m, p10/p50/p90/p99/p99.9 {:.1} / {:.1} / {:.1} / {:.1} / {:.1} m; hypsometric integral {:.3}",
            self.land_km2,
            self.cell,
            self.h_max,
            self.h_pct[0],
            self.h_pct[1],
            self.h_pct[2],
            self.h_pct[3],
            self.h_pct[4],
            self.hyps
        )?;
        write!(
            o,
            "slope mean {:.1} deg; over 35 deg {:.2} %, over 45 deg {:.2} %; bands",
            self.slope_mean,
            self.over35 * 100.0,
            self.over45 * 100.0
        )?;
        for (b, w) in self.slope_hist.iter().zip(SLOPE_BANDS.windows(2)) {
            write!(o, " {}-{}: {:.1} %", w[0], w[1], b * 100.0)?;
        }
        writeln!(o)?;
        write!(o, "variogram (lag m: gamma m, Hurst)")?;
        for (l, g, h) in &self.variogram {
            write!(o, " {l:.0}: {g:.2}{}", if h.is_nan() { String::new() } else { format!(" ({h:.2})") })?;
        }
        writeln!(o)?;
        write!(
            o,
            "drainage: closed hollows {:.2} % of the land (mean depth {:.2} m), {:.1} pits / km2; density",
            self.hollow_share * 100.0,
            self.hollow_depth_mean,
            self.pits_km2
        )?;
        for (a, d) in &self.density {
            write!(o, " {d:.2} km/km2 (head {a} km2)")?;
        }
        writeln!(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_measures_as_a_plane() {
        // a 10 % ramp rising east, sea on the west edge
        let f = Field::sample(0.0, 0.0, 200, 100, 5.0, &mut |x, _| x * 0.1 - 2.0);
        let fl = f.flow();
        let s = survey(&f, &fl, &|_| true);
        assert!((s.slope_mean - 0.1f64.atan().to_degrees()).abs() < 0.01, "{}", s.slope_mean);
        assert_eq!(s.over35, 0.0);
        assert!(s.hollow_share == 0.0 && s.pits_km2 == 0.0);
        // gamma grows linearly with the lag along x and is 0 along z: Hurst 1 (to the few pairs the sea edge takes out)
        assert!(s.variogram.iter().skip(1).all(|v| (v.2 - 1.0).abs() < 0.05), "{:?}", s.variogram);
    }
}
