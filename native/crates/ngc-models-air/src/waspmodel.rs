//! `game/js/units/air/rotary/waspmodel.js`: the RUNAWAY's RW-3 WASP ducted-fan attack drone as data. The body is the
//! shroud (a lathed lens-section ceramic disc round two counter-rotating fans behind a stator grille), crossed exit
//! vanes, a spine reaching forward-left to the sensor cluster (eight lenses with pinpoints of light, moving in
//! saccades), the two-segment sting under the disc with its emitter, three folding legs. No LOD (the JS gives it none).

use crate::meshkit as k;
use crate::rotarykit::{
    BOpts, Bucket, b_mat, box_g, clamp, cyl_y, flash_mesh, group, m_mat, rod_g, rot, set_rot, sph, sph_g,
};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector2, Vector3};
use ngc_geo::gamemats::{DETAIL_RW, DetailSpec, Opts, Rk};
use ngc_geo::primitives::{
    CylinderParams, cone_geometry, cylinder_geometry_with, lathe_geometry, octahedron_geometry, torus_geometry,
};
use ngc_geo::{Model, Side};
use std::f64::consts::PI;

/// `WASPM`
pub mod waspm {
    pub const FEET: f64 = -0.95;
    pub const R_IN: f64 = 0.76;
    pub const R_OUT: f64 = 1.25;
}

/// `MUZZLE`: the emitter's place for the war's shots (local).
pub const MUZZLE: [f64; 3] = [0.18, -0.92, 0.0];

/// A leg (`parts.legs[i]`): the hip group, the knee, the shin.
#[derive(Clone, Copy, Debug)]
pub struct Leg {
    pub l: ObjId,
    pub knee: ObjId,
    pub shin: ObjId,
}

/// What `animate(S, dt, time)` reads (`S = {}`: every field absent).
#[derive(Clone, Debug, Default)]
pub struct WaspLook {
    /// `S.fan`: the fans' share of full power (`?? 0.6`; `ngc_sim::RotaryView::rotor` is the WASP's thrust share)
    pub fan: Option<f64>,
    /// `S.pitch`, `S.roll`: the vane commands (-1..1)
    pub pitch: Option<f64>,
    pub roll: Option<f64>,
    /// `S.aim`: the target's direction (world; ignored under 0.1 m)
    pub aim: Option<Vector3>,
    pub firing: bool,
    /// `S.gear`: legs 0 folded .. 1 down
    pub gear: Option<f64>,
    /// `S.alert`: 0..1, the eyes burn brighter
    pub alert: Option<f64>,
}

/// `buildWaspMesh()`'s result.
pub struct Wasp {
    pub model: Model,
    pub fans: [ObjId; 2],
    pub vanes_pitch: Vec<ObjId>,
    pub vanes_roll: Vec<ObjId>,
    pub head: ObjId,
    pub sting: ObjId,
    pub seg1: ObjId,
    pub elbow: ObjId,
    pub seg2: ObjId,
    pub emitter: ObjId,
    pub flash: ObjId,
    pub legs: [Leg; 3],
    pub pins: Vec<ObjId>,
    pub pin_m: String,
    pub seam_m: String,
    pub cyan_m: String,
    /// the animation's state (`psi, hy, hp, sy, sx, sacc, tY, tP`)
    pub psi: f64,
    pub hy: f64,
    pub hp: f64,
    pub sy: f64,
    pub sx: f64,
    pub sacc: f64,
    pub t_y: f64,
    pub t_p: f64,
}

/// `buildWaspMesh()`. `random` is the game's `Math.random` (the build's own `animate({})` draws the first saccade).
pub fn build_wasp_mesh(random: &mut dyn FnMut() -> f64) -> Wasp {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "wasp".into();
    let cer = |r: Option<&'static str>, d: DetailSpec| Opts {
        shininess: Some(4.0),
        rk: Rk::Spec { role: r, detail: d },
        ..Opts::default()
    };
    let ceramic_m = m_mat(&mut md, 0xe9e7e0, &cer(Some("ceramic"), DetailSpec::Preset(DETAIL_RW)));
    let ceramic2_m = m_mat(&mut md, 0xcfcdc5, &cer(Some("ceramic"), DetailSpec::Preset(DETAIL_RW)));
    let comp_o = Opts { shininess: Some(26.0), rk: Rk::Role("ceramic"), ..Opts::default() };
    let comp_m = m_mat(&mut md, 0x1d2023, &comp_o);
    let comp2_m = m_mat(&mut md, 0x2c3034, &comp_o);
    let lens_m = m_mat(&mut md, 0x07080a, &Opts { shininess: Some(120.0), rk: Rk::Role("lamp"), ..Opts::default() });
    let seam_m = b_mat(&mut md, 0xd8fbff, BOpts::default());
    let cyan_m = b_mat(&mut md, 0x7ff6ff, BOpts::default());
    let pin_m = b_mat(&mut md, 0xbff9ff, BOpts::default());
    let mut body = Bucket::new();

    // ---- the disc: a lathed lens section, the duct bore, seams, panel breaks, the grille, the fans
    let prof: [[f64; 2]; 13] = [
        [0.76, -0.3],
        [0.78, -0.1],
        [0.77, 0.12],
        [0.82, 0.22],
        [0.95, 0.26],
        [1.1, 0.2],
        [1.22, 0.07],
        [1.27, 0.0],
        [1.22, -0.07],
        [1.08, -0.16],
        [0.92, -0.26],
        [0.8, -0.32],
        [0.76, -0.3],
    ];
    let pts: Vec<Vector2> = prof.iter().rev().map(|&[r, y]| Vector2::new(r, y)).collect();
    k::mesh(&mut md, lathe_geometry(&pts, 48.0, 0.0, PI * 2.0), &ceramic_m, g, "shroud");
    let mut bore = cylinder_geometry_with(CylinderParams {
        radius_top: 0.765,
        radius_bottom: 0.765,
        height: 0.44,
        radial_segments: 48.0,
        height_segments: 1.0,
        open_ended: true,
        ..Default::default()
    });
    bore.translate(0.0, -0.06, 0.0);
    let bore_m = m_mat(&mut md, 0x121416, &Opts { side: Some(Side::Back), ..Opts::default() });
    k::mesh(&mut md, bore, &bore_m, g, "bore");
    let mut rim = torus_geometry(1.27, 0.008, 3.0, 64.0, PI * 2.0);
    rim.rotate_x(PI / 2.0);
    k::mesh(&mut md, rim, &seam_m, g, "rimSeam");
    let mut lip = torus_geometry(0.97, 0.01, 3.0, 48.0, PI * 2.0);
    lip.rotate_x(PI / 2.0);
    lip.translate(0.0, 0.255, 0.0);
    k::mesh(&mut md, lip, &cyan_m, g, "lipSeam");
    for a in [0.3, 1.1, 1.45, 2.6, 3.9, 4.25, 5.5] {
        let mut p = box_g(0.012, 0.06, 0.42, 0.0, 0.0, 0.0);
        p.rotate_y(-a);
        p.translate(m::cos(a) * 1.0, 0.205, m::sin(a) * 1.0);
        body.add(p, &comp_m);
    }
    let mut plate = cylinder_geometry_with(CylinderParams {
        radius_top: 1.05,
        radius_bottom: 0.9,
        height: 0.06,
        radial_segments: 40.0,
        height_segments: 1.0,
        open_ended: false,
        theta_start: 0.4,
        theta_length: 4.2,
    });
    plate.translate(0.0, -0.3, 0.0);
    body.add(plate, &comp2_m);
    for kk in 0..18 {
        let mut b = box_g(1.52, 0.012, 0.022, 0.0, 0.13, 0.0);
        b.rotate_y(kk as f64 / 18.0 * PI);
        body.add(b, &comp_m);
    }
    let mut fans = [g; 2];
    for (i, y) in [0.06, -0.1].into_iter().enumerate() {
        let f = group(&mut md, g, "fan", 0.0, y, 0.0);
        let mut fb = Bucket::new();
        for kk in 0..9 {
            let mut b = box_g(0.62, 0.02, 0.12, 0.42, 0.0, 0.0);
            b.rotate_x(if i > 0 { -0.42 } else { 0.42 });
            b.rotate_y(kk as f64 / 9.0 * PI * 2.0);
            // (a new material per blade, as the JS makes one: nine meshes per fan)
            let bm = m_mat(&mut md, 0x2f3337, &Opts { shininess: Some(40.0), ..Opts::default() });
            fb.add(b, &bm);
        }
        fb.flush(&mut md, f, "blades");
        fans[i] = f;
    }
    let mut hubc = cyl_y(0.17, 0.2, 0.42, 14.0, false);
    hubc.translate(0.0, -0.04, 0.0);
    body.add(hubc, &comp_m);
    body.add(sph_g(0.17, 0.0, 0.17, 0.0, 1.0, 0.5, 1.0, 12.0, 6.0), &ceramic2_m);
    // exit vanes: two stages, crossed
    let mut vanes_pitch = Vec::new();
    let mut vanes_roll = Vec::new();
    for (ax_x, y) in [(true, -0.36), (false, -0.44)] {
        for o in [-0.4, -0.13, 0.13, 0.4] {
            let v = group(&mut md, g, "vane", if ax_x { 0.0 } else { o }, y, if ax_x { o } else { 0.0 });
            let lv = 2.0 * (0.74 * 0.74 - o * o).sqrt(); // (Math.sqrt: IEEE, exact)
            k::mesh(
                &mut md,
                box_g(if ax_x { lv } else { 0.02 }, 0.1, if ax_x { 0.02 } else { lv }, 0.0, 0.0, 0.0),
                &comp_m,
                v,
                "",
            );
            if ax_x { vanes_pitch.push(v) } else { vanes_roll.push(v) }
        }
    }

    // ---- the spine and the sensor cluster (forward-left, off-centre)
    let spine_a: f64 = -2.2;
    let (rim_x, rim_z) = (m::cos(spine_a) * 1.2, m::sin(spine_a) * 1.2);
    {
        let sp = [[rim_x, 0.02, rim_z], [-0.95, 0.06, -1.55], [-0.78, 0.1, -2.05]];
        body.add(rod_g(sp[0], sp[1], 0.16, 6.0), &comp2_m);
        body.add(rod_g(sp[1], sp[2], 0.12, 6.0), &comp_m);
        let mut sl = box_g(0.03, 0.02, 0.9, 0.0, 0.0, 0.0);
        sl.translate(-0.98, 0.15, -1.6);
        sl.rotate_y(0.0);
        body.add(sl, &seam_m);
    }
    let head = group(&mut md, g, "sensors", -0.78, 0.1, -2.12);
    {
        let mut hb = Bucket::new();
        let mut oc = octahedron_geometry(0.2, 0);
        oc.scale(1.0, 0.75, 1.3);
        hb.add(oc, &comp_m);
        let mut bx = box_g(0.22, 0.05, 0.22, 0.0, 0.12, 0.05);
        bx.rotate_y(0.6);
        hb.add(bx, &ceramic_m);
        hb.flush(&mut md, head, "sensorHousing");
    }
    const EYES: [[f64; 4]; 8] = [
        [0.0, 0.02, -0.24, 0.07],
        [0.1, 0.07, -0.2, 0.045],
        [-0.1, 0.06, -0.21, 0.04],
        [0.06, -0.06, -0.21, 0.035],
        [-0.07, -0.05, -0.2, 0.03],
        [0.14, -0.01, -0.15, 0.025],
        [-0.14, 0.0, -0.15, 0.022],
        [0.0, 0.11, -0.16, 0.02],
    ];
    let mut pins = Vec::new();
    for [x, y, z, r] in EYES {
        k::mesh(&mut md, sph_g(r, x, y, z, 1.0, 1.0, 0.7, 10.0, 6.0), &lens_m, head, "eye");
        pins.push(k::mesh(
            &mut md,
            sph_g(r * 0.22, x, y + r * 0.25, z - r * 0.62, 1.0, 1.0, 1.0, 5.0, 3.0),
            &pin_m,
            head,
            "pin",
        ));
    }
    let mut ant = cone_geometry(0.02, 1.3, 4.0);
    ant.rotate_x(PI / 2.0 - 0.2);
    ant.translate(1.12, 0.15, 1.05);
    body.add(ant, &comp_m);
    let mut ab = box_g(0.02, 0.12, 0.5, 1.06, 0.03, 0.75);
    ab.rotate_y(-0.4);
    body.add(ab, &comp2_m);

    // ---- the sting: a two-segment arm under the disc, the emitter at its tip
    let sting = group(&mut md, g, "sting", 0.18, -0.36, 0.55);
    let seg1 = group(&mut md, sting, "seg1", 0.0, 0.0, 0.0);
    let elbow = group(&mut md, seg1, "elbow", 0.0, 0.0, 0.75);
    let seg2 = group(&mut md, elbow, "seg2", 0.0, 0.0, 0.0);
    {
        let mut s1 = Bucket::new();
        let mut oc = octahedron_geometry(0.09, 0);
        oc.scale(1.0, 1.0, 5.0);
        oc.translate(0.0, 0.0, 0.36);
        s1.add(oc, &comp_m);
        s1.add(sph(0.07, 0.0, 0.0, 0.0), &comp2_m);
        s1.flush(&mut md, seg1, "seg1Parts");
    }
    {
        let mut s2 = Bucket::new();
        let mut oc = octahedron_geometry(0.08, 0);
        oc.scale(1.0, 1.0, 6.5);
        oc.translate(0.0, 0.0, -0.45);
        s2.add(oc, &comp_m);
        s2.add(box_g(0.1, 0.02, 0.4, 0.0, 0.06, -0.4), &ceramic2_m);
        s2.add(sph(0.06, 0.0, 0.0, 0.0), &comp2_m);
        s2.flush(&mut md, seg2, "seg2Parts");
    }
    let emitter = k::mesh(&mut md, sph_g(0.05, 0.0, 0.0, -0.98, 1.0, 1.0, 1.0, 8.0, 5.0), &cyan_m, seg2, "emitter");
    let flash = flash_mesh(&mut md, 0xdffcff, 0.3, 0.8, 0.0, -1.35, seg2, "pulseFlash");

    // ---- legs: three thin two-jointed legs
    let mut legs = [Leg { l: g, knee: g, shin: g }; 3];
    for (i, a) in [-1.6, 0.35, 2.4].into_iter().enumerate() {
        let l = group(&mut md, g, "leg", m::cos(a) * 0.95, -0.24, m::sin(a) * 0.95);
        rot(&mut md, l, |e| e.y = -a - PI / 2.0);
        let knee = group(&mut md, l, "knee", 0.0, 0.0, 0.0);
        let mut lb = Bucket::new();
        lb.add(rod_g([0.0, 0.0, 0.0], [0.0, -0.05, 0.45], 0.035, 4.0), &comp_m);
        lb.flush(&mut md, knee, "thigh");
        let shin = group(&mut md, knee, "shin", 0.0, -0.05, 0.45);
        let mut sb = Bucket::new();
        sb.add(rod_g([0.0, 0.0, 0.0], [0.0, -0.66, 0.05], 0.025, 4.0), &comp_m);
        sb.add(sph(0.035, 0.0, -0.67, 0.05), &ceramic2_m);
        sb.flush(&mut md, shin, "shinParts");
        legs[i] = Leg { l, knee, shin };
    }
    body.flush(&mut md, g, "airframe");
    let mut w = Wasp {
        model: md,
        fans,
        vanes_pitch,
        vanes_roll,
        head,
        sting,
        seg1,
        elbow,
        seg2,
        emitter,
        flash,
        legs,
        pins,
        pin_m,
        seam_m,
        cyan_m,
        psi: 0.0,
        hy: 0.0,
        hp: 0.0,
        sy: 0.0,
        sx: 0.0,
        sacc: 0.0,
        t_y: 0.0,
        t_p: 0.0,
    };
    w.animate(&WaspLook::default(), 0.0, 0.0, random);
    w
}

impl Wasp {
    /// `animate(S = {}, dt = 0, time = 0)`; `random` is the game's `Math.random` (the saccades).
    pub fn animate(&mut self, s: &WaspLook, dt: f64, time: f64, random: &mut dyn FnMut() -> f64) {
        let md = &mut self.model;
        let fan = s.fan.unwrap_or(0.6);
        self.psi += fan * 95.0 * dt;
        let psi = self.psi;
        rot(md, self.fans[0], |e| e.y = psi);
        rot(md, self.fans[1], |e| e.y = -psi * 1.07);
        for &v in &self.vanes_pitch {
            let pz = md.graph[v].position.z;
            rot(md, v, |e| {
                e.x = clamp(s.pitch.unwrap_or(0.0), -1.0, 1.0) * 0.5 + m::sin(time * 13.0 + pz * 9.0) * 0.02
            });
        }
        for &v in &self.vanes_roll {
            let px = md.graph[v].position.x;
            rot(md, v, |e| {
                e.z = -clamp(s.roll.unwrap_or(0.0), -1.0, 1.0) * 0.5 + m::sin(time * 11.0 + px * 7.0) * 0.02
            });
        }
        let (mut a_y, mut a_p, mut has) = (0.0, -0.15, false);
        if let Some(aim) = s.aim
            && aim.length_sq() > 0.01
        {
            let root = md.root;
            md.graph.update_matrix_world(root, false);
            let q = Quaternion::from_rotation_matrix(&Matrix4::extract_rotation(&md.graph[root].matrix_world)).invert();
            let v = aim.normalize().apply_quaternion(q);
            a_y = clamp(m::atan2(-v.x, -v.z), -1.4, 1.4);
            a_p = clamp(m::asin(clamp(v.y, -1.0, 1.0)), -1.0, 0.6);
            has = true;
        }
        self.sacc -= dt;
        if self.sacc <= 0.0 {
            self.sacc = if has { 0.25 + random() * 0.35 } else { 0.6 + random() * 1.6 };
            self.t_y = if has { a_y } else { (random() - 0.5) * 1.6 };
            self.t_p = if has { a_p } else { -0.1 + (random() - 0.5) * 0.4 };
        }
        let ks = 1.0 - m::exp(-40.0 * dt);
        self.hy += (self.t_y - self.hy) * ks;
        self.hp += (self.t_p - self.hp) * ks;
        md.graph[self.head].set_rotation(Euler::new(self.hp, self.hy, 0.0, Order::YXZ));
        let unf = if has { 1.0 } else { 0.0 };
        let kk = 1.0 - m::exp(-6.0 * dt);
        self.sy += (a_y - self.sy) * kk;
        self.sx += ((if has { a_p } else { -0.2 }) - self.sx) * kk;
        set_rot(md, self.sting, 0.0, self.sy * 0.8 * unf, 0.0);
        rot(md, self.seg1, |e| e.x = 0.3 + 0.5 * unf);
        let s1x = md.graph[self.seg1].rotation().x;
        let sx = self.sx;
        rot(md, self.elbow, |e| e.x = (if unf != 0.0 { clamp(sx, -1.0, 0.35) } else { -0.04 }) - s1x);
        rot(md, self.seg2, |e| e.x = 0.0);
        let fire = s.firing;
        md.graph[self.flash].visible = fire && ((time * 23.0) % 1.0) < 0.45;
        if md.graph[self.flash].visible {
            let sc = 0.7 + ((time * 41.0) % 1.0) * 0.6;
            md.graph[self.flash].scale = Vector3::new(sc, sc, sc);
        }
        let es = if fire { 1.8 } else { 1.0 };
        md.graph[self.emitter].scale = Vector3::new(es, es, es);
        let glow = 0.5 + 0.22 * m::sin(time * 1.3) + 0.35 * s.alert.unwrap_or(0.0);
        let pc = Color {
            r: m::min(1.0, 0.55 * glow + (if fire { 0.45 } else { 0.0 })),
            g: m::min(1.0, 0.9 * glow + (if fire { 0.1 } else { 0.0 })),
            b: m::min(1.0, 1.0 * glow + 0.05),
        };
        md.material_mut(&self.pin_m).unwrap().color = pc;
        md.material_mut(&self.seam_m).unwrap().color = Color::from_hsl(0.52, 0.9, 0.82 + 0.1 * m::sin(time * 0.9));
        md.material_mut(&self.cyan_m).unwrap().color =
            Color::from_hsl(0.51, 1.0, 0.55 + 0.12 * m::sin(time * 2.3 + 1.0));
        let gr = clamp(s.gear.unwrap_or(0.0), 0.0, 1.0);
        for l in &self.legs {
            rot(md, l.knee, |e| e.x = (1.0 - gr) * 0.4);
            rot(md, l.shin, |e| e.x = (1.0 - gr) * -1.45);
        }
    }
}
