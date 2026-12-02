//! `THREE.Box3`, `THREE.Triangle` and `THREE.Ray` (r170): the methods ported code measures with, line for line.
//!
//! Golden: `native/golden/core/geom.json` (exporter `tools/golden/core/geom.mjs`), test `tests/geom.rs`: every
//! method here gives three's bits.
//!
//! Two older copies exist from before this module: `ngc_geo::bounds::Box3` (a geometry's bounds, with more methods)
//! and `ngc_models_air::raycast::Ray` (rays against a model's meshes). They are not replaced here; new code that
//! needs a box, a triangle or a ray on its own should take these.

use super::Vector3;

/// `THREE.Box3`: an axis-aligned box. An empty box has `min` at plus infinity and `max` at minus infinity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub min: Vector3,
    pub max: Vector3,
}

impl Box3 {
    /// `new THREE.Box3()` / `makeEmpty()`
    pub const EMPTY: Box3 = Box3 {
        min: Vector3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY),
        max: Vector3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
    };

    /// `new THREE.Box3(min, max)`
    #[inline]
    pub const fn new(min: Vector3, max: Vector3) -> Self {
        Box3 { min, max }
    }

    /// `setFromPoints(points)`: the smallest box holding them all (empty for none).
    pub fn from_points(points: &[Vector3]) -> Self {
        points.iter().fold(Box3::EMPTY, |b, &p| b.expand_by_point(p))
    }

    /// `expandByPoint(point)`
    #[inline]
    pub fn expand_by_point(self, point: Vector3) -> Self {
        Box3 { min: self.min.min(point), max: self.max.max(point) }
    }

    /// `clampPoint(point, target)`: the point of the box nearest to `point`.
    #[inline]
    pub fn clamp_point(&self, point: Vector3) -> Vector3 {
        point.clamp(self.min, self.max)
    }

    /// `distanceToPoint(point)`: 0 inside.
    #[inline]
    pub fn distance_to_point(&self, point: Vector3) -> f64 {
        self.clamp_point(point).distance_to(point)
    }
}

/// `THREE.Triangle`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Triangle {
    pub a: Vector3,
    pub b: Vector3,
    pub c: Vector3,
}

impl Triangle {
    /// `new THREE.Triangle(a, b, c)`
    #[inline]
    pub const fn new(a: Vector3, b: Vector3, c: Vector3) -> Self {
        Triangle { a, b, c }
    }

    /// `closestPointToPoint(p, target)`: the point of the triangle nearest to `p` (Ericson, Real-Time Collision
    /// Detection 5.1.5: the corner, edge or face region `p` projects into).
    pub fn closest_point_to_point(&self, p: Vector3) -> Vector3 {
        let (a, b, c) = (self.a, self.b, self.c);
        let vab = b.sub(a);
        let vac = c.sub(a);
        let vap = p.sub(a);
        let d1 = vab.dot(vap);
        let d2 = vac.dot(vap);
        if d1 <= 0.0 && d2 <= 0.0 {
            // vertex region of A
            return a;
        }
        let vbp = p.sub(b);
        let d3 = vab.dot(vbp);
        let d4 = vac.dot(vbp);
        if d3 >= 0.0 && d4 <= d3 {
            // vertex region of B
            return b;
        }
        let vc = d1 * d4 - d3 * d2;
        if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            // edge region of AB
            let v = d1 / (d1 - d3);
            return a.add_scaled_vector(vab, v);
        }
        let vcp = p.sub(c);
        let d5 = vab.dot(vcp);
        let d6 = vac.dot(vcp);
        if d6 >= 0.0 && d5 <= d6 {
            // vertex region of C
            return c;
        }
        let vb = d5 * d2 - d1 * d6;
        if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            // edge region of AC
            let w = d2 / (d2 - d6);
            return a.add_scaled_vector(vac, w);
        }
        let va = d3 * d6 - d5 * d4;
        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
            // edge region of BC
            let vbc = c.sub(b);
            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
            return b.add_scaled_vector(vbc, w);
        }
        // face region
        let denom = 1.0 / (va + vb + vc);
        let v = vb * denom;
        let w = vc * denom;
        a.add_scaled_vector(vab, v).add_scaled_vector(vac, w)
    }
}

/// `THREE.Ray`: an origin and a direction (three assumes the direction normalised; nothing here normalises it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vector3,
    pub direction: Vector3,
}

impl Ray {
    /// `new THREE.Ray(origin, direction)`
    #[inline]
    pub const fn new(origin: Vector3, direction: Vector3) -> Self {
        Ray { origin, direction }
    }

    /// `at(t, target)`
    #[inline]
    pub fn at(&self, t: f64) -> Vector3 {
        self.origin.add_scaled_vector(self.direction, t)
    }

    /// `intersectBox(box, target)`: where the ray enters the box (or leaves it, from inside); `None` for a miss.
    /// (The slab test, with three's handling of a direction component of zero: 1 / 0 is an infinity, and a NaN
    /// from 0 * infinity gives way to the other axes.)
    pub fn intersect_box(&self, b: &Box3) -> Option<Vector3> {
        let invdirx = 1.0 / self.direction.x;
        let invdiry = 1.0 / self.direction.y;
        let invdirz = 1.0 / self.direction.z;
        let o = self.origin;
        let (mut tmin, mut tmax) = if invdirx >= 0.0 {
            ((b.min.x - o.x) * invdirx, (b.max.x - o.x) * invdirx)
        } else {
            ((b.max.x - o.x) * invdirx, (b.min.x - o.x) * invdirx)
        };
        let (tymin, tymax) = if invdiry >= 0.0 {
            ((b.min.y - o.y) * invdiry, (b.max.y - o.y) * invdiry)
        } else {
            ((b.max.y - o.y) * invdiry, (b.min.y - o.y) * invdiry)
        };
        if tmin > tymax || tymin > tmax {
            return None;
        }
        if tymin > tmin || tmin.is_nan() {
            tmin = tymin;
        }
        if tymax < tmax || tmax.is_nan() {
            tmax = tymax;
        }
        let (tzmin, tzmax) = if invdirz >= 0.0 {
            ((b.min.z - o.z) * invdirz, (b.max.z - o.z) * invdirz)
        } else {
            ((b.max.z - o.z) * invdirz, (b.min.z - o.z) * invdirz)
        };
        if tmin > tzmax || tzmin > tmax {
            return None;
        }
        if tzmin > tmin || tmin.is_nan() {
            tmin = tzmin;
        }
        if tzmax < tmax || tmax.is_nan() {
            tmax = tzmax;
        }
        // the point nearest the origin on the positive side
        if tmax < 0.0 {
            return None;
        }
        Some(self.at(if tmin >= 0.0 { tmin } else { tmax }))
    }

    /// `intersectsBox(box)`
    #[inline]
    pub fn intersects_box(&self, b: &Box3) -> bool {
        self.intersect_box(b).is_some()
    }

    /// `intersectTriangle(a, b, c, backfaceCulling, target)`: the point where the ray meets the triangle, `None`
    /// for a miss, a ray in the triangle's plane, or (with `backface_culling`) a triangle seen from behind.
    pub fn intersect_triangle(&self, a: Vector3, b: Vector3, c: Vector3, backface_culling: bool) -> Option<Vector3> {
        let edge1 = b.sub(a);
        let edge2 = c.sub(a);
        let normal = edge1.cross(edge2);
        // DdN = direction . normal; the sign says which side the ray comes from
        let mut ddn = self.direction.dot(normal);
        let sign;
        if ddn > 0.0 {
            if backface_culling {
                return None;
            }
            sign = 1.0;
        } else if ddn < 0.0 {
            sign = -1.0;
            ddn = -ddn;
        } else {
            return None;
        }
        let diff = self.origin.sub(a);
        let ddqxe2 = sign * self.direction.dot(diff.cross(edge2));
        // b1 < 0: no intersection
        if ddqxe2 < 0.0 {
            return None;
        }
        let dde1xq = sign * self.direction.dot(edge1.cross(diff));
        // b2 < 0: no intersection
        if dde1xq < 0.0 {
            return None;
        }
        // b1 + b2 > 1: no intersection
        if ddqxe2 + dde1xq > ddn {
            return None;
        }
        // the line meets the triangle: is it on the ray's side of the origin?
        let qdn = -sign * diff.dot(normal);
        if qdn < 0.0 {
            return None;
        }
        Some(self.at(qdn / ddn))
    }
}
