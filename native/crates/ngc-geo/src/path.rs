//! three.js r170's `CurvePath`, `Path`, `Shape` and `ShapeUtils`.
//!
//! A `Path` is a 2D `CurvePath` with a pen (`currentPoint`): `moveTo` moves the pen, every drawing call appends a
//! curve from the pen (`lineTo`, `quadraticCurveTo`, `bezierCurveTo`, `splineThru`, `arc` / `absarc`, `ellipse` /
//! `absellipse`, which first draws a line to the arc's start when the path already has curves and the pen is
//! elsewhere). A `Shape` is a `Path` with holes. `CurvePath.getPoints` samples each curve by its kind (an ellipse at
//! twice the divisions, a line at 1, a spline at divisions x points) and drops consecutive equal points.

use crate::curves::{
    CubicBezierCurve, Curve, CurveBase, CurveKind, EllipseCurve, LineCurve, Point, QuadraticBezierCurve, SplineCurve,
};
use ngc_core::three::Vector2;
use std::cell::RefCell;

/// `THREE.CurvePath`: a chain of curves.
pub struct CurvePath<P: Point> {
    pub curves: Vec<Box<dyn Curve<P>>>,
    pub auto_close: bool,
    base: CurveBase,
    cache_lengths: RefCell<Option<Vec<f64>>>,
}

impl<P: Point> Default for CurvePath<P> {
    fn default() -> Self {
        CurvePath {
            curves: Vec::new(),
            auto_close: false,
            base: CurveBase::default(),
            cache_lengths: RefCell::new(None),
        }
    }
}

impl<P: Point> CurvePath<P> {
    pub fn new() -> Self {
        Self::default()
    }

    /// `add(curve)`.
    pub fn add(&mut self, curve: Box<dyn Curve<P>>) {
        self.curves.push(curve);
    }

    /// `closePath()`: a line from the last curve's end to the first curve's start, unless they are equal.
    pub fn close_path(&mut self) -> &mut Self {
        let t = self.curves[0].get_point(0.0);
        let e = self.curves[self.curves.len() - 1].get_point(1.0);
        if t != e {
            self.curves.push(Box::new(LineCurve::new(e, t)));
        }
        self
    }

    /// `getPoint(t)`: `None` where three returns `null` (t past the end, NaN).
    pub fn get_point_opt(&self, t: f64) -> Option<P> {
        let n = t * self.get_length();
        let i = self.get_curve_lengths();
        for (r, &len) in i.iter().enumerate() {
            if len >= n {
                let d = len - n;
                let s = &self.curves[r];
                let a = s.get_length();
                let o = if a == 0.0 { 0.0 } else { 1.0 - d / a };
                return Some(s.get_point_at(o));
            }
        }
        None
    }

    /// `getCurveLengths()`: cumulative lengths of the curves, cached while the curve count is unchanged.
    pub fn get_curve_lengths(&self) -> Vec<f64> {
        if let Some(c) = self.cache_lengths.borrow().as_ref()
            && c.len() == self.curves.len()
        {
            return c.clone();
        }
        let mut t = Vec::with_capacity(self.curves.len());
        let mut e = 0.0;
        for c in &self.curves {
            e += c.get_length();
            t.push(e);
        }
        *self.cache_lengths.borrow_mut() = Some(t.clone());
        t
    }
}

impl<P: Point> Curve<P> for CurvePath<P> {
    fn get_point(&self, t: f64) -> P {
        self.get_point_opt(t).unwrap_or_else(|| panic!("CurvePath.getPoint({t}) is null in three"))
    }
    fn base(&self) -> &CurveBase {
        &self.base
    }
    fn get_length(&self) -> f64 {
        let t = self.get_curve_lengths();
        t[t.len() - 1]
    }
    /// `updateArcLengths()`: CurvePath's own (it drops the curve-length cache).
    fn update_arc_lengths(&self) {
        // three sets needsUpdate and drops cacheLengths; needsUpdate stays set until the next getLengths
        *self.cache_lengths.borrow_mut() = None;
        self.base.mark_needs_update();
        self.get_curve_lengths();
    }
    /// `getSpacedPoints(divisions = 40)`: the path's own (by `getPoint`, plus the first point again when autoClose).
    fn get_spaced_points(&self, divisions: usize) -> Vec<P> {
        let mut e: Vec<P> = (0..=divisions).map(|n| self.get_point(n as f64 / divisions as f64)).collect();
        if self.auto_close {
            e.push(e[0]);
        }
        e
    }
    /// `getPoints(divisions = 12)`.
    fn get_points(&self, divisions: usize) -> Vec<P> {
        let mut e: Vec<P> = Vec::new();
        let mut last: Option<P> = None;
        for s in &self.curves {
            let a = match s.kind() {
                CurveKind::Ellipse => 2 * divisions,
                CurveKind::Line => 1,
                CurveKind::Spline(n) => divisions * n,
                CurveKind::Other => divisions,
            };
            for i in s.get_points(a) {
                if last != Some(i) {
                    e.push(i);
                    last = Some(i);
                }
            }
        }
        if self.auto_close && e.len() > 1 && e[e.len() - 1] != e[0] {
            e.push(e[0]);
        }
        e
    }
}

/// `THREE.Path`.
#[derive(Default)]
pub struct Path {
    pub path: CurvePath<Vector2>,
    pub current_point: Vector2,
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    /// `new Path(points)`: `setFromPoints(points)`.
    pub fn from_points(points: &[Vector2]) -> Self {
        let mut p = Path::new();
        p.set_from_points(points);
        p
    }

    /// `setFromPoints(points)`: moveTo the first, lineTo the rest.
    pub fn set_from_points(&mut self, t: &[Vector2]) -> &mut Self {
        self.move_to(t[0].x, t[0].y);
        for p in &t[1..] {
            self.line_to(p.x, p.y);
        }
        self
    }

    pub fn move_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.current_point = Vector2::new(x, y);
        self
    }

    pub fn line_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.path.curves.push(Box::new(LineCurve::new(self.current_point, Vector2::new(x, y))));
        self.current_point = Vector2::new(x, y);
        self
    }

    pub fn quadratic_curve_to(&mut self, cpx: f64, cpy: f64, x: f64, y: f64) -> &mut Self {
        self.path.curves.push(Box::new(QuadraticBezierCurve::new(
            self.current_point,
            Vector2::new(cpx, cpy),
            Vector2::new(x, y),
        )));
        self.current_point = Vector2::new(x, y);
        self
    }

    pub fn bezier_curve_to(&mut self, a: f64, b: f64, c: f64, d: f64, x: f64, y: f64) -> &mut Self {
        self.path.curves.push(Box::new(CubicBezierCurve::new(
            self.current_point,
            Vector2::new(a, b),
            Vector2::new(c, d),
            Vector2::new(x, y),
        )));
        self.current_point = Vector2::new(x, y);
        self
    }

    /// `splineThru(points)`: a spline from the pen through the points.
    pub fn spline_thru(&mut self, pts: &[Vector2]) -> &mut Self {
        let mut e = vec![self.current_point];
        e.extend_from_slice(pts);
        self.path.curves.push(Box::new(SplineCurve::new(e)));
        self.current_point = pts[pts.len() - 1];
        self
    }

    /// `arc(aX, aY, aRadius, aStartAngle, aEndAngle, aClockwise)`: centre relative to the pen.
    pub fn arc(&mut self, ax: f64, ay: f64, r: f64, start: f64, end: f64, clockwise: bool) -> &mut Self {
        let (a, o) = (self.current_point.x, self.current_point.y);
        self.absarc(ax + a, ay + o, r, start, end, clockwise)
    }

    pub fn absarc(&mut self, ax: f64, ay: f64, r: f64, start: f64, end: f64, clockwise: bool) -> &mut Self {
        self.absellipse(ax, ay, r, r, start, end, clockwise, 0.0)
    }

    /// `ellipse(aX, aY, xRadius, yRadius, aStartAngle, aEndAngle, aClockwise, aRotation)`: centre relative to the pen.
    pub fn ellipse(
        &mut self,
        ax: f64,
        ay: f64,
        xr: f64,
        yr: f64,
        start: f64,
        end: f64,
        clockwise: bool,
        rotation: f64,
    ) -> &mut Self {
        let (l, c) = (self.current_point.x, self.current_point.y);
        self.absellipse(ax + l, ay + c, xr, yr, start, end, clockwise, rotation)
    }

    pub fn absellipse(
        &mut self,
        ax: f64,
        ay: f64,
        xr: f64,
        yr: f64,
        start: f64,
        end: f64,
        clockwise: bool,
        rotation: f64,
    ) -> &mut Self {
        let l = EllipseCurve::new(ax, ay, xr, yr, start, end, clockwise, rotation);
        if !self.path.curves.is_empty() {
            let t = l.get_point(0.0);
            if t != self.current_point {
                self.line_to(t.x, t.y);
            }
        }
        let c = l.get_point(1.0);
        self.path.curves.push(Box::new(l));
        self.current_point = c;
        self
    }

    /// `closePath()`.
    pub fn close_path(&mut self) -> &mut Self {
        self.path.close_path();
        self
    }
}

impl Curve<Vector2> for Path {
    fn get_point(&self, t: f64) -> Vector2 {
        self.path.get_point(t)
    }
    fn base(&self) -> &CurveBase {
        self.path.base()
    }
    fn get_length(&self) -> f64 {
        self.path.get_length()
    }
    fn update_arc_lengths(&self) {
        self.path.update_arc_lengths()
    }
    fn get_spaced_points(&self, divisions: usize) -> Vec<Vector2> {
        self.path.get_spaced_points(divisions)
    }
    fn get_points(&self, divisions: usize) -> Vec<Vector2> {
        self.path.get_points(divisions)
    }
}

/// `THREE.Shape`: a path with holes.
#[derive(Default)]
pub struct Shape {
    pub path: Path,
    pub holes: Vec<Path>,
}

/// `extractPoints(divisions)`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapePoints {
    pub shape: Vec<Vector2>,
    pub holes: Vec<Vec<Vector2>>,
}

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    /// `new Shape(points)`.
    pub fn from_points(points: &[Vector2]) -> Self {
        Shape { path: Path::from_points(points), holes: Vec::new() }
    }

    /// `getPointsHoles(divisions)`.
    pub fn get_points_holes(&self, divisions: usize) -> Vec<Vec<Vector2>> {
        self.holes.iter().map(|h| h.get_points(divisions)).collect()
    }

    /// `extractPoints(divisions)`.
    pub fn extract_points(&self, divisions: usize) -> ShapePoints {
        ShapePoints { shape: self.path.get_points(divisions), holes: self.get_points_holes(divisions) }
    }
}

impl std::ops::Deref for Shape {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl std::ops::DerefMut for Shape {
    fn deref_mut(&mut self) -> &mut Path {
        &mut self.path
    }
}

impl Curve<Vector2> for Shape {
    fn get_point(&self, t: f64) -> Vector2 {
        self.path.get_point(t)
    }
    fn base(&self) -> &CurveBase {
        self.path.base()
    }
    fn get_length(&self) -> f64 {
        self.path.get_length()
    }
    fn update_arc_lengths(&self) {
        self.path.update_arc_lengths()
    }
    fn get_spaced_points(&self, divisions: usize) -> Vec<Vector2> {
        self.path.get_spaced_points(divisions)
    }
    fn get_points(&self, divisions: usize) -> Vec<Vector2> {
        self.path.get_points(divisions)
    }
}

// ------------------------------------------------------------------------------------------------ ShapeUtils

/// `ShapeUtils.area(contour)`: the signed area (positive counter-clockwise).
pub fn area(t: &[Vector2]) -> f64 {
    let e = t.len();
    let mut n = 0.0;
    if e == 0 {
        return 0.5 * n;
    }
    let mut i = e - 1;
    for r in 0..e {
        n += t[i].x * t[r].y - t[r].x * t[i].y;
        i = r;
    }
    0.5 * n
}

/// `ShapeUtils.isClockWise(pts)`.
pub fn is_clock_wise(pts: &[Vector2]) -> bool {
    area(pts) < 0.0
}

/// `removeDupEndPts`: drop a last point equal to the first (more than two points).
fn remove_dup_end_pts(t: &mut Vec<Vector2>) {
    let e = t.len();
    if e > 2 && t[e - 1] == t[0] {
        t.pop();
    }
}

/// `ShapeUtils.triangulateShape(contour, holes)`: Earcut on the contour and holes; faces index the contour's points
/// then each hole's. Like three it **mutates its arguments** (a closing point equal to the first is popped from the
/// contour and from each hole), and the geometry generators use the shortened arrays afterwards.
pub fn triangulate_shape(contour: &mut Vec<Vector2>, holes: &mut [Vec<Vector2>]) -> Vec<[usize; 3]> {
    let mut vertices: Vec<f64> = Vec::new();
    let mut hole_indices: Vec<usize> = Vec::new();
    remove_dup_end_pts(contour);
    for p in contour.iter() {
        vertices.push(p.x);
        vertices.push(p.y);
    }
    let mut s = contour.len();
    for h in holes.iter_mut() {
        remove_dup_end_pts(h);
    }
    for h in holes.iter() {
        hole_indices.push(s);
        s += h.len();
        for p in h {
            vertices.push(p.x);
            vertices.push(p.y);
        }
    }
    let a = crate::earcut::triangulate(&vertices, &hole_indices, 2);
    a.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()
}
