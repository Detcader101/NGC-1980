//! Earcut exactly as three r170 bundles it (mapbox earcut 2.2, `Earcut.triangulate`), line by line.
//!
//! The triangles it returns, and their order, come out of its linked-list walk: which node is the ear, the z-order
//! curve (a hash of the coordinates) when there are more than 80 points, the order holes are bridged in, the
//! filtering of collinear and repeated points. So it is ported as the same linked list (an arena of nodes; a removed
//! node keeps its own links, as the JS objects do), with the same comparisons in the same order, not replaced by a
//! crate. The minified names are kept beside each function.

use ngc_core::jsmath as m;

#[derive(Clone, Copy, Debug)]
struct Node {
    /// vertex index in the coordinate array (a multiple of `dim`)
    i: usize,
    x: f64,
    y: f64,
    prev: usize,
    next: usize,
    z: i32,
    prev_z: Option<usize>,
    next_z: Option<usize>,
    steiner: bool,
}

struct Ec {
    n: Vec<Node>,
}

/// `Earcut.triangulate(data, holeIndices, dim = 2)` (`bu`): vertex indices, three per triangle.
pub fn triangulate(data: &[f64], hole_indices: &[usize], dim: usize) -> Vec<usize> {
    let has_holes = !hole_indices.is_empty();
    let outer_len = if has_holes { hole_indices[0] * dim } else { data.len() };
    let mut ec = Ec { n: Vec::with_capacity(data.len() / dim * 3 / 2 + 8) };
    let mut triangles = Vec::new();
    let Some(mut outer) = ec.linked_list(data, 0, outer_len, dim, true) else { return triangles };
    if ec.n[outer].next == ec.n[outer].prev {
        return triangles;
    }
    let (mut min_x, mut min_y, mut inv_size) = (0.0, 0.0, 0.0);
    if has_holes {
        outer = ec.eliminate_holes(data, hole_indices, outer, dim);
    }
    // if the shape is not too simple, use z-order curve hash later; calculate polygon bbox
    if data.len() > 80 * dim {
        let (mut o, mut l) = (data[0], data[1]);
        let (mut c, mut h) = (o, l);
        let mut e = dim;
        while e < outer_len {
            let u = data[e];
            let d = data[e + 1];
            if u < o {
                o = u;
            }
            if d < l {
                l = d;
            }
            if u > c {
                c = u;
            }
            if d > h {
                h = d;
            }
            e += dim;
        }
        min_x = o;
        min_y = l;
        let p = m::max(c - o, h - l);
        inv_size = if p != 0.0 { 32767.0 / p } else { 0.0 };
    }
    ec.earcut_linked(Some(outer), &mut triangles, dim, min_x, min_y, inv_size, 0);
    triangles
}

/// JS truthiness of a number.
#[inline]
fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

impl Ec {
    // ---- node helpers

    /// `Xu` insertNode: a new node after `last` (or alone).
    fn insert_node(&mut self, i: usize, x: f64, y: f64, last: Option<usize>) -> usize {
        let p = self.n.len();
        self.n.push(Node { i, x, y, prev: p, next: p, z: 0, prev_z: None, next_z: None, steiner: false });
        if let Some(l) = last {
            let ln = self.n[l].next;
            self.n[p].next = ln;
            self.n[p].prev = l;
            self.n[ln].prev = p;
            self.n[l].next = p;
        }
        p
    }

    /// `ju` removeNode: unlink `p` from both lists (its own links stay).
    fn remove_node(&mut self, p: usize) {
        let (prev, next, pz, nz) = (self.n[p].prev, self.n[p].next, self.n[p].prev_z, self.n[p].next_z);
        self.n[next].prev = prev;
        self.n[prev].next = next;
        if let Some(pz) = pz {
            self.n[pz].next_z = nz;
        }
        if let Some(nz) = nz {
            self.n[nz].prev_z = pz;
        }
    }

    /// `zu` equals.
    #[inline]
    fn equals(&self, a: usize, b: usize) -> bool {
        self.n[a].x == self.n[b].x && self.n[a].y == self.n[b].y
    }

    /// `Bu` area: the signed area of a triangle.
    #[inline]
    fn area(&self, p: usize, q: usize, r: usize) -> f64 {
        let (p, q, r) = (&self.n[p], &self.n[q], &self.n[r]);
        (q.y - p.y) * (r.x - q.x) - (q.x - p.x) * (r.y - q.y)
    }

    // ---- building the lists

    /// `Tu` linkedList: a circular list from the coordinates, in the winding asked for.
    fn linked_list(&mut self, data: &[f64], start: usize, end: usize, dim: usize, clockwise: bool) -> Option<usize> {
        let mut last: Option<usize> = None;
        if clockwise == (signed_area(data, start, end, dim) > 0.0) {
            let mut s = start;
            while s < end {
                last = Some(self.insert_node(s, data[s], data[s + 1], last));
                s += dim;
            }
        } else if end >= dim {
            let mut s = end as isize - dim as isize;
            while s >= start as isize {
                let su = s as usize;
                last = Some(self.insert_node(su, data[su], data[su + 1], last));
                s -= dim as isize;
            }
        }
        if let Some(l) = last
            && self.equals(l, self.n[l].next)
        {
            self.remove_node(l);
            last = Some(self.n[l].next);
        }
        last
    }

    /// `wu` filterPoints: drop repeated and collinear points.
    fn filter_points(&mut self, start: Option<usize>, end: Option<usize>) -> Option<usize> {
        let start = start?;
        let mut end = end.unwrap_or(start);
        let mut p = start;
        loop {
            let mut again = false;
            let (pp, pn) = (self.n[p].prev, self.n[p].next);
            if self.n[p].steiner || !self.equals(p, pn) && self.area(pp, p, pn) != 0.0 {
                p = pn;
            } else {
                self.remove_node(p);
                p = self.n[p].prev;
                end = p;
                if p == self.n[p].next {
                    break;
                }
                again = true;
            }
            if !(again || p != end) {
                break;
            }
        }
        Some(end)
    }

    // ---- the main loop

    /// `Eu` earcutLinked.
    #[allow(clippy::too_many_arguments)]
    fn earcut_linked(
        &mut self,
        ear: Option<usize>,
        tris: &mut Vec<usize>,
        dim: usize,
        min_x: f64,
        min_y: f64,
        inv_size: f64,
        pass: u8,
    ) {
        let Some(mut ear) = ear else { return };
        if pass == 0 && truthy(inv_size) {
            self.index_curve(ear, min_x, min_y, inv_size);
        }
        let mut stop = ear;
        while self.n[ear].prev != self.n[ear].next {
            let prev = self.n[ear].prev;
            let next = self.n[ear].next;
            let is = if truthy(inv_size) { self.is_ear_hashed(ear, min_x, min_y, inv_size) } else { self.is_ear(ear) };
            if is {
                tris.push(self.n[prev].i / dim);
                tris.push(self.n[ear].i / dim);
                tris.push(self.n[next].i / dim);
                self.remove_node(ear);
                ear = self.n[next].next;
                stop = self.n[next].next;
                continue;
            }
            ear = next;
            if ear == stop {
                if pass == 0 {
                    let f = self.filter_points(Some(ear), None);
                    self.earcut_linked(f, tris, dim, min_x, min_y, inv_size, 1);
                } else if pass == 1 {
                    let f = self.filter_points(Some(ear), None);
                    let c = self.cure_local_intersections(f.unwrap(), tris, dim);
                    self.earcut_linked(c, tris, dim, min_x, min_y, inv_size, 2);
                } else if pass == 2 {
                    self.split_earcut(ear, tris, dim, min_x, min_y, inv_size);
                }
                break;
            }
        }
    }

    /// `Au` isEar.
    fn is_ear(&self, ear: usize) -> bool {
        let (a, b, c) = (self.n[ear].prev, ear, self.n[ear].next);
        if self.area(a, b, c) >= 0.0 {
            return false;
        }
        let (r, s, aa) = (self.n[a].x, self.n[b].x, self.n[c].x);
        let (o, l, cc) = (self.n[a].y, self.n[b].y, self.n[c].y);
        let h = if r < s {
            if r < aa { r } else { aa }
        } else if s < aa {
            s
        } else {
            aa
        };
        let u = if o < l {
            if o < cc { o } else { cc }
        } else if l < cc {
            l
        } else {
            cc
        };
        let d = if r > s {
            if r > aa { r } else { aa }
        } else if s > aa {
            s
        } else {
            aa
        };
        let pp = if o > l {
            if o > cc { o } else { cc }
        } else if l > cc {
            l
        } else {
            cc
        };
        let mut p = self.n[c].next;
        while p != a {
            let q = &self.n[p];
            if q.x >= h
                && q.x <= d
                && q.y >= u
                && q.y <= pp
                && point_in_triangle(r, o, s, l, aa, cc, q.x, q.y)
                && self.area(q.prev, p, q.next) >= 0.0
            {
                return false;
            }
            p = self.n[p].next;
        }
        true
    }

    /// `Ru` isEarHashed.
    fn is_ear_hashed(&self, ear: usize, min_x: f64, min_y: f64, inv_size: f64) -> bool {
        let (a, b, c) = (self.n[ear].prev, ear, self.n[ear].next);
        if self.area(a, b, c) >= 0.0 {
            return false;
        }
        let (o, l, cc) = (self.n[a].x, self.n[b].x, self.n[c].x);
        let (h, u, d) = (self.n[a].y, self.n[b].y, self.n[c].y);
        let p = if o < l {
            if o < cc { o } else { cc }
        } else if l < cc {
            l
        } else {
            cc
        };
        let mm = if h < u {
            if h < d { h } else { d }
        } else if u < d {
            u
        } else {
            d
        };
        let f = if o > l {
            if o > cc { o } else { cc }
        } else if l > cc {
            l
        } else {
            cc
        };
        let g = if h > u {
            if h > d { h } else { d }
        } else if u > d {
            u
        } else {
            d
        };
        let v = z_order(p, mm, min_x, min_y, inv_size);
        let w = z_order(f, g, min_x, min_y, inv_size);
        let mut x = self.n[ear].prev_z;
        let mut y = self.n[ear].next_z;
        let hit = |q: usize| {
            let n = &self.n[q];
            n.x >= p
                && n.x <= f
                && n.y >= mm
                && n.y <= g
                && q != a
                && q != c
                && point_in_triangle(o, h, l, u, cc, d, n.x, n.y)
                && self.area(n.prev, q, n.next) >= 0.0
        };
        while let (Some(xq), Some(yq)) = (x, y) {
            if !(self.n[xq].z >= v && self.n[yq].z <= w) {
                break;
            }
            if hit(xq) {
                return false;
            }
            x = self.n[xq].prev_z;
            if hit(yq) {
                return false;
            }
            y = self.n[yq].next_z;
        }
        while let Some(xq) = x {
            if self.n[xq].z < v {
                break;
            }
            if hit(xq) {
                return false;
            }
            x = self.n[xq].prev_z;
        }
        while let Some(yq) = y {
            if self.n[yq].z > w {
                break;
            }
            if hit(yq) {
                return false;
            }
            y = self.n[yq].next_z;
        }
        true
    }

    /// `Cu` cureLocalIntersections.
    fn cure_local_intersections(&mut self, start: usize, tris: &mut Vec<usize>, dim: usize) -> Option<usize> {
        let mut start = start;
        let mut p = start;
        loop {
            let a = self.n[p].prev;
            let b = self.n[self.n[p].next].next;
            let pn = self.n[p].next;
            if !self.equals(a, b)
                && self.intersects(a, p, pn, b)
                && self.locally_inside(a, b)
                && self.locally_inside(b, a)
            {
                tris.push(self.n[a].i / dim);
                tris.push(self.n[p].i / dim);
                tris.push(self.n[b].i / dim);
                self.remove_node(p);
                self.remove_node(self.n[p].next);
                p = b;
                start = b;
            }
            p = self.n[p].next;
            if p == start {
                break;
            }
        }
        self.filter_points(Some(p), None)
    }

    /// `Iu` splitEarcut.
    fn split_earcut(&mut self, start: usize, tris: &mut Vec<usize>, dim: usize, min_x: f64, min_y: f64, inv_size: f64) {
        let mut a = start;
        loop {
            let mut b = self.n[self.n[a].next].next;
            while b != self.n[a].prev {
                if self.n[a].i != self.n[b].i && self.is_valid_diagonal(a, b) {
                    let c = self.split_polygon(a, b);
                    let an = self.n[a].next;
                    let a2 = self.filter_points(Some(a), Some(an));
                    let cn = self.n[c].next;
                    let c2 = self.filter_points(Some(c), Some(cn));
                    self.earcut_linked(a2, tris, dim, min_x, min_y, inv_size, 0);
                    self.earcut_linked(c2, tris, dim, min_x, min_y, inv_size, 0);
                    return;
                }
                b = self.n[b].next;
            }
            a = self.n[a].next;
            if a == start {
                break;
            }
        }
    }

    // ---- holes

    /// The inner function of `bu`: link every hole into the outer ring (eliminateHoles).
    fn eliminate_holes(&mut self, data: &[f64], hole_indices: &[usize], outer: usize, dim: usize) -> usize {
        let mut queue: Vec<usize> = Vec::new();
        let len = hole_indices.len();
        for s in 0..len {
            let start = hole_indices[s] * dim;
            let end = if s < len - 1 { hole_indices[s + 1] * dim } else { data.len() };
            let list = self.linked_list(data, start, end, dim, false).expect("empty hole");
            if list == self.n[list].next {
                self.n[list].steiner = true;
            }
            queue.push(self.get_leftmost(list));
        }
        // r.sort(Pu): (a, b) => a.x - b.x, a consistent comparator: V8's sort is stable
        queue.sort_by(|&a, &b| self.n[a].x.partial_cmp(&self.n[b].x).unwrap_or(std::cmp::Ordering::Equal));
        let mut outer = outer;
        for &h in &queue {
            outer = self.eliminate_hole(h, outer);
        }
        outer
    }

    /// `Lu` eliminateHole.
    fn eliminate_hole(&mut self, hole: usize, outer: usize) -> usize {
        let Some(bridge) = self.find_hole_bridge(hole, outer) else { return outer };
        let bridge_reverse = self.split_polygon(bridge, hole);
        let brn = self.n[bridge_reverse].next;
        self.filter_points(Some(bridge_reverse), Some(brn));
        let bn = self.n[bridge].next;
        self.filter_points(Some(bridge), Some(bn)).unwrap()
    }

    /// The inner function of `Lu` (findHoleBridge).
    fn find_hole_bridge(&self, hole: usize, outer: usize) -> Option<usize> {
        let mut i = outer;
        let mut r = f64::NEG_INFINITY;
        let mut n: Option<usize> = None;
        let s = self.n[hole].x;
        let a = self.n[hole].y;
        loop {
            let (ix, iy) = (self.n[i].x, self.n[i].y);
            let nx = self.n[i].next;
            let (nnx, nny) = (self.n[nx].x, self.n[nx].y);
            if a <= iy && a >= nny && nny != iy {
                let t = ix + (a - iy) * (nnx - ix) / (nny - iy);
                if t <= s && t > r {
                    r = t;
                    n = Some(if ix < nnx { i } else { nx });
                    if t == s {
                        return n;
                    }
                }
            }
            i = nx;
            if i == outer {
                break;
            }
        }
        let mut n = n?;
        let o = n;
        let l = self.n[n].x;
        let c = self.n[n].y;
        let mut u = f64::INFINITY;
        i = n;
        loop {
            let (ix, iy) = (self.n[i].x, self.n[i].y);
            if s >= ix
                && ix >= l
                && s != ix
                && point_in_triangle(if a < c { s } else { r }, a, l, c, if a < c { r } else { s }, a, ix, iy)
            {
                let h = (a - iy).abs() / (s - ix);
                if self.locally_inside(i, hole)
                    && (h < u || h == u && (ix > self.n[n].x || ix == self.n[n].x && self.sector_contains_sector(n, i)))
                {
                    n = i;
                    u = h;
                }
            }
            i = self.n[i].next;
            if i == o {
                break;
            }
        }
        Some(n)
    }

    /// `Uu` sectorContainsSector.
    fn sector_contains_sector(&self, mm: usize, p: usize) -> bool {
        self.area(self.n[mm].prev, mm, self.n[p].prev) < 0.0 && self.area(self.n[p].next, mm, self.n[mm].next) < 0.0
    }

    /// `Nu` getLeftmost.
    fn get_leftmost(&self, start: usize) -> usize {
        let mut p = start;
        let mut leftmost = start;
        loop {
            let (px, py) = (self.n[p].x, self.n[p].y);
            let (lx, ly) = (self.n[leftmost].x, self.n[leftmost].y);
            if px < lx || px == lx && py < ly {
                leftmost = p;
            }
            p = self.n[p].next;
            if p == start {
                break;
            }
        }
        leftmost
    }

    // ---- z-order

    /// The inner function of `Eu` (indexCurve) and its sortLinked.
    fn index_curve(&mut self, start: usize, min_x: f64, min_y: f64, inv_size: f64) {
        let mut p = start;
        loop {
            if self.n[p].z == 0 {
                self.n[p].z = z_order(self.n[p].x, self.n[p].y, min_x, min_y, inv_size);
            }
            self.n[p].prev_z = Some(self.n[p].prev);
            self.n[p].next_z = Some(self.n[p].next);
            p = self.n[p].next;
            if p == start {
                break;
            }
        }
        let pz = self.n[p].prev_z.unwrap();
        self.n[pz].next_z = None;
        self.n[p].prev_z = None;
        self.sort_linked(p);
    }

    /// sortLinked: Simon Tatham's linked-list merge sort on z.
    fn sort_linked(&mut self, list: usize) {
        let mut list = Some(list);
        let mut in_size = 1usize;
        loop {
            let mut p = list;
            list = None;
            let mut tail: Option<usize> = None;
            let mut num_merges = 0;
            while let Some(p0) = p {
                num_merges += 1;
                let mut q = Some(p0);
                let mut p_size = 0usize;
                for _ in 0..in_size {
                    p_size += 1;
                    q = self.n[q.unwrap()].next_z;
                    if q.is_none() {
                        break;
                    }
                }
                let mut q_size = in_size;
                let mut pc = Some(p0);
                while p_size > 0 || q_size > 0 && q.is_some() {
                    let e;
                    if p_size != 0 && (q_size == 0 || q.is_none() || self.n[pc.unwrap()].z <= self.n[q.unwrap()].z) {
                        e = pc.unwrap();
                        pc = self.n[e].next_z;
                        p_size -= 1;
                    } else {
                        e = q.unwrap();
                        q = self.n[e].next_z;
                        q_size -= 1;
                    }
                    if let Some(t) = tail {
                        self.n[t].next_z = Some(e);
                    } else {
                        list = Some(e);
                    }
                    self.n[e].prev_z = tail;
                    tail = Some(e);
                }
                p = q;
            }
            self.n[tail.unwrap()].next_z = None;
            in_size *= 2;
            if num_merges <= 1 {
                break;
            }
        }
    }

    // ---- diagonals and intersections

    /// `Fu` isValidDiagonal.
    fn is_valid_diagonal(&self, a: usize, b: usize) -> bool {
        let (an, ap) = (self.n[a].next, self.n[a].prev);
        self.n[an].i != self.n[b].i
            && self.n[ap].i != self.n[b].i
            && !self.intersects_polygon(a, b)
            && (self.locally_inside(a, b)
                && self.locally_inside(b, a)
                && self.middle_inside(a, b)
                && (truthy(self.area(ap, a, self.n[b].prev)) || truthy(self.area(a, self.n[b].prev, b)))
                || self.equals(a, b)
                    && self.area(ap, a, an) > 0.0
                    && self.area(self.n[b].prev, b, self.n[b].next) > 0.0)
    }

    /// `ku` intersects: do segments p1-q1 and p2-q2 intersect.
    fn intersects(&self, p1: usize, q1: usize, p2: usize, q2: usize) -> bool {
        let r = sign(self.area(p1, q1, p2));
        let s = sign(self.area(p1, q1, q2));
        let a = sign(self.area(p2, q2, p1));
        let o = sign(self.area(p2, q2, q1));
        if r != s && a != o {
            return true;
        }
        r == 0 && self.on_segment(p1, p2, q1)
            || s == 0 && self.on_segment(p1, q2, q1)
            || a == 0 && self.on_segment(p2, p1, q2)
            || o == 0 && self.on_segment(p2, q1, q2)
    }

    /// `Vu` onSegment.
    fn on_segment(&self, p: usize, q: usize, r: usize) -> bool {
        let (p, q, r) = (&self.n[p], &self.n[q], &self.n[r]);
        q.x <= m::max(p.x, r.x) && q.x >= m::min(p.x, r.x) && q.y <= m::max(p.y, r.y) && q.y >= m::min(p.y, r.y)
    }

    /// The inner function of `Fu` (intersectsPolygon).
    fn intersects_polygon(&self, a: usize, b: usize) -> bool {
        let mut p = a;
        loop {
            let pn = self.n[p].next;
            let (ai, bi) = (self.n[a].i, self.n[b].i);
            if self.n[p].i != ai
                && self.n[pn].i != ai
                && self.n[p].i != bi
                && self.n[pn].i != bi
                && self.intersects(p, pn, a, b)
            {
                return true;
            }
            p = pn;
            if p == a {
                break;
            }
        }
        false
    }

    /// `Gu` locallyInside.
    fn locally_inside(&self, a: usize, b: usize) -> bool {
        let (ap, an) = (self.n[a].prev, self.n[a].next);
        if self.area(ap, a, an) < 0.0 {
            self.area(a, b, an) >= 0.0 && self.area(a, ap, b) >= 0.0
        } else {
            self.area(a, b, ap) < 0.0 || self.area(a, an, b) < 0.0
        }
    }

    /// The inner function of `Fu` (middleInside).
    fn middle_inside(&self, a: usize, b: usize) -> bool {
        let mut p = a;
        let mut inside = false;
        let px = (self.n[a].x + self.n[b].x) / 2.0;
        let py = (self.n[a].y + self.n[b].y) / 2.0;
        loop {
            let q = &self.n[p];
            let qn = &self.n[q.next];
            if (q.y > py) != (qn.y > py) && qn.y != q.y && px < (qn.x - q.x) * (py - q.y) / (qn.y - q.y) + q.x {
                inside = !inside;
            }
            p = q.next;
            if p == a {
                break;
            }
        }
        inside
    }

    /// `Wu` splitPolygon: link `a` to `b` with two new nodes; returns the new copy of `b`.
    fn split_polygon(&mut self, a: usize, b: usize) -> usize {
        let a2 = self.n.len();
        let an = self.n[a];
        self.n.push(Node {
            i: an.i,
            x: an.x,
            y: an.y,
            prev: a2,
            next: a2,
            z: 0,
            prev_z: None,
            next_z: None,
            steiner: false,
        });
        let b2 = self.n.len();
        let bn = self.n[b];
        self.n.push(Node {
            i: bn.i,
            x: bn.x,
            y: bn.y,
            prev: b2,
            next: b2,
            z: 0,
            prev_z: None,
            next_z: None,
            steiner: false,
        });
        let an_next = self.n[a].next;
        let bp = self.n[b].prev;
        self.n[a].next = b;
        self.n[b].prev = a;
        self.n[a2].next = an_next;
        self.n[an_next].prev = a2;
        self.n[b2].next = a2;
        self.n[a2].prev = b2;
        self.n[bp].next = b2;
        self.n[b2].prev = bp;
        b2
    }
}

/// signedArea (inner function of `Tu`).
fn signed_area(data: &[f64], start: usize, end: usize, dim: usize) -> f64 {
    let mut sum = 0.0;
    if end < dim {
        return sum;
    }
    let mut j = end - dim;
    let mut i = start;
    while i < end {
        sum += (data[j] - data[i]) * (data[i + 1] + data[j + 1]);
        j = i;
        i += dim;
    }
    sum
}

/// `Hu` sign.
#[inline]
fn sign(x: f64) -> i32 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}

/// `Ou` pointInTriangle.
#[inline]
fn point_in_triangle(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
    (cx - px) * (ay - py) >= (ax - px) * (cy - py)
        && (ax - px) * (by - py) >= (bx - px) * (ay - py)
        && (bx - px) * (cy - py) >= (cx - px) * (by - py)
}

/// `Du` zOrder: the z-order hash of a point (JS int32 bit arithmetic).
fn z_order(x: f64, y: f64, min_x: f64, min_y: f64, inv_size: f64) -> i32 {
    let mut x = m::to_int32((x - min_x) * inv_size);
    let mut y = m::to_int32((y - min_y) * inv_size);
    x = (x | x << 8) & 0x00FF00FF;
    x = (x | x << 4) & 0x0F0F0F0F;
    x = (x | x << 2) & 0x33333333;
    x = (x | x << 1) & 0x55555555;
    y = (y | y << 8) & 0x00FF00FF;
    y = (y | y << 4) & 0x0F0F0F0F;
    y = (y | y << 2) & 0x33333333;
    y = (y | y << 1) & 0x55555555;
    x | y << 1
}
