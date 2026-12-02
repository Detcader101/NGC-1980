//! `THREE.Raycaster.intersectObjects` against the meshes of a [`Model`] (three r170: `Ray`, `Mesh.raycast`,
//! `_computeIntersections`, `checkIntersection`), for model code that casts rays at its own skin (tomcatmodel.js
//! `conform`: markings projected onto the fuselage, nacelles, wings and fins). Only what that needs: the hit's distance
//! and point, nearest first (the uv / normal / face extras are not computed).
//!
//! `ngc_core::three` has no `Ray` (TODO(ngc-core): a `Ray` with its golden case); this is three's code line for line.

use ngc_core::three::{Matrix4, ObjId, Vector3};
use ngc_geo::{Box3, Model, Side, Sphere};

/// `THREE.Ray`
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vector3,
    pub direction: Vector3,
}

impl Ray {
    /// `at(t)`
    pub fn at(&self, t: f64) -> Vector3 {
        self.origin.add_scaled_vector(self.direction, t)
    }

    /// `recast(t)`
    pub fn recast(mut self, t: f64) -> Ray {
        self.origin = self.at(t);
        self
    }

    /// `applyMatrix4(m)`: the origin transformed, the direction turned (and normalised).
    pub fn apply_matrix4(mut self, m: &Matrix4) -> Ray {
        self.origin = self.origin.apply_matrix4(m);
        self.direction = self.direction.transform_direction(m);
        self
    }

    /// `intersectSphere(sphere, target)`
    pub fn intersect_sphere(&self, s: &Sphere) -> Option<Vector3> {
        let ki = s.center.sub(self.origin);
        let n = ki.dot(self.direction);
        let i = ki.dot(ki) - n * n;
        let r = s.radius * s.radius;
        if i > r {
            return None;
        }
        let sq = (r - i).sqrt();
        let a = n - sq;
        let o = n + sq;
        if o < 0.0 {
            None
        } else if a < 0.0 {
            Some(self.at(o))
        } else {
            Some(self.at(a))
        }
    }

    /// `intersectBox(box, target)`
    pub fn intersect_box(&self, b: &Box3) -> Option<Vector3> {
        let (mut n, mut i, r, s, a, o);
        let l = 1.0 / self.direction.x;
        let c = 1.0 / self.direction.y;
        let h = 1.0 / self.direction.z;
        let u = self.origin;
        if l >= 0.0 {
            n = (b.min.x - u.x) * l;
            i = (b.max.x - u.x) * l;
        } else {
            n = (b.max.x - u.x) * l;
            i = (b.min.x - u.x) * l;
        }
        if c >= 0.0 {
            r = (b.min.y - u.y) * c;
            s = (b.max.y - u.y) * c;
        } else {
            r = (b.max.y - u.y) * c;
            s = (b.min.y - u.y) * c;
        }
        if n > s || r > i {
            return None;
        }
        if r > n || n.is_nan() {
            n = r;
        }
        if s < i || i.is_nan() {
            i = s;
        }
        if h >= 0.0 {
            a = (b.min.z - u.z) * h;
            o = (b.max.z - u.z) * h;
        } else {
            a = (b.max.z - u.z) * h;
            o = (b.min.z - u.z) * h;
        }
        if n > o || a > i {
            return None;
        }
        if a > n || n.is_nan() {
            n = a;
        }
        if o < i || i.is_nan() {
            i = o;
        }
        if i < 0.0 {
            return None;
        }
        Some(self.at(if n >= 0.0 { n } else { i }))
    }

    /// `intersectTriangle(a, b, c, backfaceCulling, target)`
    pub fn intersect_triangle(&self, a: Vector3, b: Vector3, c: Vector3, backface_culling: bool) -> Option<Vector3> {
        let mut er = b.sub(a);
        let nr = c.sub(a);
        let ir = er.cross(nr);
        let mut dd_n = self.direction.dot(ir);
        let sign;
        if dd_n > 0.0 {
            if backface_culling {
                return None;
            }
            sign = 1.0;
        } else if dd_n < 0.0 {
            sign = -1.0;
            dd_n = -dd_n;
        } else {
            return None;
        }
        let tr = self.origin.sub(a);
        let dd_qx_e2 = sign * self.direction.dot(tr.cross(nr));
        if dd_qx_e2 < 0.0 {
            return None;
        }
        er = er.cross(tr);
        let dd_e1x_q = sign * self.direction.dot(er);
        if dd_e1x_q < 0.0 {
            return None;
        }
        if dd_qx_e2 + dd_e1x_q > dd_n {
            return None;
        }
        let qd_n = -sign * tr.dot(ir);
        if qd_n < 0.0 {
            return None;
        }
        Some(self.at(qd_n / dd_n))
    }
}

/// One intersection: distance from the ray's origin, the world point, the object.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub distance: f64,
    pub point: Vector3,
    pub object: ObjId,
}

/// `Mesh.raycast(raycaster, intersects)` for a mesh of the model (world matrices as last updated). The geometry's
/// bounding sphere is computed (and kept) when missing, as three does.
pub fn raycast_mesh(model: &mut Model, obj: ObjId, ray: &Ray, near: f64, far: f64, out: &mut Vec<Hit>) {
    let mw = model.graph[obj].matrix_world;
    let sides: Vec<Side> =
        model.mesh_materials(obj).iter().map(|k| model.material(k).expect("material").side).collect();
    let multi = model.material_arrays.iter().any(|(o, _)| *o == obj);
    let part = model.scene.meshes.get_mut(&obj).expect("a mesh");
    let g = &mut part.geometry;
    if g.bounding_sphere.is_none() {
        g.compute_bounding_sphere();
    }
    let sphere = g.bounding_sphere.unwrap().apply_matrix4(&mw);
    let rs = ray.recast(near);
    let contains = rs.origin.distance_to_squared(sphere.center) <= sphere.radius * sphere.radius;
    if !contains {
        let Some(hit_at) = rs.intersect_sphere(&sphere) else { return };
        if rs.origin.distance_to_squared(hit_at) > (far - near) * (far - near) {
            return;
        }
    }
    let inv = mw.invert();
    let local = ray.apply_matrix4(&inv);
    if let Some(bb) = &g.bounding_box
        && local.intersect_box(bb).is_none()
    {
        return;
    }
    let pos = g.position();
    let index = g.index_u32();
    let groups = g.groups.clone();
    let (ds, dc) = g.draw_range;
    let check = |side: Side, a: usize, b: usize, c: usize, out: &mut Vec<Hit>| {
        let (pa, pb, pc) = (pos.vec3(a), pos.vec3(b), pos.vec3(c));
        let p = if side == Side::Back {
            local.intersect_triangle(pc, pb, pa, true)
        } else {
            local.intersect_triangle(pa, pb, pc, side == Side::Front)
        };
        let Some(p) = p else { return };
        let w = p.apply_matrix4(&mw);
        let d = ray.origin.distance_to(w);
        if d < near || d > far {
            return;
        }
        out.push(Hit { distance: d, point: w, object: obj });
    };
    let count = match &index {
        Some(ix) => ix.len(),
        None => pos.count(),
    };
    let vtx = |k: usize| -> usize {
        match &index {
            Some(ix) => ix[k] as usize,
            None => k,
        }
    };
    if multi {
        for gr in &groups {
            let side = sides[gr.material_index];
            let start = (gr.start as f64).max(ds) as usize;
            let end = (count as f64).min(((gr.start + gr.count) as f64).min(ds + dc)) as usize;
            let mut r = start;
            while r < end {
                check(side, vtx(r), vtx(r + 1), vtx(r + 2), out);
                r += 3;
            }
        }
    } else {
        let start = ds.max(0.0) as usize;
        let end = (count as f64).min(ds + dc) as usize;
        let mut r = start;
        while r < end {
            check(sides[0], vtx(r), vtx(r + 1), vtx(r + 2), out);
            r += 3;
        }
    }
}

/// `raycaster.intersectObjects(objects, false)`: every hit, nearest first (a stable sort: ties keep the objects' and
/// the triangles' order).
pub fn intersect_objects(model: &mut Model, objects: &[ObjId], ray: &Ray, near: f64, far: f64) -> Vec<Hit> {
    let mut out = Vec::new();
    for &o in objects {
        raycast_mesh(model, o, ray, near, far, &mut out);
    }
    out.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));
    out
}
