//! three.js r170's curves: `Curve` (the base class: points, spaced points, arc lengths and their cache, tangents,
//! Frenet frames), `LineCurve` / `LineCurve3`, `QuadraticBezierCurve(3)`, `CubicBezierCurve(3)`, `EllipseCurve` /
//! `ArcCurve`, `SplineCurve`, `CatmullRomCurve3` (centripetal, chordal, catmullrom; open or closed), and the
//! interpolation helpers (`CatmullRom`, `QuadraticBezier`, `CubicBezier`, the cubic polynomial).
//!
//! A curve is a [`Curve<P>`] with `P` = `Vector2` or `Vector3` (three's 2D and 3D curves); the base-class methods are
//! the trait's provided methods, and a class that overrides one (LineCurve's `getPointAt`, CurvePath's `getPoints`)
//! overrides it here. The arc-length cache is kept as three keeps it (filled on the first length query, reused while
//! its length matches the division count, refreshed only by `update_arc_lengths`): a curve moved after a length query
//! answers with the stale lengths, as in three.

use ngc_core::jsmath as m;
use ngc_core::three::math_utils::clamp;
use ngc_core::three::{Matrix4, Vector2, Vector3};
use std::cell::{Cell, RefCell};

/// A curve point: `THREE.Vector2` or `THREE.Vector3`.
pub trait Point: Copy + PartialEq + std::fmt::Debug + 'static {
    const DIM: usize;
    fn from_comps(c: [f64; 3]) -> Self;
    fn comps(self) -> [f64; 3];
    fn add(self, v: Self) -> Self;
    fn sub(self, v: Self) -> Self;
    fn multiply_scalar(self, s: f64) -> Self;
    fn normalize(self) -> Self;
    fn distance_to(self, v: Self) -> f64;
    fn distance_to_squared(self, v: Self) -> f64;
    fn zero() -> Self {
        Self::from_comps([0.0; 3])
    }
}

impl Point for Vector2 {
    const DIM: usize = 2;
    fn from_comps(c: [f64; 3]) -> Self {
        Vector2::new(c[0], c[1])
    }
    fn comps(self) -> [f64; 3] {
        [self.x, self.y, 0.0]
    }
    fn add(self, v: Self) -> Self {
        Vector2::add(self, v)
    }
    fn sub(self, v: Self) -> Self {
        Vector2::sub(self, v)
    }
    fn multiply_scalar(self, s: f64) -> Self {
        Vector2::multiply_scalar(self, s)
    }
    fn normalize(self) -> Self {
        Vector2::normalize(self)
    }
    fn distance_to(self, v: Self) -> f64 {
        Vector2::distance_to(self, v)
    }
    fn distance_to_squared(self, v: Self) -> f64 {
        Vector2::distance_to_squared(self, v)
    }
}

impl Point for Vector3 {
    const DIM: usize = 3;
    fn from_comps(c: [f64; 3]) -> Self {
        Vector3::new(c[0], c[1], c[2])
    }
    fn comps(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
    fn add(self, v: Self) -> Self {
        Vector3::add(self, v)
    }
    fn sub(self, v: Self) -> Self {
        Vector3::sub(self, v)
    }
    fn multiply_scalar(self, s: f64) -> Self {
        Vector3::multiply_scalar(self, s)
    }
    fn normalize(self) -> Self {
        Vector3::normalize(self)
    }
    fn distance_to(self, v: Self) -> f64 {
        Vector3::distance_to(self, v)
    }
    fn distance_to_squared(self, v: Self) -> f64 {
        Vector3::distance_to_squared(self, v)
    }
}

/// What `CurvePath.getPoints` asks of a curve (`isEllipseCurve`, `isLineCurve`, `isSplineCurve`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveKind {
    Ellipse,
    Line,
    /// A spline through this many points.
    Spline(usize),
    Other,
}

/// The state every three curve carries: `arcLengthDivisions` (200) and the arc-length cache.
#[derive(Debug)]
pub struct CurveBase {
    pub arc_length_divisions: usize,
    cache_arc_lengths: RefCell<Option<Vec<f64>>>,
    needs_update: Cell<bool>,
}

impl Default for CurveBase {
    fn default() -> Self {
        CurveBase { arc_length_divisions: 200, cache_arc_lengths: RefCell::new(None), needs_update: Cell::new(false) }
    }
}

impl CurveBase {
    /// `needsUpdate = true` (the next `getLengths` recomputes).
    pub(crate) fn mark_needs_update(&self) {
        self.needs_update.set(true);
    }
}

impl Clone for CurveBase {
    /// `copy`: only `arcLengthDivisions` is copied; the clone starts without a cache.
    fn clone(&self) -> Self {
        CurveBase { arc_length_divisions: self.arc_length_divisions, ..Default::default() }
    }
}

/// `THREE.Curve`: the provided methods are the base class's.
pub trait Curve<P: Point> {
    /// `getPoint(t)`.
    fn get_point(&self, t: f64) -> P;
    fn base(&self) -> &CurveBase;
    fn kind(&self) -> CurveKind {
        CurveKind::Other
    }

    /// `getPointAt(u)`: the point at a fraction of the arc length.
    fn get_point_at(&self, u: f64) -> P {
        let t = self.get_u_to_t_mapping(u, None);
        self.get_point(t)
    }

    /// `getPoints(divisions = 5)`.
    fn get_points(&self, divisions: usize) -> Vec<P> {
        (0..=divisions).map(|d| self.get_point(d as f64 / divisions as f64)).collect()
    }

    /// `getSpacedPoints(divisions = 5)`.
    fn get_spaced_points(&self, divisions: usize) -> Vec<P> {
        (0..=divisions).map(|d| self.get_point_at(d as f64 / divisions as f64)).collect()
    }

    /// `getLength()`.
    fn get_length(&self) -> f64 {
        let l = self.get_lengths(self.base().arc_length_divisions);
        l[l.len() - 1]
    }

    /// `getLengths(divisions = arcLengthDivisions)`: cumulative chord lengths, cached.
    fn get_lengths(&self, divisions: usize) -> Vec<f64> {
        let b = self.base();
        if let Some(c) = b.cache_arc_lengths.borrow().as_ref()
            && c.len() == divisions + 1
            && !b.needs_update.get()
        {
            return c.clone();
        }
        b.needs_update.set(false);
        let mut cache = Vec::with_capacity(divisions + 1);
        let mut last = self.get_point(0.0);
        let mut sum = 0.0;
        cache.push(0.0);
        for p in 1..=divisions {
            let current = self.get_point(p as f64 / divisions as f64);
            sum += current.distance_to(last);
            cache.push(sum);
            last = current;
        }
        *b.cache_arc_lengths.borrow_mut() = Some(cache.clone());
        cache
    }

    /// `updateArcLengths()`.
    fn update_arc_lengths(&self) {
        self.base().needs_update.set(true);
        self.get_lengths(self.base().arc_length_divisions);
    }

    /// `getUtoTmapping(u, distance)`: a binary search in the arc lengths. `distance` is used when given and truthy.
    fn get_u_to_t_mapping(&self, u: f64, distance: Option<f64>) -> f64 {
        let n = self.get_lengths(self.base().arc_length_divisions);
        let r = n.len();
        let s = match distance {
            Some(d) if d != 0.0 && !d.is_nan() => d,
            _ => u * n[r - 1],
        };
        let (mut o, mut l): (isize, isize) = (0, r as isize - 1);
        while o <= l {
            let i = (o as f64 + (l - o) as f64 / 2.0).floor() as isize;
            let a = n[i as usize] - s;
            if a < 0.0 {
                o = i + 1;
            } else if a > 0.0 {
                l = i - 1;
            } else {
                l = i;
                break;
            }
        }
        let i = l as usize;
        if n[i] == s {
            return i as f64 / (r - 1) as f64;
        }
        let c = n[i];
        (i as f64 + (s - c) / (n[i + 1] - c)) / (r - 1) as f64
    }

    /// `getTangent(t)`: the normalised difference of the points 1e-4 either side (clamped to [0, 1]).
    fn get_tangent(&self, t: f64) -> P {
        let n = 1e-4;
        let mut i = t - n;
        let mut r = t + n;
        if i < 0.0 {
            i = 0.0;
        }
        if r > 1.0 {
            r = 1.0;
        }
        let s = self.get_point(i);
        let a = self.get_point(r);
        a.sub(s).normalize()
    }

    /// `getTangentAt(u)`.
    fn get_tangent_at(&self, u: f64) -> P {
        let t = self.get_u_to_t_mapping(u, None);
        self.get_tangent(t)
    }
}

/// Frenet frames along a 3D curve.
#[derive(Clone, Debug, PartialEq)]
pub struct FrenetFrames {
    pub tangents: Vec<Vector3>,
    pub normals: Vec<Vector3>,
    pub binormals: Vec<Vector3>,
}

/// `computeFrenetFrames(segments, closed)` (three's parallel-transport frames).
pub fn compute_frenet_frames(curve: &dyn Curve<Vector3>, segments: usize, closed: bool) -> FrenetFrames {
    let mut normal;
    let mut i: Vec<Vector3> = Vec::with_capacity(segments + 1); // tangents
    for e in 0..=segments {
        let u = e as f64 / segments as f64;
        i.push(curve.get_tangent_at(u));
    }
    let mut r: Vec<Vector3> = vec![Vector3::ZERO; segments + 1]; // normals
    let mut s: Vec<Vector3> = vec![Vector3::ZERO; segments + 1]; // binormals
    let mut l = f64::MAX;
    let c = i[0].x.abs();
    let h = i[0].y.abs();
    let u = i[0].z.abs();
    normal = Vector3::ZERO;
    if c <= l {
        l = c;
        normal = Vector3::new(1.0, 0.0, 0.0);
    }
    if h <= l {
        l = h;
        normal = Vector3::new(0.0, 1.0, 0.0);
    }
    if u <= l {
        normal = Vector3::new(0.0, 0.0, 1.0);
    }
    let mut a = Vector3::cross_vectors(i[0], normal).normalize(); // vec
    r[0] = Vector3::cross_vectors(i[0], a);
    s[0] = Vector3::cross_vectors(i[0], r[0]);
    for e in 1..=segments {
        r[e] = r[e - 1];
        s[e] = s[e - 1];
        a = Vector3::cross_vectors(i[e - 1], i[e]);
        if a.length() > f64::EPSILON {
            a = a.normalize();
            let t = m::acos(clamp(i[e - 1].dot(i[e]), -1.0, 1.0));
            r[e] = r[e].apply_matrix4(&Matrix4::make_rotation_axis(a, t));
        }
        s[e] = Vector3::cross_vectors(i[e], r[e]);
    }
    if closed {
        let mut e = m::acos(clamp(r[0].dot(r[segments]), -1.0, 1.0));
        e /= segments as f64;
        a = Vector3::cross_vectors(r[0], r[segments]);
        if i[0].dot(a) > 0.0 {
            e = -e;
        }
        for n in 1..=segments {
            r[n] = r[n].apply_matrix4(&Matrix4::make_rotation_axis(i[n], e * n as f64));
            s[n] = Vector3::cross_vectors(i[n], r[n]);
        }
    }
    FrenetFrames { tangents: i, normals: r, binormals: s }
}

// ------------------------------------------------------------------------------------------------ interpolations

/// `Interpolations.CatmullRom(t, p0, p1, p2, p3)`.
#[inline]
pub fn catmull_rom(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let v0 = 0.5 * (p2 - p0);
    let v1 = 0.5 * (p3 - p1);
    let t2 = t * t;
    (2.0 * p1 - 2.0 * p2 + v0 + v1) * (t * t2) + (-3.0 * p1 + 3.0 * p2 - 2.0 * v0 - v1) * t2 + v0 * t + p1
}

/// `Interpolations.QuadraticBezier(t, p0, p1, p2)`.
#[inline]
pub fn quadratic_bezier(t: f64, p0: f64, p1: f64, p2: f64) -> f64 {
    let k = 1.0 - t;
    k * k * p0 + 2.0 * (1.0 - t) * t * p1 + t * t * p2
}

/// `Interpolations.CubicBezier(t, p0, p1, p2, p3)`.
#[inline]
pub fn cubic_bezier(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let k = 1.0 - t;
    let k2 = 1.0 - t;
    k * k * k * p0 + 3.0 * k2 * k2 * t * p1 + 3.0 * (1.0 - t) * t * t * p2 + t * t * t * p3
}

/// three's `CubicPoly` (CatmullRomCurve3's per-axis polynomial).
#[derive(Clone, Copy, Debug, Default)]
struct CubicPoly {
    c0: f64,
    c1: f64,
    c2: f64,
    c3: f64,
}

impl CubicPoly {
    fn init(x0: f64, x1: f64, t0: f64, t1: f64) -> Self {
        CubicPoly { c0: x0, c1: t0, c2: -3.0 * x0 + 3.0 * x1 - 2.0 * t0 - t1, c3: 2.0 * x0 - 2.0 * x1 + t0 + t1 }
    }
    fn catmull_rom(x0: f64, x1: f64, x2: f64, x3: f64, tension: f64) -> Self {
        CubicPoly::init(x1, x2, tension * (x2 - x0), tension * (x3 - x1))
    }
    #[allow(clippy::many_single_char_names)]
    fn nonuniform(x0: f64, x1: f64, x2: f64, x3: f64, dt0: f64, dt1: f64, dt2: f64) -> Self {
        let mut t1 = (x1 - x0) / dt0 - (x2 - x0) / (dt0 + dt1) + (x2 - x1) / dt1;
        let mut t2 = (x2 - x1) / dt1 - (x3 - x1) / (dt1 + dt2) + (x3 - x2) / dt2;
        t1 *= dt1;
        t2 *= dt1;
        CubicPoly::init(x1, x2, t1, t2)
    }
    fn calc(&self, t: f64) -> f64 {
        let t2 = t * t;
        self.c0 + self.c1 * t + self.c2 * t2 + self.c3 * (t2 * t)
    }
}

// ------------------------------------------------------------------------------------------------ the curves

/// `LineCurve` (2D) / `LineCurve3` (3D).
#[derive(Clone, Debug)]
pub struct LineCurve<P: Point> {
    pub v1: P,
    pub v2: P,
    pub base: CurveBase,
}

impl<P: Point> LineCurve<P> {
    pub fn new(v1: P, v2: P) -> Self {
        LineCurve { v1, v2, base: CurveBase::default() }
    }
}

impl<P: Point> Curve<P> for LineCurve<P> {
    fn get_point(&self, t: f64) -> P {
        if t == 1.0 { self.v2 } else { self.v2.sub(self.v1).multiply_scalar(t).add(self.v1) }
    }
    fn base(&self) -> &CurveBase {
        &self.base
    }
    fn kind(&self) -> CurveKind {
        CurveKind::Line
    }
    fn get_point_at(&self, u: f64) -> P {
        self.get_point(u)
    }
    fn get_tangent(&self, _t: f64) -> P {
        self.v2.sub(self.v1).normalize()
    }
    fn get_tangent_at(&self, u: f64) -> P {
        self.get_tangent(u)
    }
}

/// `QuadraticBezierCurve` (2D) / `QuadraticBezierCurve3` (3D).
#[derive(Clone, Debug)]
pub struct QuadraticBezierCurve<P: Point> {
    pub v0: P,
    pub v1: P,
    pub v2: P,
    pub base: CurveBase,
}

impl<P: Point> QuadraticBezierCurve<P> {
    pub fn new(v0: P, v1: P, v2: P) -> Self {
        QuadraticBezierCurve { v0, v1, v2, base: CurveBase::default() }
    }
}

impl<P: Point> Curve<P> for QuadraticBezierCurve<P> {
    fn get_point(&self, t: f64) -> P {
        let (a, b, c) = (self.v0.comps(), self.v1.comps(), self.v2.comps());
        let mut o = [0.0; 3];
        for k in 0..P::DIM {
            o[k] = quadratic_bezier(t, a[k], b[k], c[k]);
        }
        P::from_comps(o)
    }
    fn base(&self) -> &CurveBase {
        &self.base
    }
}

/// `CubicBezierCurve` (2D) / `CubicBezierCurve3` (3D).
#[derive(Clone, Debug)]
pub struct CubicBezierCurve<P: Point> {
    pub v0: P,
    pub v1: P,
    pub v2: P,
    pub v3: P,
    pub base: CurveBase,
}

impl<P: Point> CubicBezierCurve<P> {
    pub fn new(v0: P, v1: P, v2: P, v3: P) -> Self {
        CubicBezierCurve { v0, v1, v2, v3, base: CurveBase::default() }
    }
}

impl<P: Point> Curve<P> for CubicBezierCurve<P> {
    fn get_point(&self, t: f64) -> P {
        let (a, b, c, d) = (self.v0.comps(), self.v1.comps(), self.v2.comps(), self.v3.comps());
        let mut o = [0.0; 3];
        for k in 0..P::DIM {
            o[k] = cubic_bezier(t, a[k], b[k], c[k], d[k]);
        }
        P::from_comps(o)
    }
    fn base(&self) -> &CurveBase {
        &self.base
    }
}

/// `EllipseCurve` (2D); `ArcCurve` is [`EllipseCurve::arc`].
#[derive(Clone, Debug)]
pub struct EllipseCurve {
    pub ax: f64,
    pub ay: f64,
    pub x_radius: f64,
    pub y_radius: f64,
    pub a_start_angle: f64,
    pub a_end_angle: f64,
    pub a_clockwise: bool,
    pub a_rotation: f64,
    pub base: CurveBase,
}

impl Default for EllipseCurve {
    fn default() -> Self {
        EllipseCurve::new(0.0, 0.0, 1.0, 1.0, 0.0, 2.0 * std::f64::consts::PI, false, 0.0)
    }
}

impl EllipseCurve {
    pub fn new(
        ax: f64,
        ay: f64,
        x_radius: f64,
        y_radius: f64,
        a_start_angle: f64,
        a_end_angle: f64,
        a_clockwise: bool,
        a_rotation: f64,
    ) -> Self {
        EllipseCurve {
            ax,
            ay,
            x_radius,
            y_radius,
            a_start_angle,
            a_end_angle,
            a_clockwise,
            a_rotation,
            base: CurveBase::default(),
        }
    }

    /// `new ArcCurve(aX, aY, aRadius, aStartAngle, aEndAngle, aClockwise)`.
    pub fn arc(ax: f64, ay: f64, radius: f64, start: f64, end: f64, clockwise: bool) -> Self {
        EllipseCurve::new(ax, ay, radius, radius, start, end, clockwise, 0.0)
    }
}

impl Curve<Vector2> for EllipseCurve {
    fn get_point(&self, t: f64) -> Vector2 {
        let i = 2.0 * std::f64::consts::PI;
        let mut r = self.a_end_angle - self.a_start_angle;
        let s = r.abs() < f64::EPSILON;
        while r < 0.0 {
            r += i;
        }
        while r > i {
            r -= i;
        }
        if r < f64::EPSILON {
            r = if s { 0.0 } else { i };
        }
        if self.a_clockwise && !s {
            if r == i {
                r = -i;
            } else {
                r -= i;
            }
        }
        let a = self.a_start_angle + t * r;
        let mut o = self.ax + self.x_radius * m::cos(a);
        let mut l = self.ay + self.y_radius * m::sin(a);
        if self.a_rotation != 0.0 {
            let tc = m::cos(self.a_rotation);
            let e = m::sin(self.a_rotation);
            let n = o - self.ax;
            let ii = l - self.ay;
            o = n * tc - ii * e + self.ax;
            l = n * e + ii * tc + self.ay;
        }
        Vector2::new(o, l)
    }
    fn base(&self) -> &CurveBase {
        &self.base
    }
    fn kind(&self) -> CurveKind {
        CurveKind::Ellipse
    }
}

/// `SplineCurve` (2D, Catmull-Rom through the points).
#[derive(Clone, Debug)]
pub struct SplineCurve {
    pub points: Vec<Vector2>,
    pub base: CurveBase,
}

impl SplineCurve {
    pub fn new(points: Vec<Vector2>) -> Self {
        SplineCurve { points, base: CurveBase::default() }
    }
}

impl Curve<Vector2> for SplineCurve {
    fn get_point(&self, t: f64) -> Vector2 {
        let i = &self.points;
        let len = i.len() as isize;
        let r = (len - 1) as f64 * t;
        let s = r.floor();
        let a = r - s;
        let s = s as isize;
        let o = i[if s == 0 { s } else { s - 1 } as usize];
        let l = i[s as usize];
        let c = i[if s > len - 2 { len - 1 } else { s + 1 } as usize];
        let h = i[if s > len - 3 { len - 1 } else { s + 2 } as usize];
        Vector2::new(catmull_rom(a, o.x, l.x, c.x, h.x), catmull_rom(a, o.y, l.y, c.y, h.y))
    }
    fn base(&self) -> &CurveBase {
        &self.base
    }
    fn kind(&self) -> CurveKind {
        CurveKind::Spline(self.points.len())
    }
}

/// `CatmullRomCurve3`'s `curveType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveType {
    Centripetal,
    Chordal,
    CatmullRom,
}

/// `CatmullRomCurve3(points, closed = false, curveType = 'centripetal', tension = 0.5)`.
#[derive(Clone, Debug)]
pub struct CatmullRomCurve3 {
    pub points: Vec<Vector3>,
    pub closed: bool,
    pub curve_type: CurveType,
    pub tension: f64,
    pub base: CurveBase,
}

impl CatmullRomCurve3 {
    pub fn new(points: Vec<Vector3>, closed: bool, curve_type: CurveType, tension: f64) -> Self {
        CatmullRomCurve3 { points, closed, curve_type, tension, base: CurveBase::default() }
    }
}

impl Curve<Vector3> for CatmullRomCurve3 {
    fn get_point(&self, t: f64) -> Vector3 {
        let i = &self.points;
        let r = i.len() as isize;
        let s = (r - if self.closed { 0 } else { 1 }) as f64 * t;
        let mut l = s.floor() as isize;
        let mut c = s - l as f64;
        let rem = |k: isize| k.rem_euclid(r) as usize; // (k % r) on the non-negative k three reaches
        if self.closed {
            l += if l > 0 { 0 } else { ((l.unsigned_abs() as f64 / r as f64).floor() as isize + 1) * r };
        } else if c == 0.0 && l == r - 1 {
            l = r - 2;
            c = 1.0;
        }
        // The two extrapolated end points share three's module-level scratch vector (`jh`): when both are needed (a
        // curve of two points) `p0` is the same object as `p3` and so takes its value. A three defect, carried.
        let a_scratch = !(self.closed || l > 0);
        let mut a = if a_scratch { i[0].sub(i[1]).add(i[0]) } else { i[rem(l - 1)] };
        let h = i[rem(l)];
        let u = i[rem(l + 1)];
        let o = if self.closed || l + 2 < r {
            i[rem(l + 2)]
        } else {
            let o = i[(r - 1) as usize].sub(i[(r - 2) as usize]).add(i[(r - 1) as usize]);
            if a_scratch {
                a = o;
            }
            o
        };
        let (px, py, pz) = match self.curve_type {
            CurveType::Centripetal | CurveType::Chordal => {
                let pw = if self.curve_type == CurveType::Chordal { 0.5 } else { 0.25 };
                let mut e = m::pow(a.distance_to_squared(h), pw);
                let mut n = m::pow(h.distance_to_squared(u), pw);
                let mut ii = m::pow(u.distance_to_squared(o), pw);
                if n < 1e-4 {
                    n = 1.0;
                }
                if e < 1e-4 {
                    e = n;
                }
                if ii < 1e-4 {
                    ii = n;
                }
                (
                    CubicPoly::nonuniform(a.x, h.x, u.x, o.x, e, n, ii),
                    CubicPoly::nonuniform(a.y, h.y, u.y, o.y, e, n, ii),
                    CubicPoly::nonuniform(a.z, h.z, u.z, o.z, e, n, ii),
                )
            }
            CurveType::CatmullRom => (
                CubicPoly::catmull_rom(a.x, h.x, u.x, o.x, self.tension),
                CubicPoly::catmull_rom(a.y, h.y, u.y, o.y, self.tension),
                CubicPoly::catmull_rom(a.z, h.z, u.z, o.z, self.tension),
            ),
        };
        Vector3::new(px.calc(c), py.calc(c), pz.calc(c))
    }
    fn base(&self) -> &CurveBase {
        &self.base
    }
}
