//! infantry/handkit.js: third-person hand layout and its finite grip profiles.
use ngc_core::jsmath as m;
#[derive(Clone, Copy, Debug)]
pub struct GripFrame {
    pub centre: [f64; 3],
    pub axis: [f64; 3],
    pub palm: [f64; 3],
    pub radius: f64,
}
pub fn tp_grip_frame(profile: Option<&str>) -> GripFrame {
    let (centre, radius) = match profile {
        None | Some("palm") => ([0.0, -0.095, -0.030], 0.0185),
        Some("tube28") => ([0.0, -0.075, -0.041], 0.028),
        Some("tube41") => ([0.0, -0.075, -0.054], 0.041),
        Some(s) => panic!("Unknown TP grip profile: {s}"),
    };
    GripFrame { centre, axis: [1.0, 0.0, 0.0], palm: [0.0, 0.0, -1.0], radius }
}
pub trait HandSink {
    fn palm(&mut self, skin: u32);
    fn segment(&mut self, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64, skin: u32, seg: usize, rings: usize);
}
pub fn tp_hand(
    k: &mut dyn HandSink,
    side: &str,
    skin: u32,
    seg: usize,
    rings: usize,
    mut open: bool,
    mut profile: Option<&str>,
) {
    if profile == Some("palm") {
        open = true;
        profile = None;
    }
    let s = if side == "L" { -1.0 } else { 1.0 };
    k.palm(skin);
    if profile.is_some() && !open {
        let grip = tp_grip_frame(profile);
        let cy = grip.centre[1];
        let cz = grip.centre[2];
        for i in 0..4 {
            let x = s * (0.027 - i as f64 * 0.018) * -1.0;
            let f = [0.96, 1.0, 0.95, 0.82][i];
            let r = 0.0088 * if i == 3 { 0.9 } else { 1.0 };
            let rho = grip.radius + r * 1.06;
            let start = m::atan2(cy + 0.092, -0.002 - cz);
            let point = |angle: f64| [x, cy - rho * m::sin(angle), cz + rho * m::cos(angle)];
            let a = [x, -0.092, -0.002];
            let b = point(start + 0.035 * f / rho);
            let c = point(start + 0.063 * f / rho);
            k.segment(a, b, r * 1.05, r * 0.95, skin, seg, rings);
            k.segment(b, c, r * 0.92, r * 0.78, skin, seg, rings);
        }
        let t0 = [s * -0.036, -0.025, -0.008];
        let t1 = [s * -0.05, cy + grip.radius + 0.014, cz + grip.radius * 0.51];
        let t2 = [s * -0.03, cy + grip.radius + 0.008, cz - grip.radius * 0.46];
        k.segment(t0, t1, 0.013, 0.011, skin, seg, rings);
        k.segment(t1, t2, 0.0105, 0.0085, skin, seg, rings);
        return;
    }
    for i in 0..4 {
        let x = s * (0.027 - i as f64 * 0.018) * -1.0;
        let f = [0.96, 1.0, 0.95, 0.82][i];
        let r = 0.0088 * if i == 3 { 0.9 } else { 1.0 };
        let a = [x, -0.092, -0.002];
        let b = if open { [x, -0.13 * f, -0.012] } else { [x, -0.125 * f, -0.024] };
        let c = if open { [x * 1.02, -0.155 * f, -0.03] } else { [x, -0.115 * f, -0.05] };
        k.segment(a, b, r * 1.05, r * 0.95, skin, seg, rings);
        k.segment(b, c, r * 0.92, r * 0.78, skin, seg, rings);
    }
    let t0 = [s * -0.036, -0.025, -0.008];
    let t1 = [s * -0.05, -0.06, -0.026];
    let t2 = if open { [s * -0.052, -0.09, -0.034] } else { [s * -0.03, -0.085, -0.05] };
    k.segment(t0, t1, 0.013, 0.011, skin, seg, rings);
    k.segment(t1, t2, 0.0105, 0.0085, skin, seg, rings);
}
impl HandSink for crate::meshkit::Kit {
    fn palm(&mut self, skin: u32) {
        self.rbox(0.078, 0.09, 0.03, 0.011, skin, [0.0, -0.05, 0.002], [0.0; 3], 1, 1);
    }
    fn segment(&mut self, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64, skin: u32, seg: usize, rings: usize) {
        self.capsule(a, b, ra, rb, skin, seg, None, rings, 1);
    }
}
/// handkit.js fpHand on its source SdfHandRecorder target. Its skinPaint callback is intentionally ignored by that
/// recorder (only the numeric nail marker selects another material); no procedural paint is baked into the SDF.
pub fn fp_hand_sdf(k: &mut crate::humanfig::SdfHandRecorder<'_>, o: &serde_json::Value) -> ngc_core::three::Vector3 {
    fp_hand_sdf_recorded(k, o, None)
}
/// Source onFinger annotation, collected from actual recorder primitive ranges.
pub fn fp_hand_sdf_indexed(
    k: &mut crate::humanfig::SdfHandRecorder<'_>,
    o: &serde_json::Value,
) -> (ngc_core::three::Vector3, Vec<usize>) {
    let mut indices = vec![];
    let mut note = |finger: usize, start: usize, end: usize| {
        if finger == 0 {
            indices.extend(start..end);
        }
    };
    let wrist = fp_hand_sdf_recorded(k, o, Some(&mut note));
    (wrist, indices)
}
fn fp_hand_sdf_recorded(
    k: &mut crate::humanfig::SdfHandRecorder<'_>,
    o: &serde_json::Value,
    mut on_finger: Option<&mut dyn FnMut(usize, usize, usize)>,
) -> ngc_core::three::Vector3 {
    use ngc_core::three::Vector3;
    let s = if o["side"] == "L" { -1.0 } else { 1.0 };
    let grip = o["gripR"].as_f64().unwrap_or(0.017);
    let trigger = o["trigger"] == true;
    let open = o["open"] == true;
    let thumb = o["thumb"].as_str().unwrap_or("wrap");
    let p = |x: f64, y: f64, z: f64| [s * x, y, z];
    let fingers = if trigger { [0.046, 0.021, -0.001, -0.022] } else { [0.031, 0.01, -0.011, -0.031] };
    let scale = [0.96, 1.0, 0.95, 0.8];
    let rho0 = grip + 0.023;
    let rho = grip + 0.0085;
    let ang = |r: f64, th: f64| [r * m::cos(th), -r * m::sin(th)];
    for i in 0..4 {
        let finger_start = k.sdf.prims.len();
        let y = fingers[i];
        let f = scale[i];
        let r0 = 0.0098 * if i == 3 { 0.88 } else { 1.0 };
        let lp = 0.044 * f;
        let lm = 0.027 * f;
        let ld = 0.021 * f;
        let th0 = 0.38;
        let [mx, mz] = ang(rho0, th0);
        let a = [mx, y + 0.002, mz];
        let (b, c, d) = if open {
            let sp = (1.5 - i as f64) * 0.004;
            let b = [mx - 0.006, y + sp, mz - lp];
            let c = [b[0] - lm * 0.22, y + sp * 1.4, b[2] - lm * 0.96];
            let d = [c[0] - ld * 0.42, y + sp * 1.6, c[2] - ld * 0.88];
            (b, c, d)
        } else if trigger && i == 0 {
            ([0.018, y + 0.003, -0.046], [-0.004, y + 0.002, -0.054], [-0.014, y + 0.0, -0.04])
        } else {
            let mut th = th0;
            for _ in 0..60 {
                let [x, z] = ang(rho, th);
                if m::hypot2(x - mx, z - mz) >= lp {
                    break;
                }
                th += 0.04;
            }
            let [bx, bz] = ang(rho, th);
            let b = [bx, y, bz];
            let t2 = th + 2.0 * m::asin(m::min(1.0, lm / (2.0 * rho)));
            let [cx, cz] = ang(rho, t2);
            let c = [cx, y - 0.001, cz];
            let t3 = t2 + 2.0 * m::asin(m::min(1.0, ld / (2.0 * rho))) * 0.92;
            let [dx, dz] = ang(rho * 0.96, t3);
            (b, c, [dx, y - 0.002, dz])
        };
        let a = p(a[0], a[1], a[2]);
        let b = p(b[0], b[1], b[2]);
        let c = p(c[0], c[1], c[2]);
        let d = p(d[0], d[1], d[2]);
        k.capsule(a, b, r0 * 1.06, r0 * 0.96, 0);
        k.capsule(b, c, r0 * 0.94, r0 * 0.86, 0);
        k.capsule(c, d, r0 * 0.84, r0 * 0.74, 0);
        nail_sdf(
            k,
            c,
            d,
            if open {
                Vector3::new(s, 0.0, 0.0)
            } else if trigger && i == 0 {
                Vector3::new(0.0, 1.0, 0.0)
            } else {
                Vector3::new(d[0] + c[0], 0.0, d[2] + c[2]).normalize()
            },
            r0,
        );
        k.ellip([0.0105 * f, 0.0098, 0.0105], 0, p(mx + 0.003, y + 0.002, mz - 0.001), [0.0; 3]);
        if let Some(note) = on_finger.as_mut() {
            note(i, finger_start, k.sdf.prims.len());
        }
    }
    let top = fingers[0] + 0.012;
    let bot = fingers[3] - 0.011;
    let cy = (top + bot) / 2.0;
    k.rbox(0.024, top - bot - 0.006, 0.07, 0.0115, 0, p(grip + 0.014, cy, 0.03), [0.0, s * -0.12, 0.0]);
    k.ellip([0.0135, (top - bot) / 2.0 + 0.001, 0.05], 0, p(grip + 0.0175, cy, 0.028), [0.0, s * -0.16, 0.0]);
    k.ellip([0.022, 0.034, 0.03], 0, p(grip + 0.016, cy - 0.004, 0.072), [0.0; 3]);
    k.capsule(p(grip + 0.019, cy, 0.07), p(grip + 0.02, cy, 0.11), 0.026, 0.024, 0);
    let a = p(grip + 0.01, 0.024, 0.06);
    let (mut b, mut c, mut d) = if open {
        (p(grip + 0.002, top + 0.008, 0.026), p(grip - 0.006, top + 0.02, -0.004), p(grip - 0.012, top + 0.024, -0.026))
    } else {
        (
            p(grip * 0.55, top - 0.004, grip + 0.016),
            p(-grip * 0.75, top - 0.006, grip + 0.006),
            p(-(grip + 0.009), top - 0.008, -0.008),
        )
    };
    if !open && thumb == "m203" {
        b = p(0.027, 0.038, 0.033);
        c = p(0.005, 0.045, 0.011);
        d = p(-0.007, 0.047, 0.002);
    }
    if !open && thumb == "law" {
        b = p(0.035, 0.038, 0.040);
        c = p(0.012, 0.055, 0.015);
        d = p(-0.006, 0.060, 0.005);
    }
    k.ellip([0.016, 0.022, 0.03], 0, p(grip + 0.008, 0.026, 0.046), [0.5, 0.0, 0.0]);
    k.capsule(a, b, 0.0135, 0.012, 0);
    k.capsule(b, c, 0.0115, 0.0105, 0);
    k.capsule(c, d, 0.0102, 0.0088, 0);
    nail_sdf(k, c, d, if open { Vector3::new(0.0, 1.0, 0.0) } else { Vector3::new(-s, 0.4, 0.0).normalize() }, 0.011);
    Vector3::new(s * (grip + 0.02), cy, 0.105)
}
fn nail_sdf(
    k: &mut crate::humanfig::SdfHandRecorder<'_>,
    c: [f64; 3],
    d: [f64; 3],
    out: ngc_core::three::Vector3,
    r: f64,
) {
    use ngc_core::three::{Matrix4, Quaternion, Vector3};
    let y = Vector3::new(d[0] - c[0], d[1] - c[1], d[2] - c[2]).normalize();
    let z = out.add_scaled_vector(y, -out.dot(y)).normalize();
    let x = y.cross(z);
    let q = Quaternion::from_rotation_matrix(&Matrix4::make_basis(x, y, z));
    let pos = [
        c[0] * 0.28 + d[0] * 0.72 + z.x * r * 0.62,
        c[1] * 0.28 + d[1] * 0.72 + z.y * r * 0.62,
        c[2] * 0.28 + d[2] * 0.72 + z.z * r * 0.62,
    ];
    k.add_nail(pos, q, [r * 0.62, r * 0.55, r * 0.2]);
}
#[derive(Clone, Copy, Debug)]
pub struct SleeveOptions {
    pub seg: usize,
    pub rows: usize,
    pub folds: f64,
    pub seed: f64,
    pub cuff: bool,
}
impl Default for SleeveOptions {
    fn default() -> Self {
        Self { seg: 16, rows: 12, folds: 1.0, seed: 0.0, cuff: true }
    }
}
pub fn sleeve_geo(len: f64, r0: f64, r1: f64, o: SleeveOptions) -> ngc_geo::BufferGeometry {
    use ngc_geo::primitives::{CylinderParams, cylinder_geometry_with};
    let mut g = cylinder_geometry_with(CylinderParams {
        radius_top: r0,
        radius_bottom: r1,
        height: len,
        radial_segments: o.seg as f64,
        height_segments: o.rows as f64,
        open_ended: true,
        ..Default::default()
    });
    let p = g.attribute_mut("position").unwrap();
    for i in 0..p.count() {
        let x = p.get_x(i);
        let y = p.get_y(i);
        let z = p.get_z(i);
        let u = (y + len / 2.0) / len;
        let a = m::atan2(z, x);
        let ring = m::sin(u * 26.0 + o.seed) * 0.5 + 0.5;
        let near_end = m::exp(-u * 5.0);
        let near_joint = m::exp(-(1.0 - u) * 6.0);
        let mut d = o.folds
            * (0.07 * ring * (near_end + 0.6 * near_joint) * (0.6 + 0.4 * m::sin(a * 3.0 + o.seed * 2.0))
                + 0.035 * m::sin(a * 2.0 + u * 7.0 + o.seed) * (1.0 - near_end)
                + 0.02 * m::sin(a * 5.0 - u * 11.0 + o.seed * 3.0));
        if o.cuff && u < 0.12 {
            d += 0.05;
        }
        let k = 1.0 + d;
        let muscle = 1.0 + 0.08 * m::sin(std::f64::consts::PI * u);
        p.set_x(i, x * k * muscle);
        p.array.set(i * p.item_size + 2, z * k * (0.91 + 0.05 * u));
    }
    g.translate(0.0, -len / 2.0, 0.0);
    g.compute_vertex_normals();
    let n = g.attribute_mut("normal").unwrap();
    for r in 0..o.rows + 1 {
        let a = r * (o.seg + 1);
        let b = a + o.seg;
        let x = n.get_x(a) + n.get_x(b);
        let y = n.get_y(a) + n.get_y(b);
        let z = n.get_z(a) + n.get_z(b);
        let l = m::hypot3(x, y, z);
        let l = if l != 0.0 { l } else { 1.0 };
        n.set_xyz(a, x / l, y / l, z / l);
        n.set_xyz(b, x / l, y / l, z / l);
    }
    g
}
