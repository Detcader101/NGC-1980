//! `game/js/hueysight.js`: the pilot's armament sight, the M60-series (XM60) helicopter reflex sight on the infinity
//! reflex sight mount (TM 9-1090-204-12, FM 1-40), as data: the mount, the swinging arm, the sight body, the
//! combining glass, its hit boxes, the sight line the reticle is harmonised to, and the stow / operate animation.
//!
//! The cockpit (hueycockpit.js) builds it with its own material factory and hit-box function; both are passed in, as
//! in the JS. The reticle is a collimating `ShaderMaterial` (named `hueysight/reticle`, its uniforms in
//! [`HueySight::uniforms`]); the aiming-data decal and the elevation drum's graduations are canvas textures
//! (`hueysight.decal`, `hueysight.drum`): the renderer's.

use crate::hueygeo::rbox;
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix3, Matrix4, ObjId, Vector3};
use ngc_geo::primitives::{box_geometry, circle_geometry, cylinder_geometry, plane_geometry, torus_geometry};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `MIL`: the US Army mil (rad).
pub const MIL: f64 = PI * 2.0 / 6400.0;

/// `SIGHT_HARMONY`: the sight line is harmonised so the pipper sits on the rocket pair's mean point of impact at
/// `range` (m) for rockets at `v` (m/s) dropping at `g` (m/s^2), launched from `launch`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harmony {
    pub range: f64,
    pub v: f64,
    pub g: f64,
    pub launch: [f64; 3],
}

pub const SIGHT_HARMONY: Harmony = Harmony { range: 250.0, v: 105.0, g: 1.2, launch: [0.0, -0.4, -0.6] };

/// `sightLine(eye, H)`: the unit sight line from the design eye.
pub fn sight_line(eye: Vector3, h: &Harmony) -> Vector3 {
    let t = h.range / h.v;
    let drop = 0.5 * h.g * t * t;
    Vector3::new(h.launch[0] - eye.x, h.launch[1] - drop - eye.y, h.launch[2] - h.range - eye.z).normalize()
}

/// The reticle shader's uniforms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightUniforms {
    pub to_local: Matrix3,
    pub bore: Vector3,
    pub right: Vector3,
    pub up: Vector3,
    pub lamp: f64,
    pub glass: f64,
    pub color: Color,
}

/// The sight's state (`state`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightState {
    pub deployed: bool,
    pub k: f64,
    pub lamp: bool,
    pub bril: f64,
}

/// The cockpit's hit-box maker: `hit(model, id, [w, h, d, x, y, z], parent, label)` -> the box.
pub type HitFn<'a> = dyn FnMut(&mut Model, &'static str, [f64; 6], ObjId, &'static str) -> ObjId + 'a;

/// A hit box the sight asked the cockpit for: (object, switch id, label).
pub type Hit = (ObjId, &'static str, &'static str);

/// `buildHueySight`'s result.
pub struct HueySight {
    pub group: ObjId,
    pub arm: ObjId,
    pub body: ObjId,
    pub glass: ObjId,
    pub lamp_sw: ObjId,
    /// the glass's material key
    pub glass_material: String,
    pub bore: Vector3,
    pub state: SightState,
    pub uniforms: SightUniforms,
    pub hits: Vec<Hit>,
}

/// The sight's canvas textures.
pub const SIGHT_TEXTURES: [&str; 2] = ["hueysight.decal", "hueysight.drum"];

/// Their canvases: (name, width, height, sRGB). The drum's texture is left in no colour space and repeats in u.
pub const SIGHT_CANVASES: [(&str, u32, u32, bool); 2] =
    [("hueysight.decal", 128, 160, true), ("hueysight.drum", 256, 32, false)];

const STOW: f64 = -1.45;

/// `buildHueySight({ eye, M, hit, hinge })`. `group`: the object that becomes the sight's root (`armamentSight`; a
/// fresh `Model::new()`'s root, or a group the caller made). `mk(model, hex)` is the cockpit's material factory `M`
/// (it registers a new material and returns its key); `hit(model, id, w, h, d, x, y, z, parent, label)` its hit-box
/// maker.
pub fn build_huey_sight(
    model: &mut Model,
    group: ObjId,
    eye: Vector3,
    mk: &mut dyn FnMut(&mut Model, u32) -> String,
    hit: &mut HitFn,
    hinge: [f64; 3],
) -> HueySight {
    let root = group;
    model.graph[root].name = "armamentSight".to_string();
    model.graph[root].position = Vector3::new(hinge[0], hinge[1], hinge[2]);
    let dark = mk(model, 0x1e2021);
    let grey = mk(model, 0x4c5154);
    let od = mk(model, 0x3c4232);
    let knob = mk(model, 0x151515);
    let _decal = mk(model, 0xd8d4c4);
    let _red = mk(model, 0xb02018);
    let white = mk(model, 0xd8d8d0);
    let add = |model: &mut Model, geo: BufferGeometry, mat: &str, p: ObjId, pos: [f64; 3], rot: [f64; 3]| {
        let o = model.add_mesh(p, "", geo, mat);
        model.graph[o].position = Vector3::new(pos[0], pos[1], pos[2]);
        let mut e = model.graph[o].rotation();
        e.x = rot[0];
        e.y = rot[1];
        e.z = rot[2];
        model.graph[o].set_rotation(e);
        o
    };
    let rx = |mut g: BufferGeometry, a: f64| {
        g.rotate_x(a);
        g
    };
    let rz = |mut g: BufferGeometry, a: f64| {
        g.rotate_z(a);
        g
    };
    let z3 = [0.0, 0.0, 0.0];
    // the mount plate, the hub with its STOW and OPERATE indents, the locking lever
    add(model, box_geometry(0.11, 0.012, 0.16), &od, root, [0.0, 0.012, 0.0], z3);
    add(model, rx(cylinder_geometry(0.032, 0.032, 0.03, 20.0), PI / 2.0), &grey, root, z3, z3);
    add(model, rx(cylinder_geometry(0.014, 0.014, 0.034, 6.0), PI / 2.0), &dark, root, z3, z3);
    let arm = model.add_group(root, "sightArm");
    add(model, box_geometry(0.05, 0.13, 0.016), &od, arm, [0.0, -0.07, 0.004], z3);
    for i in 0..2 {
        let x = if i == 1 { 0.013 } else { -0.013 };
        add(model, rx(cylinder_geometry(0.005, 0.005, 0.018, 8.0), PI / 2.0), &dark, arm, [x, -0.03, 0.004], z3);
    }
    add(model, box_geometry(0.008, 0.035, 0.012), &dark, arm, [0.025, -0.045, 0.012], z3);
    let decal_m = model.add_material(Material {
        kind: MaterialKind::Basic,
        map: Some(SIGHT_TEXTURES[0].to_string()),
        tone_mapped: false,
        ..Material::default()
    });
    add(model, plane_geometry(0.045, 0.056, 1.0, 1.0), &decal_m, arm, [0.0, -0.09, 0.0125], z3);
    // the sight: housing, azimuth ring, collimator / lamp housing, the elevation drum, rheostat, lamp switch, level vial
    let body = model.add_group(arm, "sightBody");
    model.graph[body].position = Vector3::new(0.0, -0.2, 0.0);
    add(model, rbox(0.1, 0.07, 0.125, 0.018, 3), &dark, body, [0.0, 0.0, 0.0], z3);
    add(model, cylinder_geometry(0.058, 0.058, 0.016, 32.0), &grey, body, [0.0, 0.042, 0.0], z3);
    add(model, cylinder_geometry(0.02, 0.026, 0.035, 20.0), &dark, body, [0.0, -0.17, 0.018], z3);
    add(model, rx(torus_geometry(0.024, 0.005, 6.0, 20.0, PI * 2.0), PI / 2.0), &grey, body, [0.0, -0.155, 0.018], z3);
    let drum =
        add(model, rz(cylinder_geometry(0.036, 0.036, 0.022, 28.0), PI / 2.0), &grey, body, [-0.064, -0.005, 0.0], z3);
    let drum_m = model.add_material(Material {
        kind: MaterialKind::Lambert,
        map: Some(SIGHT_TEXTURES[1].to_string()),
        ..Material::default()
    });
    model.scene.meshes.get_mut(&drum).unwrap().material = drum_m;
    add(model, rz(cylinder_geometry(0.012, 0.012, 0.02, 14.0), PI / 2.0), &knob, body, [-0.06, 0.03, -0.035], z3);
    let lamp_sw = model.add_group(body, "");
    model.graph[lamp_sw].position = Vector3::new(0.02, 0.058, 0.02);
    add(model, cylinder_geometry(0.003, 0.004, 0.022, 8.0), &white, lamp_sw, [0.0, 0.011, 0.0], z3);
    add(model, cylinder_geometry(0.004, 0.004, 0.012, 10.0), &dark, lamp_sw, [0.0, -0.005, 0.0], z3);
    let vial = mk(model, 0x30473a);
    add(model, rx(cylinder_geometry(0.006, 0.006, 0.012, 12.0), PI / 2.0), &vial, body, [0.03, 0.02, 0.066], z3);
    // the combining glass (beam splitter) in its hoop
    let glass_y = -0.105;
    let glass_r = 0.052;
    add(model, torus_geometry(glass_r + 0.004, 0.006, 8.0, 36.0, PI * 2.0), &dark, body, [0.0, glass_y, 0.018], z3);
    add(model, box_geometry(0.01, 0.06, 0.01), &dark, body, [-glass_r - 0.004, glass_y + 0.035, 0.018], z3);
    add(model, box_geometry(0.01, 0.06, 0.01), &dark, body, [glass_r + 0.004, glass_y + 0.035, 0.018], z3);
    let mut u = SightUniforms {
        to_local: Matrix3::IDENTITY,
        bore: Vector3::new(0.0, 0.0, -1.0),
        right: Vector3::new(1.0, 0.0, 0.0),
        up: Vector3::new(0.0, 1.0, 0.0),
        lamp: 0.0,
        glass: 0.12,
        color: Color::rgb(1.0, 0.55, 0.18),
    };
    let glass_mat = model.add_material(Material {
        key: "hueysight/reticle".to_string(),
        kind: MaterialKind::Shader,
        shader: Some("hueysight/reticle".to_string()),
        fog: false, // a ShaderMaterial does not take fog unless asked
        transparent: true,
        depth_write: false,
        side: Side::Double,
        tone_mapped: false,
        ..Material::default()
    });
    let glass = add(model, circle_geometry(glass_r, 40.0, 0.0, PI * 2.0), &glass_mat, body, [0.0, glass_y, 0.018], z3);
    model.scene.meshes.get_mut(&glass).unwrap().render_order = 6.0;
    model.graph[glass].name = "combiningGlass".to_string();
    // the sight line and its frame
    let bore = sight_line(eye, &SIGHT_HARMONY);
    let right = Vector3::cross_vectors(bore, Vector3::new(0.0, 1.0, 0.0)).normalize();
    let up = Vector3::cross_vectors(right, bore);
    u.bore = bore;
    u.right = right;
    u.up = up;
    // the hinge so the glass centre sits on the design eye's sight line, 0.35 m ahead of the eye
    let glass_at = eye.add_scaled_vector(bore, 0.35);
    model.graph[root].position = Vector3::new(glass_at.x, glass_at.y - (-0.2 + glass_y), glass_at.z - 0.018);
    let mut hits = Vec::new();
    for (id, b, label) in [
        ("sight", [0.12, 0.09, 0.14, 0.0, 0.0, 0.0], "ARMAMENT SIGHT  OPERATE / STOW"),
        ("sightLamp", [0.03, 0.03, 0.03, 0.02, 0.065, 0.02], "SIGHT RETICLE LAMP"),
        ("sightBril", [0.035, 0.035, 0.035, -0.06, 0.03, -0.035], "SIGHT RHEOSTAT  (BRIGHTER)"),
    ] {
        let o = hit(model, id, b, body, label);
        hits.push((o, id, label));
    }
    let mut e = model.graph[arm].rotation();
    e.z = STOW;
    model.graph[arm].set_rotation(e);
    HueySight {
        group: root,
        arm,
        body,
        glass,
        lamp_sw,
        glass_material: glass_mat,
        bore,
        state: SightState { deployed: false, k: 0.0, lamp: true, bril: 0.85 },
        uniforms: u,
        hits,
    }
}

/// (native, not in the JS: the program's real rounds, findings/native-app-rounds.md) The sight harmonised to a sight
/// line the caller passes instead of `SIGHT_HARMONY`'s (`ngc_air::hueysight::sight_line_for(eye, Scale::Real)`: the
/// pipper on the real FFAR's point of impact at 1,500 m; or a gun's line): the reticle's frame (`uniforms.bore`,
/// `right`, `up`; `bore`) and the mount, placed so the glass centre sits on that line 0.35 m ahead of the eye, as
/// [`build_huey_sight`] does for its own line. [`build_huey_sight`] itself is the port, unchanged; with
/// `bore = sight_line(eye, &SIGHT_HARMONY)` this puts back exactly what it built.
pub fn harmonise_huey_sight(model: &mut Model, sight: &mut HueySight, eye: Vector3, bore: Vector3) {
    let glass_y = -0.105;
    let bore = bore.normalize();
    let right = Vector3::cross_vectors(bore, Vector3::new(0.0, 1.0, 0.0)).normalize();
    let up = Vector3::cross_vectors(right, bore);
    sight.bore = bore;
    sight.uniforms.bore = bore;
    sight.uniforms.right = right;
    sight.uniforms.up = up;
    let glass_at = eye.add_scaled_vector(bore, 0.35);
    model.graph[sight.group].position = Vector3::new(glass_at.x, glass_at.y - (-0.2 + glass_y), glass_at.z - 0.018);
}

impl HueySight {
    /// `toggle(v = !deployed)`.
    pub fn toggle(&mut self, v: Option<bool>) -> bool {
        self.state.deployed = v.unwrap_or(!self.state.deployed);
        self.state.deployed
    }

    /// `lampToggle()`.
    pub fn lamp_toggle(&mut self) -> bool {
        self.state.lamp = !self.state.lamp;
        self.state.lamp
    }

    /// `brighter()`: 0.25 steps, wrapping from full to 0.25.
    pub fn brighter(&mut self) -> f64 {
        let b = self.state.bril;
        self.state.bril = if b >= 0.99 { 0.25 } else { m::min(1.0, b + 0.25) };
        self.state.bril
    }

    /// `update(dt, frame)`: `frame` is the aircraft's world matrix.
    pub fn update(&mut self, model: &mut Model, dt: f64, frame: &Matrix4) {
        let s = &mut self.state;
        s.k += ((if s.deployed { 1.0 } else { 0.0 }) - s.k) * m::min(1.0, dt * 5.0);
        if dt == 0.0 {
            s.k = if s.deployed { 1.0 } else { 0.0 };
        }
        let e = s.k * s.k * (3.0 - 2.0 * s.k);
        let rot = |model: &mut Model, o: ObjId, f: &dyn Fn(&mut Euler)| {
            let mut r = model.graph[o].rotation();
            f(&mut r);
            model.graph[o].set_rotation(r);
        };
        rot(model, self.arm, &|r| r.z = STOW * (1.0 - e));
        let lamp = s.lamp;
        rot(model, self.lamp_sw, &|r| r.x = if lamp { -0.45 } else { 0.45 });
        self.uniforms.lamp = if s.lamp && s.k > 0.98 { s.bril } else { 0.0 };
        self.uniforms.to_local = Matrix3::from_matrix4(&Matrix4::extract_rotation(frame)).transpose();
    }
}

/// The sight's two canvases as `buildHueySight` draws them, by name (`hueysight.decal`: the aiming-data decal, SIGHT
/// REFLEX HELICOPTER XM60 - ELEVATION SETTING, its range / altitude table; `hueysight.drum`: the elevation drum's
/// graduations, white for elevation, red for depression). A name it does not know leaves the canvas as it is.
pub fn draw_sight_canvas(c: &mut ngc_canvas::Ctx2d, name: &str) {
    match name {
        "hueysight.decal" => {
            c.set_fill_style("#d8d4c4");
            c.fill_rect(0.0, 0.0, 128.0, 160.0);
            c.set_fill_style("#151515");
            c.set_font("bold 11px Arial");
            c.set_text_align("center");
            for (i, t) in ["SIGHT REFLEX", "HELICOPTER XM60", "ELEVATION SETTING"].iter().enumerate() {
                c.fill_text(t, 64.0, 13.0 + i as f64 * 12.0);
            }
            c.set_font("10px Arial");
            let rows: [[&str; 4]; 8] = [
                ["RANGE", "NOE", "1500", "2500"],
                ["500", "15", "", ""],
                ["1000", "0", "10", "20"],
                ["1500", "-25", "-15", "-5"],
                ["2000", "-15", "-20", "-10"],
                ["2500", "", "-30", "-20"],
                ["3000", "", "-35", "-30"],
                ["3500", "", "-45", "-40"],
            ];
            for (j, r) in rows.iter().enumerate() {
                for (i, t) in r.iter().enumerate() {
                    c.fill_text(t, 18.0 + i as f64 * 31.0, 52.0 + j as f64 * 14.0);
                }
            }
            c.set_stroke_style("#151515");
            c.stroke_rect(2.0, 40.0, 124.0, 116.0);
        }
        "hueysight.drum" => {
            c.set_fill_style("#4c5154");
            c.fill_rect(0.0, 0.0, 256.0, 32.0);
            for i in 0..40 {
                c.set_fill_style(if i < 20 { "#e8e8e0" } else { "#d03020" });
                c.fill_rect(i as f64 * 6.4, 0.0, 1.6, if i % 5 != 0 { 10.0 } else { 18.0 });
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod harmonise_tests {
    use super::*;

    fn built(eye: Vector3) -> (Model, HueySight) {
        let mut model = Model::new();
        let g = model.root;
        let mut mk = |md: &mut Model, c: u32| {
            md.add_material(Material { color: Color::from_hex(c as f64), ..Material::default() })
        };
        let mut hit = |md: &mut Model, _id: &'static str, s: [f64; 6], p: ObjId, _l: &'static str| {
            let k = md.add_material(Material::default());
            md.add_mesh(p, "", box_geometry(s[0], s[1], s[2]), &k)
        };
        let s = build_huey_sight(&mut model, g, eye, &mut mk, &mut hit, [0.55, 0.455, -2.28]);
        (model, s)
    }

    #[test]
    fn harmonised_to_its_own_line_it_is_what_was_built_and_a_lower_line_lowers_it() {
        let eye = Vector3::new(0.55, 0.16, -1.95);
        let (mut model, mut s) = built(eye);
        let (pos, u, bore) = (model.graph[s.group].position, s.uniforms, s.bore);
        harmonise_huey_sight(&mut model, &mut s, eye, sight_line(eye, &SIGHT_HARMONY));
        assert_eq!(model.graph[s.group].position, pos);
        assert_eq!(s.uniforms, u);
        assert_eq!(s.bore, bore);
        // 70 mil lower: the mount comes down with the glass, the line's frame turns down
        let a = (-bore.y).atan2(-bore.z) + 70.0 * MIL;
        let lower = Vector3::new(bore.x, -a.sin(), -a.cos()).normalize();
        harmonise_huey_sight(&mut model, &mut s, eye, lower);
        assert!(model.graph[s.group].position.y < pos.y - 0.02);
        assert!(s.uniforms.up.z < u.up.z);
    }
}
