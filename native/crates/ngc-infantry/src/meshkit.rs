//! infantry/meshkit.js FIG path: authored smooth normals and ordered rigid-part triangles.
use ngc_core::{
    jsmath as m,
    jsutil::js_num_str,
    three::{Color, Euler, Matrix3, Matrix4, Quaternion, Vector2, Vector3},
};
use ngc_geo::{
    BufferAttribute, BufferGeometry,
    extrude::{ExtrudeOptions, extrude_geometry},
    path::Shape,
    primitives as p,
};
use std::{collections::HashMap, rc::Rc};
#[derive(Clone)]
pub enum PaintColor {
    Hex(u32),
    Function { f: Rc<dyn Fn(f64, f64, f64) -> u32>, surface: Option<[f64; 4]> },
}
impl From<u32> for PaintColor {
    fn from(v: u32) -> Self {
        Self::Hex(v)
    }
}
impl From<i32> for PaintColor {
    fn from(v: i32) -> Self {
        Self::Hex(v as u32)
    }
}
/// figurematerials.js surfacePaint: constant fallback colour with the source tagged physical surface role.
pub fn surface_paint(color: u32, role: &str) -> PaintColor {
    let role = match role {
        "fabric" => 0.0,
        "skin" => 1.0,
        "steel" => 2.0,
        "plastic" => 3.0,
        "rubber" => 4.0,
        "leather" => 5.0,
        "webbing" => 6.0,
        _ => -1.0,
    };
    PaintColor::Function { f: Rc::new(move |_, _, _| color), surface: Some([0.0, 0.1, 0.0, role]) }
}
/// Source figMat, default figure/detail tier; the named patch is a renderer contract, not shader execution.
pub fn fig_mat(role: &str, o: &serde_json::Value) -> ngc_geo::Material {
    let (rough, metal) = match role {
        "fabric" => (0.93, 0.0),
        "skin" => (0.58, 0.0),
        "steel" => (0.5, 0.22),
        "plastic" => (0.44, 0.0),
        "rubber" => (0.9, 0.0),
        "leather" => (0.72, 0.0),
        "webbing" => (0.86, 0.0),
        _ => (1.0, 0.0),
    };
    ngc_geo::Material {
        name: format!("RKfig/{role}"),
        vertex_colors: o["vertexColors"].as_bool().unwrap_or(true),
        roughness: o["roughness"].as_f64().unwrap_or(rough),
        metalness: o["metalness"].as_f64().unwrap_or(metal),
        emissive: Color::from_hex(o["emissive"].as_f64().unwrap_or(0.0)),
        patches: vec!["ngc-figure-surface-v1:2".into()],
        extra: vec![
            (
                "figureSurface".into(),
                serde_json::json!({"version":1,"tier":2,"role":role,"sharedTexture":true}).to_string(),
            ),
            ("figTex".into(), "ngc-figure-cotton-grain".into()),
            ("FIG_DETAIL_TIER".into(), "2".into()),
            (
                "defaultAttributeValues".into(),
                serde_json::json!({"figCoord":[0,0,0],"figSurface":[0,0,0,-1]}).to_string(),
            ),
        ],
        ..Default::default()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaintMode {
    World,
    Local,
    Vertex,
}
#[derive(Clone, Copy, Debug)]
pub enum Rotation {
    Euler([f64; 3]),
    Quaternion(Quaternion),
}
impl From<[f64; 3]> for Rotation {
    fn from(v: [f64; 3]) -> Self {
        Self::Euler(v)
    }
}
#[derive(Clone, Debug)]
pub struct Kit {
    /// Global Math.random draws from the source primitive / toNonIndexed constructors.
    pub source_uuid_draws: u64,
    pub pos: Vec<f64>,
    pub col: Vec<f64>,
    pub nor: Option<Vec<f64>>,
    pub surf: Vec<f64>,
}
impl Default for Kit {
    fn default() -> Self {
        Self::new(true)
    }
}
impl Kit {
    pub fn new(smooth: bool) -> Self {
        Self { source_uuid_draws: 0, pos: vec![], col: vec![], nor: smooth.then(Vec::new), surf: vec![] }
    }
    pub fn empty(&self) -> bool {
        self.pos.is_empty()
    }
    pub fn tris(&self) -> usize {
        self.pos.len() / 9
    }
    pub fn add(
        &mut self,
        mut geo: BufferGeometry,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        rot: Rotation,
        scale: Option<[f64; 3]>,
        paint: PaintMode,
    ) -> &mut Self {
        // Each add takes the freshly constructed source primitive. Indexed conversion constructs another geometry.
        self.source_uuid_draws += 4 + if geo.index.is_some() { 4 } else { 0 };
        if self.nor.is_some() && !geo.has_attribute("normal") {
            geo.compute_vertex_normals();
        }
        let g = if geo.index.is_some() { geo.to_non_indexed() } else { geo };
        let q = match rot {
            Rotation::Euler(r) => Quaternion::from_euler(Euler::xyz(r[0], r[1], r[2])),
            Rotation::Quaternion(q) => q,
        };
        let scale = scale.unwrap_or([1.0; 3]);
        let mat = Matrix4::compose(Vector3::new(pos[0], pos[1], pos[2]), q, Vector3::new(scale[0], scale[1], scale[2]));
        let p = g.position();
        let color = color.into();
        let (surface, constant) = match &color {
            PaintColor::Hex(h) => (None, Some(Color::from_hex(*h as f64))),
            PaintColor::Function { surface, .. } => (*surface, None),
        };
        let nm = Matrix3::get_normal_matrix(&mat);
        let normals = self.nor.as_ref().map(|_| g.attribute("normal").unwrap());
        let read = |i| Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
        let sample = |v: Vector3| match &color {
            PaintColor::Hex(h) => Color::from_hex(*h as f64),
            PaintColor::Function { f, .. } => Color::from_hex(f(v.x, v.y, v.z) as f64),
        };
        for i in (0..p.count()).step_by(3) {
            let (mut a, mut b, mut c) = (read(i), read(i + 1), read(i + 2));
            let mut cent = Vector3::ZERO;
            if constant.is_none() && paint == PaintMode::Local {
                cent = Vector3::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0, (a.z + b.z + c.z) / 3.0);
            }
            a = a.apply_matrix4(&mat);
            b = b.apply_matrix4(&mat);
            c = c.apply_matrix4(&mat);
            if constant.is_none() && paint != PaintMode::Local {
                cent = Vector3::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0, (a.z + b.z + c.z) / 3.0);
            }
            self.pos.extend([a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z]);
            for _ in 0..3 {
                self.surf.extend(surface.unwrap_or([0.0, 0.1, 0.0, -1.0]));
            }
            if let Some(n) = normals {
                for j in 0..3 {
                    let v = Vector3::new(n.get_x(i + j), n.get_y(i + j), n.get_z(i + j)).apply_matrix3(&nm).normalize();
                    self.nor.as_mut().unwrap().extend([v.x, v.y, v.z]);
                }
            }
            if constant.is_none() && paint == PaintMode::Vertex {
                for v in [a, b, c] {
                    let c = sample(v);
                    self.col.extend([c.r, c.g, c.b]);
                }
                continue;
            }
            let c = constant.unwrap_or_else(|| sample(cent));
            for _ in 0..3 {
                self.col.extend([c.r, c.g, c.b]);
            }
        }
        self
    }
    pub fn source_geometry_draws(&self) -> u64 {
        self.source_uuid_draws + 4 // Kit.geometry: new BufferGeometry
    }
    pub fn geometry(&self) -> BufferGeometry {
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&self.pos, 3));
        g.set_attribute("color", BufferAttribute::from_f64(&self.col, 3));
        g.set_attribute("figCoord", g.position().clone());
        g.set_attribute("figSurface", BufferAttribute::from_f64(&self.surf, 4));
        if let Some(n) = &self.nor {
            g.set_attribute("normal", BufferAttribute::from_f64(n, 3));
        } else {
            g.compute_vertex_normals();
        }
        g.compute_bounding_sphere();
        g
    }
    pub fn box_(
        &mut self,
        w: f64,
        h: f64,
        d: f64,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        rot: [f64; 3],
        seg: usize,
    ) -> &mut Self {
        self.add(
            p::box_geometry_with(p::BoxParams {
                width: w,
                height: h,
                depth: d,
                width_segments: seg as f64,
                height_segments: seg as f64,
                depth_segments: seg as f64,
            }),
            color,
            pos,
            rot.into(),
            None,
            PaintMode::World,
        )
    }
    pub fn cyl(
        &mut self,
        rt: f64,
        rb: f64,
        len: f64,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        axis: &str,
        seg: usize,
        rot: Option<[f64; 3]>,
        open: bool,
    ) -> &mut Self {
        let mut g = p::cylinder_geometry_with(p::CylinderParams {
            radius_top: rt,
            radius_bottom: rb,
            height: len,
            radial_segments: seg as f64,
            height_segments: 1.0,
            open_ended: open,
            ..Default::default()
        });
        if axis == "z" {
            g.rotate_x(std::f64::consts::PI / 2.0);
        } else if axis == "x" {
            g.rotate_z(-std::f64::consts::PI / 2.0);
        }
        self.add(g, color, pos, rot.unwrap_or([0.0; 3]).into(), None, PaintMode::World)
    }
    pub fn sphere(
        &mut self,
        r: f64,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        seg: usize,
        scale: Option<[f64; 3]>,
        rot: [f64; 3],
        phi: [f64; 2],
        theta: [f64; 2],
    ) -> &mut Self {
        let g = p::sphere_geometry_with(p::SphereParams {
            radius: r,
            width_segments: seg as f64,
            height_segments: m::max(4.0, m::to_int32(seg as f64 * 0.6) as f64),
            phi_start: phi[0],
            phi_length: phi[1],
            theta_start: theta[0],
            theta_length: theta[1],
        });
        self.add(g, color, pos, rot.into(), scale, PaintMode::World)
    }
    pub fn rbox(
        &mut self,
        w: f64,
        h: f64,
        d: f64,
        r: f64,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        rot: [f64; 3],
        c: usize,
        flat: usize,
    ) -> &mut Self {
        self.add(rounded_box(w, h, d, r, c, flat), color, pos, rot.into(), None, PaintMode::World)
    }
    pub fn ellip(
        &mut self,
        rx: f64,
        ry: f64,
        rz: f64,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        rot: [f64; 3],
        seg: usize,
    ) -> &mut Self {
        let mut g = p::sphere_geometry(1.0, seg as f64, m::max(5.0, m::to_int32(seg as f64 * 0.66) as f64));
        weld_normals(&mut g);
        self.add(g, color, pos, rot.into(), Some([rx, ry, rz]), PaintMode::World)
    }
    pub fn rod(
        &mut self,
        a: [f64; 3],
        b: [f64; 3],
        r: f64,
        color: impl Into<PaintColor>,
        round: bool,
        seg: usize,
    ) -> &mut Self {
        let a = Vector3::new(a[0], a[1], a[2]);
        let b = Vector3::new(b[0], b[1], b[2]);
        let d = b.sub(a);
        let len = d.length();
        let g =
            if round { p::cylinder_geometry(r, r, len, seg as f64) } else { p::box_geometry(r * 2.0, len, r * 2.0) };
        let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize());
        let mid = a.add(b).multiply_scalar(0.5);
        self.add(g, color, [mid.x, mid.y, mid.z], Rotation::Quaternion(q), None, PaintMode::World)
    }
    pub fn capsule(
        &mut self,
        a: [f64; 3],
        b: [f64; 3],
        ra: f64,
        rb: f64,
        color: impl Into<PaintColor>,
        seg: usize,
        squash: Option<[f64; 2]>,
        rings: usize,
        body: usize,
    ) -> &mut Self {
        let (g, q, mid, _) = capsule_geo(a, b, ra, rb, seg, rings, squash, body);
        self.add(g, color, mid, Rotation::Quaternion(q), None, PaintMode::World)
    }
    pub fn lathe(
        &mut self,
        points: &[Vector2],
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        axis: &str,
        seg: usize,
    ) -> &mut Self {
        let mut g = p::lathe_geometry(points, seg as f64, 0.0, std::f64::consts::TAU);
        if axis == "z" {
            g.rotate_x(std::f64::consts::PI / 2.0);
        } else if axis == "x" {
            g.rotate_z(-std::f64::consts::PI / 2.0);
        }
        if self.nor.is_some() {
            weld_normals(&mut g);
        }
        self.add(g, color, pos, [0.0; 3].into(), None, PaintMode::World)
    }
    pub fn prism(
        &mut self,
        profile: &[[f64; 2]],
        depth: f64,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        plane: &str,
        rot: [f64; 3],
        bevel: f64,
    ) -> &mut Self {
        self.source_uuid_draws += 4; // Shape.uuid
        let sh = Shape::from_points(&profile.iter().map(|p| Vector2::new(p[0], p[1])).collect::<Vec<_>>());
        let bv = bevel > 0.0 && self.nor.is_some();
        let core = if bv { m::max(0.0005, depth - 2.0 * bevel) } else { depth };
        let mut g = extrude_geometry(
            &[&sh],
            &ExtrudeOptions {
                depth: core,
                bevel_enabled: if bv { true } else { bevel > 0.0 },
                bevel_size: Some(bevel),
                bevel_thickness: bevel,
                bevel_offset: if bv { -bevel } else { 0.0 },
                bevel_segments: if bv { 2 } else { 1 },
                curve_segments: 4,
                ..Default::default()
            },
        );
        g.translate(0.0, 0.0, -core / 2.0);
        if plane == "zy" {
            g.apply_matrix4(&Matrix4::set(
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ));
        } else if plane == "xz" {
            g.apply_matrix4(&Matrix4::set(
                1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ));
        }
        if plane == "zy" || plane == "xz" {
            reverse_triangle_winding(&mut g);
        }
        if bv {
            crease_normals(&mut g, 0.5);
        }
        self.add(g, color, pos, rot.into(), None, PaintMode::World)
    }
    pub fn rslab(
        &mut self,
        w: f64,
        d: f64,
        h: f64,
        r: f64,
        color: impl Into<PaintColor>,
        pos: [f64; 3],
        rot: [f64; 3],
    ) -> &mut Self {
        self.prism(
            &round_poly(
                &[[-w / 2.0, -d / 2.0, r], [w / 2.0, -d / 2.0, r], [w / 2.0, d / 2.0, r], [-w / 2.0, d / 2.0, r]],
                4,
            ),
            h,
            color,
            pos,
            "xz",
            rot,
            0.0,
        )
    }
}
fn pkey(p: &BufferAttribute, i: usize) -> String {
    format!(
        "{},{},{}",
        js_num_str(m::round(p.get_x(i) * 1e5)),
        js_num_str(m::round(p.get_y(i) * 1e5)),
        js_num_str(m::round(p.get_z(i) * 1e5))
    )
}
pub fn weld_normals(g: &mut BufferGeometry) {
    if !g.has_attribute("normal") {
        g.compute_vertex_normals();
    }
    let p = g.position();
    let n = g.attribute("normal").unwrap();
    let mut entries = Vec::<([f64; 3], Vec<usize>)>::new();
    let mut map = HashMap::<String, usize>::new();
    for i in 0..p.count() {
        let k = pkey(p, i);
        if let Some(&j) = map.get(&k) {
            let (v, list) = &mut entries[j];
            v[0] += n.get_x(i);
            v[1] += n.get_y(i);
            v[2] += n.get_z(i);
            list.push(i);
        } else {
            map.insert(k, entries.len());
            entries.push(([n.get_x(i), n.get_y(i), n.get_z(i)], vec![i]));
        }
    }
    let n = g.attribute_mut("normal").unwrap();
    for (v, list) in entries {
        let l = m::hypot3(v[0], v[1], v[2]);
        let l = if l != 0.0 { l } else { 1.0 };
        for i in list {
            n.set_xyz(i, v[0] / l, v[1] / l, v[2] / l);
        }
    }
}
pub fn crease_normals(g: &mut BufferGeometry, cos: f64) {
    if g.index.is_some() {
        return;
    }
    g.compute_vertex_normals();
    let p = g.position();
    let n = g.attribute("normal").unwrap().clone();
    let mut lists = Vec::<Vec<usize>>::new();
    let mut map = HashMap::<String, usize>::new();
    for i in 0..p.count() {
        let k = pkey(p, i);
        let j = *map.entry(k).or_insert_with(|| {
            lists.push(vec![]);
            lists.len() - 1
        });
        lists[j].push(i);
    }
    let out = g.attribute_mut("normal").unwrap();
    for list in lists {
        for &i in &list {
            let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
            for &j in &list {
                let d = n.get_x(i) * n.get_x(j) + n.get_y(i) * n.get_y(j) + n.get_z(i) * n.get_z(j);
                if d >= cos {
                    x += n.get_x(j);
                    y += n.get_y(j);
                    z += n.get_z(j);
                }
            }
            let l = m::hypot3(x, y, z);
            let l = if l != 0.0 { l } else { 1.0 };
            out.set_xyz(i, x / l, y / l, z / l);
        }
    }
}
pub fn reverse_triangle_winding(g: &mut BufferGeometry) {
    if let Some(ix) = &mut g.index {
        for i in (0..ix.count()).step_by(3) {
            let a = ix.get_x(i + 1);
            let b = ix.get_x(i + 2);
            ix.array.set(i + 1, b);
            ix.array.set(i + 2, a);
        }
    } else {
        let names = g.attributes().map(|(n, _)| n.to_owned()).collect::<Vec<_>>();
        for n in names {
            let a = g.attribute_mut(&n).unwrap();
            let size = a.item_size;
            for i in (0..a.count()).step_by(3) {
                for j in 0..size {
                    let b = (i + 1) * size + j;
                    let c = (i + 2) * size + j;
                    let v = a.array.get(b);
                    a.array.set(b, a.array.get(c));
                    a.array.set(c, v);
                }
            }
        }
    }
}
pub fn round_poly(corners: &[[f64; 3]], seg: usize) -> Vec<[f64; 2]> {
    let mut out = vec![];
    let n = corners.len();
    for i in 0..n {
        let [px, py, _] = corners[(i + n - 1) % n];
        let [cx, cy, r] = corners[i];
        let [nx, ny, _] = corners[(i + 1) % n];
        let ax = px - cx;
        let ay = py - cy;
        let bx = nx - cx;
        let by = ny - cy;
        let la = m::hypot2(ax, ay);
        let lb = m::hypot2(bx, by);
        if r == 0.0 {
            out.push([cx, cy]);
            continue;
        }
        let ua = [ax / la, ay / la];
        let ub = [bx / lb, by / lb];
        let half = m::acos(m::max(-1.0, m::min(1.0, ua[0] * ub[0] + ua[1] * ub[1]))) / 2.0;
        let t = r / m::tan(half);
        let p0 = [cx + ua[0] * t, cy + ua[1] * t];
        let p1 = [cx + ub[0] * t, cy + ub[1] * t];
        for s in 0..=seg {
            let f = s as f64 / seg as f64;
            let q = [(1.0 - f) * (1.0 - f), 2.0 * f * (1.0 - f), f * f];
            out.push([q[0] * p0[0] + q[1] * cx + q[2] * p1[0], q[0] * p0[1] + q[1] * cy + q[2] * p1[1]]);
        }
    }
    out
}
pub fn rounded_box(w: f64, h: f64, d: f64, r: f64, c: usize, flat: usize) -> BufferGeometry {
    let hx = w / 2.0;
    let hy = h / 2.0;
    let hz = d / 2.0;
    let r = m::min(m::min(m::min(r, hx), hy), hz) * 0.999;
    let n = 2 * c + flat;
    let mut g = p::box_geometry_with(p::BoxParams {
        width: 2.0,
        height: 2.0,
        depth: 2.0,
        width_segments: n as f64,
        height_segments: n as f64,
        depth_segments: n as f64,
    });
    let p = g.position().clone();
    let normal = g.attribute("normal").unwrap().clone();
    let ex = hx - r;
    let ey = hy - r;
    let ez = hz - r;
    let remap = |u: f64, half: f64, e: f64| {
        let k = m::round((u + 1.0) / 2.0 * n as f64);
        if k <= c as f64 {
            return -half + r * (k / c as f64);
        }
        if k >= (n - c) as f64 {
            return e + r * ((k - (n - c) as f64) / c as f64);
        }
        -e + 2.0 * e * ((k - c as f64) / (n - 2 * c) as f64)
    };
    for i in 0..p.count() {
        let x = remap(p.get_x(i), hx, ex);
        let y = remap(p.get_y(i), hy, ey);
        let z = remap(p.get_z(i), hz, ez);
        let ix = m::max(-ex, m::min(ex, x));
        let iy = m::max(-ey, m::min(ey, y));
        let iz = m::max(-ez, m::min(ez, z));
        let (mut dx, mut dy, mut dz) = (x - ix, y - iy, z - iz);
        let l = m::hypot3(dx, dy, dz);
        if l < 1e-9 {
            dx = normal.get_x(i);
            dy = normal.get_y(i);
            dz = normal.get_z(i);
        } else {
            dx /= l;
            dy /= l;
            dz /= l;
        }
        g.attribute_mut("position").unwrap().set_xyz(i, ix + dx * r, iy + dy * r, iz + dz * r);
        g.attribute_mut("normal").unwrap().set_xyz(i, dx, dy, dz);
    }
    g
}
pub fn capsule_geo(
    a: [f64; 3],
    b: [f64; 3],
    ra: f64,
    rb: f64,
    seg: usize,
    rings: usize,
    squash: Option<[f64; 2]>,
    body: usize,
) -> (BufferGeometry, Quaternion, [f64; 3], f64) {
    let a = Vector3::new(a[0], a[1], a[2]);
    let b = Vector3::new(b[0], b[1], b[2]);
    let d = b.sub(a);
    let len = m::max(1e-4, d.length());
    let mut pts = vec![];
    let s = m::max(-0.95, m::min(0.95, (ra - rb) / len));
    let ph = m::asin(s);
    for i in 0..=rings {
        let t = -std::f64::consts::PI / 2.0 + (std::f64::consts::PI / 2.0 + ph) * (i as f64 / rings as f64);
        pts.push(Vector2::new(m::max(1e-5, ra * m::cos(t)), -len / 2.0 + ra * m::sin(t)));
    }
    let p0 = *pts.last().unwrap();
    let p1 = Vector2::new(rb * m::cos(ph), len / 2.0 + rb * m::sin(ph));
    for i in 1..body {
        pts.push(p0.lerp(p1, i as f64 / body as f64));
    }
    for i in 0..=rings {
        let t = ph + (std::f64::consts::PI / 2.0 - ph) * (i as f64 / rings as f64);
        pts.push(Vector2::new(m::max(1e-5, rb * m::cos(t)), len / 2.0 + rb * m::sin(t)));
    }
    let mut geo = p::lathe_geometry(&pts, seg as f64, 0.0, std::f64::consts::TAU);
    if let Some(s) = squash {
        geo.scale(s[0], 1.0, s[1]);
        geo.compute_vertex_normals();
    }
    weld_normals(&mut geo);
    let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize());
    (geo, q, [(a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (a.z + b.z) / 2.0], len)
}
/// Source noise3's float multiplication and int32 hash (not Math.imul).
pub fn noise3(x: f64, y: f64, z: f64) -> f64 {
    fn hash(x: f64, y: f64, z: f64) -> f64 {
        let h = m::to_int32(x * 374761393.0 + y * 668265263.0 + z * 2147483647.0);
        let h = (h ^ ((h as u32 >> 13) as i32)) as f64 * 1274126177.0;
        ((m::to_int32(h) ^ ((m::to_uint32(h) >> 16) as i32)) as u32) as f64 / 4294967296.0
    }
    let xi = x.floor();
    let yi = y.floor();
    let zi = z.floor();
    let xf = x - xi;
    let yf = y - yi;
    let zf = z - zi;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let w = zf * zf * (3.0 - 2.0 * zf);
    let mut r = 0.0;
    for i in 0..2 {
        for j in 0..2 {
            for k in 0..2 {
                r += hash(xi + i as f64, yi + j as f64, zi + k as f64)
                    * (if i != 0 { u } else { 1.0 - u })
                    * (if j != 0 { v } else { 1.0 - v })
                    * (if k != 0 { w } else { 1.0 - w });
            }
        }
    }
    r
}
pub fn vary_paint(base: u32, amount: f64, scale: f64) -> PaintColor {
    PaintColor::Function {
        f: Rc::new(move |x, y, z| {
            let (x, y, z) = (x / scale, y / scale, z / scale);
            let n = 0.65 * noise3(x, y, z) + 0.35 * noise3(x * 2.1 + 7.0, y * 2.1 + 3.0, z * 2.1 + 11.0);
            Color::from_hex(base as f64).multiply_scalar(1.0 - amount + 2.0 * amount * n).get_hex()
        }),
        surface: None,
    }
}
pub fn erdl_paint(scale: f64, seed: f64) -> PaintColor {
    fn fbm(x: f64, y: f64, z: f64) -> f64 {
        0.65 * noise3(x, y, z) + 0.35 * noise3(x * 2.1 + 7.0, y * 2.1 + 3.0, z * 2.1 + 11.0)
    }
    PaintColor::Function {
        f: Rc::new(move |x, y, z| {
            let n = fbm(x / scale + seed, y / scale * 0.8, z / scale);
            let m = fbm(x / scale * 1.3 + 40.0 + seed, y / scale * 1.1 + 9.0, z / scale * 1.3 + 3.0);
            if m > 0.66 {
                0x1d1f17
            } else if n > 0.6 {
                0x5a4a30
            } else if n < 0.38 {
                0x7d8a52
            } else {
                0x4c5a35
            }
        }),
        surface: Some([1.0, scale, seed, -1.0]),
    }
}
