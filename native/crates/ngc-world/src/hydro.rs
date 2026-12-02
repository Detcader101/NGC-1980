//! Where water runs on a height grid: priority-flood routing (Barnes, Lehman & Mulla 2014, "Priority-Flood: An
//! Optimal Depression-Filling and Watershed-Labeling Algorithm"), the drainage tree it gives, and flow accumulation.
//! A native module (no JS counterpart): the terrain instruments (`survey`) and the native generator's erosion
//! (`erode`) both stand on it.
//!
//! Seeds are the sea (cells at or below `sea`) and the grid's border. Cells are taken from a heap lowest first; each
//! neighbour not yet reached drains into the cell that reached it, and its filled height is never below that cell's.
//! The result is a tree in which every cell drains to the sea or the border, with depressions filled to their spill
//! height (what a lake would do) and a direction on every flat. Deterministic: ties are taken in the order they were
//! pushed (a running counter), and the neighbours are visited in a fixed order.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// The eight neighbours (di, dj) in a fixed order; the first four are the edge neighbours.
pub const D8: [(isize, isize); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];

#[derive(Clone, Copy)]
struct Item {
    h: f64,
    seq: u64,
    k: u32,
}
impl PartialEq for Item {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    /// A max-heap of the reverse: the lowest height first, then the earliest pushed.
    fn cmp(&self, o: &Self) -> Ordering {
        o.h.total_cmp(&self.h).then(o.seq.cmp(&self.seq))
    }
}

/// The drainage tree of a grid.
pub struct Flow {
    pub nx: usize,
    pub nz: usize,
    /// The cell each cell drains into (itself at a seed: the sea or the border).
    pub recv: Vec<u32>,
    /// The cells from the outlets upstream: every cell comes after its receiver.
    pub order: Vec<u32>,
    /// The height with every closed depression filled to its spill point (cells only rise).
    pub filled: Vec<f64>,
}

/// Routes water over `h` (`nx` by `nz`, row-major in z). `seed(k)` says whether cell k is an outlet (the sea);
/// the border is always one. `eps` > 0 lifts each filled cell that much above the one it drains into, so that the
/// filled surface slopes everywhere (Barnes's "+epsilon" variant); 0 leaves flat lakes.
pub fn route(nx: usize, nz: usize, h: &[f64], seed: &dyn Fn(usize) -> bool, eps: f64) -> Flow {
    let n = nx * nz;
    let mut recv = vec![u32::MAX; n];
    let mut filled = h.to_vec();
    let mut order = Vec::with_capacity(n);
    let mut heap = BinaryHeap::with_capacity(nx * 4 + 1024);
    let mut seq = 0u64;
    for k in 0..n {
        let (i, j) = (k % nx, k / nx);
        if seed(k) || i == 0 || j == 0 || i == nx - 1 || j == nz - 1 {
            recv[k] = k as u32;
            heap.push(Item { h: h[k], seq, k: k as u32 });
            seq += 1;
        }
    }
    while let Some(Item { k, .. }) = heap.pop() {
        let k = k as usize;
        order.push(k as u32);
        let (i, j) = ((k % nx) as isize, (k / nx) as isize);
        let fk = filled[k];
        for (di, dj) in D8 {
            let (ii, jj) = (i + di, j + dj);
            if ii < 0 || jj < 0 || ii >= nx as isize || jj >= nz as isize {
                continue;
            }
            let q = jj as usize * nx + ii as usize;
            if recv[q] != u32::MAX {
                continue;
            }
            recv[q] = k as u32;
            if filled[q] <= fk {
                filled[q] = fk + eps;
            }
            heap.push(Item { h: filled[q], seq, k: q as u32 });
            seq += 1;
        }
    }
    Flow { nx, nz, recv, order, filled }
}

impl Flow {
    /// Contributing area of each cell (cells, itself included), accumulated downstream.
    pub fn accumulate(&self, w: Option<&[f64]>) -> Vec<f64> {
        let mut a: Vec<f64> = match w {
            Some(w) => w.to_vec(),
            None => vec![1.0; self.recv.len()],
        };
        for &k in self.order.iter().rev() {
            let r = self.recv[k as usize] as usize;
            if r != k as usize {
                a[r] += a[k as usize];
            }
        }
        a
    }

    /// The distance from a cell to its receiver, in cells (1 or sqrt 2; 0 at an outlet).
    pub fn step_len(&self, k: usize) -> f64 {
        let r = self.recv[k] as usize;
        if r == k {
            0.0
        } else if r % self.nx == k % self.nx || r / self.nx == k / self.nx {
            1.0
        } else {
            std::f64::consts::SQRT_2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bowl_fills_and_drains_out() {
        // a 9 x 9 bowl with a notch in its rim at (8, 4): everything drains through the notch
        let (nx, nz) = (9, 9);
        let mut h = vec![0.0; nx * nz];
        for j in 0..nz {
            for i in 0..nx {
                let d = ((i as f64 - 4.0).powi(2) + (j as f64 - 4.0).powi(2)).sqrt();
                h[j * nx + i] = 10.0 + d;
            }
        }
        h[4 * nx + 8] = 1.0;
        h[4 * nx + 4] = 5.0;
        let f = route(nx, nz, &h, &|_| false, 0.0);
        assert_eq!(f.order.len(), nx * nz);
        // the centre was a pit: it is filled to the spill height of its ring at least
        assert!(f.filled[4 * nx + 4] >= 11.0, "{}", f.filled[4 * nx + 4]);
        let a = f.accumulate(None);
        let total: f64 = (0..nx * nz).filter(|&k| f.recv[k] as usize == k).map(|k| a[k]).sum();
        assert_eq!(total, (nx * nz) as f64);
        assert!(a[4 * nx + 8] > 40.0, "the notch carries the bowl: {}", a[4 * nx + 8]);
    }
}
