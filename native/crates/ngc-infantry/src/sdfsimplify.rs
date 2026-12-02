//! infantry/sdfsimplify.js: ordered half-edge collapses, original heap ties and surviving-vertex attributes.
use crate::headcodec::Surface;
use ngc_core::jsmath as m;
#[derive(Clone, Copy, Debug)]
struct Record {
    u: usize,
    v: usize,
    su: i32,
    sv: i32,
}
#[derive(Default)]
struct Heap {
    cost: Vec<f64>,
    data: Vec<Record>,
}
impl Heap {
    fn push(&mut self, cost: f64, rec: Record) {
        let mut i = self.cost.len();
        self.cost.push(cost);
        self.data.push(rec);
        while i > 0 {
            let p = (i - 1) >> 1;
            if self.cost[p] <= cost {
                break;
            }
            self.cost[i] = self.cost[p];
            self.data[i] = self.data[p];
            i = p;
        }
        self.cost[i] = cost;
        self.data[i] = rec;
    }
    fn pop(&mut self) -> Option<Record> {
        let top = *self.data.first()?;
        let lc = self.cost.pop().unwrap();
        let ld = self.data.pop().unwrap();
        let n = self.cost.len();
        if n != 0 {
            let mut i = 0;
            loop {
                let mut m = 2 * i + 1;
                if m >= n {
                    break;
                }
                if m + 1 < n && self.cost[m + 1] < self.cost[m] {
                    m += 1;
                }
                if self.cost[m] >= lc {
                    break;
                }
                self.cost[i] = self.cost[m];
                self.data[i] = self.data[m];
                i = m;
            }
            self.cost[i] = lc;
            self.data[i] = ld;
        }
        Some(top)
    }
}
fn qerr(q: &[f64], x: f64, y: f64, z: f64) -> f64 {
    q[0] * x * x
        + 2.0 * q[1] * x * y
        + 2.0 * q[2] * x * z
        + 2.0 * q[3] * x
        + q[4] * y * y
        + 2.0 * q[5] * y * z
        + 2.0 * q[6] * y
        + q[7] * z * z
        + 2.0 * q[8] * z
        + q[9]
}
fn attr_d2(s: &Surface, u: usize, v: usize) -> f64 {
    let mut d = 0.0;
    for k in 0..3 {
        let t = m::max(0.0, s.col[u * 3 + k]).sqrt() - m::max(0.0, s.col[v * 3 + k]).sqrt();
        d += t * t;
    }
    for k in 0..4 {
        let t = s.fig[u * 4 + k] - s.fig[v * 4 + k];
        d += 0.25 * t * t;
    }
    let t = s.rm[u * 2] - s.rm[v * 2];
    d += 0.25 * t * t;
    d
}
struct Work<'a> {
    s: &'a Surface,
    q: Vec<f64>,
    ver: Vec<i32>,
    border: Vec<bool>,
    attr: f64,
    heap: Heap,
}
impl Work<'_> {
    fn cost(&self, u: usize, v: usize) -> f64 {
        if self.border[u] && !self.border[v] {
            return f64::INFINITY;
        }
        let mut qs = [0.0; 10];
        for j in 0..10 {
            qs[j] = self.q[u * 10 + j] + self.q[v * 10 + j];
        }
        let p = &self.s.pos;
        let (x, y, z) = (p[v * 3], p[v * 3 + 1], p[v * 3 + 2]);
        let sq = |t: f64| t * t;
        let e2 = sq(x - p[u * 3]) + sq(y - p[u * 3 + 1]) + sq(z - p[u * 3 + 2]);
        m::max(0.0, qerr(&qs, x, y, z))
            + e2 * attr_d2(self.s, u, v) * self.attr * self.attr
            + if self.border[u] { e2 * 4e-3 } else { 0.0 }
            + e2 * e2 * 1e-3
    }
    fn push_edge(&mut self, a: usize, b: usize) {
        let ca = self.cost(a, b);
        let cb = self.cost(b, a);
        if ca <= cb {
            if ca < f64::INFINITY {
                self.heap.push(ca, Record { u: a, v: b, su: self.ver[a], sv: self.ver[b] });
            }
        } else {
            self.heap.push(cb, Record { u: b, v: a, su: self.ver[b], sv: self.ver[a] });
        }
    }
}
fn nrm(p: &[f64], a: usize, b: usize, c: usize) -> [f64; 3] {
    let ux = p[b * 3] - p[a * 3];
    let uy = p[b * 3 + 1] - p[a * 3 + 1];
    let uz = p[b * 3 + 2] - p[a * 3 + 2];
    let vx = p[c * 3] - p[a * 3];
    let vy = p[c * 3 + 1] - p[a * 3 + 1];
    let vz = p[c * 3 + 2] - p[a * 3 + 2];
    [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx]
}
fn neighbours(v: usize, vf: &[Vec<usize>], alive: &[bool], f: &[usize]) -> Vec<usize> {
    let mut out = vec![];
    for &fi in &vf[v] {
        if alive[fi] {
            for k in 0..3 {
                let w = f[fi * 3 + k];
                if w != v && !out.contains(&w) {
                    out.push(w);
                }
            }
        }
    }
    out
}
pub fn simplify_surface(s: &Surface, target: usize, attr: Option<f64>) -> Surface {
    let nv = s.verts;
    let p = &s.pos;
    let nf = s.index.len() / 3;
    if nf <= target {
        return s.clone();
    }
    let mut f = s.index.clone();
    let mut alive = vec![true; nf];
    let mut gone = vec![false; nv];
    let mut vf = vec![vec![]; nv];
    for fi in 0..nf {
        for k in 0..3 {
            vf[f[fi * 3 + k]].push(fi);
        }
    }
    let mut q = vec![0.0; nv * 10];
    for fi in 0..nf {
        let a = f[fi * 3] * 3;
        let b = f[fi * 3 + 1] * 3;
        let c = f[fi * 3 + 2] * 3;
        let ux = p[b] - p[a];
        let uy = p[b + 1] - p[a + 1];
        let uz = p[b + 2] - p[a + 2];
        let vx = p[c] - p[a];
        let vy = p[c + 1] - p[a + 1];
        let vz = p[c + 2] - p[a + 2];
        let mut nx = uy * vz - uz * vy;
        let mut ny = uz * vx - ux * vz;
        let mut nz = ux * vy - uy * vx;
        let l = m::hypot3(nx, ny, nz);
        if l < 1e-14 {
            continue;
        }
        let area = l * 0.5;
        nx /= l;
        ny /= l;
        nz /= l;
        let d = -(nx * p[a] + ny * p[a + 1] + nz * p[a + 2]);
        let qs = [nx * nx, nx * ny, nx * nz, nx * d, ny * ny, ny * nz, ny * d, nz * nz, nz * d, d * d];
        for k in 0..3 {
            let o = f[fi * 3 + k] * 10;
            for j in 0..10 {
                q[o + j] += qs[j] * area;
            }
        }
    }
    // JS Map insertion order drives the initial heap and therefore equal-cost collapses.
    let mut edges = vec![];
    let mut lookup = std::collections::HashMap::new();
    for fi in 0..nf {
        for k in 0..3 {
            let (a, b) = (f[fi * 3 + k], f[fi * 3 + (k + 1) % 3]);
            let e = if a < b { a * nv + b } else { b * nv + a };
            if let Some(&i) = lookup.get(&e) {
                let (_, n): &mut (usize, usize) = &mut edges[i];
                *n += 1;
            } else {
                lookup.insert(e, edges.len());
                edges.push((e, 1));
            }
        }
    }
    let mut border = vec![false; nv];
    for (e, n) in &edges {
        if *n == 1 {
            border[e / nv] = true;
            border[e % nv] = true;
        }
    }
    let mut w = Work { s, q, ver: vec![0; nv], border, attr: attr.unwrap_or(0.012), heap: Heap::default() };
    for (e, _) in edges {
        w.push_edge(e / nv, e % nv);
    }
    let mut live = nf;
    while live > target {
        let Some(Record { u, v, su, sv }) = w.heap.pop() else {
            break;
        };
        if gone[u] || gone[v] || w.ver[u] != su || w.ver[v] != sv {
            continue;
        }
        let nu = neighbours(u, &vf, &alive, &f);
        if !nu.contains(&v) {
            continue;
        }
        let nvv = neighbours(v, &vf, &alive, &f);
        let shared = nu.iter().filter(|i| nvv.contains(i)).count();
        let edge_faces = vf[u]
            .iter()
            .filter(|&&fi| alive[fi] && (f[fi * 3] == v || f[fi * 3 + 1] == v || f[fi * 3 + 2] == v))
            .count();
        if shared != edge_faces {
            continue;
        }
        let mut ok = true;
        for &fi in &vf[u] {
            if !alive[fi] {
                continue;
            }
            let (a, b, c) = (f[fi * 3], f[fi * 3 + 1], f[fi * 3 + 2]);
            if a == v || b == v || c == v {
                continue;
            }
            let n0 = nrm(p, a, b, c);
            let n1 = nrm(p, if a == u { v } else { a }, if b == u { v } else { b }, if c == u { v } else { c });
            let l0 = m::hypot3(n0[0], n0[1], n0[2]);
            let l1 = m::hypot3(n1[0], n1[1], n1[2]);
            if l1 < 1e-14 || (n0[0] * n1[0] + n0[1] * n1[1] + n0[2] * n1[2]) < 0.35 * l0 * l1 {
                ok = false;
                break;
            }
        }
        if !ok {
            continue;
        }
        for fi in vf[u].clone() {
            if !alive[fi] {
                continue;
            }
            let has_v = f[fi * 3] == v || f[fi * 3 + 1] == v || f[fi * 3 + 2] == v;
            if has_v {
                alive[fi] = false;
                live -= 1;
                continue;
            }
            for k in 0..3 {
                if f[fi * 3 + k] == u {
                    f[fi * 3 + k] = v;
                }
            }
            vf[v].push(fi);
        }
        vf[v].retain(|fi| alive[*fi]);
        vf[u].clear();
        for j in 0..10 {
            w.q[v * 10 + j] += w.q[u * 10 + j];
        }
        if w.border[u] {
            w.border[v] = true;
        }
        gone[u] = true;
        w.ver[v] = w.ver[v].wrapping_add(1);
        for n in neighbours(v, &vf, &alive, &f) {
            w.push_edge(v, n);
        }
    }
    let mut map = vec![None; nv];
    let mut keep = vec![];
    let mut index = vec![];
    for fi in 0..nf {
        if alive[fi] {
            for k in 0..3 {
                let old = f[fi * 3 + k];
                let ix = *map[old].get_or_insert_with(|| {
                    let n = keep.len();
                    keep.push(old);
                    n
                });
                index.push(ix);
            }
        }
    }
    pick(s, &keep, index)
}
fn pick(s: &Surface, keep: &[usize], index: Vec<usize>) -> Surface {
    let n = keep.len();
    let mut out = Surface {
        pos: vec![0.0; n * 3],
        nor: vec![0.0; n * 3],
        col: vec![0.0; n * 3],
        fig: vec![0.0; n * 4],
        rm: vec![0.0; n * 2],
        pt: vec![0.0; n],
        skin_acc: Vec::with_capacity(n),
        tris: index.len() / 3,
        index,
        verts: n,
        cell: s.cell,
    };
    for (i, &w) in keep.iter().enumerate() {
        for k in 0..3 {
            out.pos[i * 3 + k] = s.pos[w * 3 + k];
            out.nor[i * 3 + k] = s.nor[w * 3 + k];
            out.col[i * 3 + k] = s.col[w * 3 + k];
        }
        for k in 0..4 {
            out.fig[i * 4 + k] = s.fig[w * 4 + k];
        }
        out.rm[i * 2] = s.rm[w * 2];
        out.rm[i * 2 + 1] = s.rm[w * 2 + 1];
        out.pt[i] = s.pt.get(w).copied().unwrap_or(0.0);
        out.skin_acc.push(s.skin_acc[w].clone());
    }
    out
}
pub fn cut_surface(s: &Surface, inside: impl Fn(f64, f64, f64) -> bool) -> Surface {
    let mut map = vec![None; s.verts];
    let mut keep = vec![];
    let mut index = vec![];
    let mut hid = vec![false; s.verts];
    for v in 0..s.verts {
        hid[v] = inside(s.pos[v * 3], s.pos[v * 3 + 1], s.pos[v * 3 + 2]);
    }
    for fi in (0..s.index.len()).step_by(3) {
        if hid[s.index[fi]] && hid[s.index[fi + 1]] && hid[s.index[fi + 2]] {
            continue;
        }
        for k in 0..3 {
            let w = s.index[fi + k];
            let ix = *map[w].get_or_insert_with(|| {
                let n = keep.len();
                keep.push(w);
                n
            });
            index.push(ix);
        }
    }
    pick(s, &keep, index)
}
