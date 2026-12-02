//! `game/js/units/groundwar/lcacmodel.js`: the seized LCAC (Landing Craft, Air Cushion) the RUNAWAY bring their tanks
//! ashore in: 26.4 x 14.3 m on cushion, the cargo deck between the side structures, two shrouded propellers, the
//! operator cabin forward to starboard, RUNAWAY sensor pod and IFF strips; built on [`crate::rwkit`].
//!
//! The JS builds its four parts once per process (`protos()`) and clones them per craft (shared geometry); here each
//! craft builds them (the same buffers).

use crate::rwkit::{RwKit, StencilOpts, decal, r3, rw, rw_mat, stencil_name, stencil_tex};
use ngc_canvas::{Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::three::{Matrix4, ObjId, Vector3};
use ngc_geo::Model;
use ngc_geo::primitives::{CylinderParams, cylinder_geometry_with, plane_geometry, torus_geometry};
use std::f64::consts::PI;

/// `LCAC`
pub mod dims {
    pub const L: f64 = 26.4;
    pub const W: f64 = 14.3;
    pub const DECK: f64 = 2.05;
    pub const RAMP_L: f64 = 4.6;
    pub const RAMP_W: f64 = 8.2;
    pub const PROP_R: f64 = 1.79;
    pub const PROP_Y: f64 = 4.5;
    pub const PROP_X: f64 = 4.7;
    pub const PROP_Z: f64 = 11.4;
}
use dims::*;

const GREY: u32 = 0x8d9295;
const GREY2: u32 = 0x767b7e;
const GREY3: u32 = 0xa3a8aa;
const DECKC: u32 = 0x55595a;
const SKIRT: u32 = 0x262829;
const RUST: u32 = 0x7a5a42;
const DARK: u32 = 0x1c1f22;

fn translation(x: f64, y: f64, z: f64) -> Matrix4 {
    Matrix4::IDENTITY.set_position(Vector3::new(x, y, z))
}

fn hull_kit() -> RwKit {
    let mut k = RwKit::new();
    let d = DECK;
    // the skirt
    k.taper(W + 0.9, L + 0.9, W - 0.2, L - 0.4, 1.1, 0.0, 0.0, 0.0, SKIRT, None, 0.0, 0.0);
    k.taper(W - 0.2, L - 0.4, W - 0.4, L - 0.7, 0.35, 0.0, 1.1, 0.0, 0x34373a, None, 0.0, 0.0);
    for i in 0..26 {
        let z = -L / 2.0 + 0.6 + i as f64 * (L - 1.2) / 25.0;
        for s in [-1.0f64, 1.0] {
            k.bx(0.12, 0.9, 0.5, s * (W / 2.0 + 0.38), 0.5, z, 0x1a1c1d, r3(0.0, 0.0, s * 0.35));
        }
    }
    // buoyancy box and the cargo deck
    k.bx(W - 0.4, 0.6, L - 0.7, 0.0, d - 0.3, 0.0, GREY2, None);
    k.bx(RAMP_W + 0.2, 0.06, 20.4, 0.0, d + 0.03, 0.2, DECKC, None);
    for i in 0..9 {
        k.bx(RAMP_W, 0.03, 0.12, 0.0, d + 0.07, -9.0 + i as f64 * 2.3, 0x4a4e4f, None);
    }
    for i in 0..4 {
        k.bx(0.08, 0.03, 20.0, -3.0 + i as f64 * 2.0, d + 0.07, 0.2, 0x4a4e4f, None);
    }
    // side structures
    for s in [-1.0f64, 1.0] {
        let x = s * (W / 2.0 - 1.55);
        k.taper(2.9, 22.0, 2.5, 21.2, 2.5, x, d, 0.6, GREY, None, 0.0, 0.0);
        k.bx(2.6, 0.08, 21.0, x, d + 2.52, 0.6, GREY3, None);
        for z in [-5.5, 4.5] {
            k.cyl(1.05, 1.05, 0.12, 14.0, x, d + 2.6, z, DARK, None);
            for i in 0..6 {
                k.bx(2.0, 0.05, 0.07, x, d + 2.67, z - 0.8 + i as f64 * 0.32, 0x55595b, None);
            }
        }
        k.bx(1.0, 0.9, 1.6, x, d + 2.95, 8.5, GREY2, None);
        k.bx(0.8, 0.12, 1.3, x, d + 3.45, 8.5, 0x2a2a2a, None);
        k.bx(0.02, 1.4, 6.0, s * (W / 2.0 - 0.08), d + 1.0, -4.0, RUST, r3(0.0, 0.0, 0.0));
        k.bx(0.02, 0.9, 3.0, s * (W / 2.0 - 0.08), d + 1.4, 6.0, RUST, None);
        for i in 0..5 {
            k.bx(0.05, 0.05, 0.05, s * (W / 2.0 - 0.1), d + 0.4, -9.0 + i as f64 * 4.6, 0x3a3d40, None);
        }
    }
    // operator cabin
    k.bx(2.6, 2.0, 3.0, W / 2.0 - 1.55, d + 3.5, -8.4, GREY3, None);
    k.bx(2.62, 0.5, 2.8, W / 2.0 - 1.55, d + 3.9, -8.6, DARK, None);
    k.bx(0.12, 1.6, 0.12, W / 2.0 - 2.6, d + 5.3, -8.0, DARK, None);
    k.bx(1.2, 0.08, 0.08, W / 2.0 - 2.6, d + 6.0, -8.0, DARK, None);
    // the props' shrouds, pylons, rudders
    for s in [-1.0f64, 1.0] {
        let (x, y, z) = (s * PROP_X, PROP_Y, PROP_Z);
        k.add(torus_geometry(PROP_R + 0.22, 0.24, 6.0, 20.0, PI * 2.0), GREY, Some(&translation(x, y, z)));
        let mut sh = cylinder_geometry_with(CylinderParams {
            radius_top: PROP_R + 0.3,
            radius_bottom: PROP_R + 0.3,
            height: 1.6,
            radial_segments: 20.0,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        sh.rotate_x(PI / 2.0);
        k.add(sh, GREY2, Some(&translation(x, y, z)));
        k.bx(0.5, y - d - 0.6, 1.2, x, d + (y - d) / 2.0 - 0.3, z, GREY2, None);
        for r in [-0.9, 0.9] {
            k.bx(0.12, 3.2, 1.1, x + r, y, z + 1.4, GREY3, None);
        }
    }
    k.bx(RAMP_W - 1.0, 1.3, 0.2, 0.0, d + 0.6, L / 2.0 - 0.3, GREY2, None);
    k
}

fn ramp_kit() -> RwKit {
    let mut k = RwKit::new();
    let (w, l) = (RAMP_W, RAMP_L);
    k.bx(w, 0.18, l, 0.0, 0.0, -l / 2.0, GREY2, None);
    for i in 0..10 {
        k.bx(w - 0.2, 0.05, 0.1, 0.0, 0.11, -0.3 - i as f64 * 0.43, 0x4e5254, None);
    }
    k.bx(0.2, 0.7, l, -w / 2.0, 0.35, -l / 2.0, GREY, None);
    k.bx(0.2, 0.7, l, w / 2.0, 0.35, -l / 2.0, GREY, None);
    k
}

fn prop_kit() -> RwKit {
    let mut k = RwKit::new();
    k.cyl(0.32, 0.32, 0.7, 10.0, 0.0, 0.0, 0.0, DARK, r3(PI / 2.0, 0.0, 0.0));
    for i in 0..4 {
        let a = i as f64 * PI / 2.0;
        k.bx(
            0.32,
            PROP_R - 0.25,
            0.06,
            m::sin(a) * PROP_R * 0.5,
            m::cos(a) * PROP_R * 0.5,
            0.0,
            0x2c2f31,
            r3(0.25, 0.0, -a),
        );
    }
    k
}

fn refit_kit() -> RwKit {
    let mut k = RwKit::new();
    let d = DECK;
    k.bx(1.2, 0.5, 1.0, W / 2.0 - 1.55, d + 4.75, -9.1, rw::CERAMIC, None);
    k.bx(1.0, 0.25, 0.4, W / 2.0 - 1.55, d + 4.75, -9.65, rw::COMPOSITE, None);
    k.glow_box(0.7, 0.07, 0.02, W / 2.0 - 1.55, d + 4.8, -9.86, None);
    for s in [-1.0f64, 1.0] {
        k.glow_box(0.02, 0.12, 18.0, s * (W / 2.0 - 0.02), d + 2.2, 0.6, None);
        k.glow_box(2.0, 0.03, 0.12, s * (W / 2.0 - 1.55), d + 2.58, -10.1, None);
    }
    k
}

/// A built LCAC: the ramp pivot and the two propellers `animate` moves, the cushion shadow.
pub struct Lcac {
    pub model: Model,
    pub ramp: ObjId,
    pub props: [ObjId; 2],
    pub shadow: ObjId,
    pub spin: f64,
    /// the stencil texture on both sides (`opt.tag`), when tagged
    pub tag_texture: Option<String>,
    /// `opt.tag`: the stencil's text
    pub tag: Option<String>,
}

/// What `animate(s, dt)` reads: ramp 0 (up) .. 1 (down), prop pitch -1..1, lift 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LcacLook {
    pub ramp: f64,
    pub prop: f64,
    pub lift: f64,
}

/// The tag's stencil: `{ w: 256, h: 64, color: '#e6f4f8', font: 'bold 42px monospace' }`.
pub const TAG_STENCIL: StencilOpts<'static> =
    StencilOpts { w: 256, h: 64, color: "#e6f4f8", bg: None, font: "bold 42px monospace", bars: true };

/// `buildLCAC(opt)` (`opt.tag`: the machine stencil on both sides; groundwar.js passes 'ᚱ⟟⋔ 04').
pub fn build_lcac(tag: Option<&str>) -> Lcac {
    let mut md = Model::new();
    let group = md.root;
    md.graph[group].name = "lcac".into();
    let body = rw_mat(&mut md, "body");
    let glow = rw_mat(&mut md, "glow");
    hull_kit().build(&mut md, group, &body, &glow, "lcacHull");
    refit_kit().build(&mut md, group, &body, &glow, "lcacRefit");
    let ramp_pivot = md.add_group(group, "");
    md.graph[ramp_pivot].position = Vector3::new(0.0, DECK, -10.3);
    ramp_kit().build(&mut md, ramp_pivot, &body, &glow, "lcacRamp");
    let pk = prop_kit();
    let mut props = Vec::new();
    for s in [-1.0f64, 1.0] {
        let p = pk.build(&mut md, group, &body, &glow, "lcacProp");
        md.graph[p].position = Vector3::new(s * PROP_X, PROP_Y, PROP_Z);
        props.push(p);
    }
    let mut tag_texture = None;
    if let Some(tag) = tag {
        let tex = stencil_name(tag, 256, 64);
        for (i, s) in [-1.0f64, 1.0].into_iter().enumerate() {
            decal(
                &mut md,
                group,
                &format!("tag{i}"),
                &tex,
                3.2,
                0.8,
                s * (W / 2.0 - 0.01),
                DECK + 1.2,
                -2.0,
                [0.0, s * PI / 2.0, 0.0],
                0.9,
            );
        }
        tag_texture = Some(tex);
    }
    let shadow_key = rw_mat(&mut md, "shadow");
    let mut sg = plane_geometry(W * 1.05, L * 1.05, 1.0, 1.0);
    sg.rotate_x(-PI / 2.0);
    let shadow = md.add_mesh(group, "", sg, &shadow_key);
    md.scene.meshes.get_mut(&shadow).unwrap().render_order = -1.0;
    md.graph[shadow].position.y = 0.05;
    Lcac {
        model: md,
        ramp: ramp_pivot,
        props: [props[0], props[1]],
        shadow,
        spin: 0.0,
        tag: tag.map(str::to_string),
        tag_texture,
    }
}

impl Lcac {
    /// The canvas textures the LCAC's materials name: the stencil tag (both sides share it), when tagged.
    pub fn canvas_names(&self) -> Vec<String> {
        self.tag_texture.iter().cloned().collect()
    }

    /// The named canvas as the JS has it (static): `stencilTex(opt.tag, { w: 256, h: 64, color: '#e6f4f8', font:
    /// 'bold 42px monospace' })`. `None` for any other name.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        let tag = self.tag.as_deref()?;
        (self.tag_texture.as_deref() == Some(name)).then(|| stencil_tex(tag, &TAG_STENCIL, measure))
    }

    /// `animate(s, dt)`: the propellers spin (faster with pitch, slowly off cushion), the ramp from near vertical (up)
    /// to the ground ahead (down).
    pub fn animate(&mut self, s: &LcacLook, dt: f64) {
        self.spin += dt * (6.0 + 30.0 * s.prop.abs()) * (if s.lift > 0.05 { 1.0 } else { 0.2 });
        for p in self.props {
            let mut e = self.model.graph[p].rotation();
            e.z = self.spin;
            self.model.graph[p].set_rotation(e);
        }
        let mut e = self.model.graph[self.ramp].rotation();
        e.x = 1.35 * (1.0 - s.ramp) - s.ramp * 0.46;
        self.model.graph[self.ramp].set_rotation(e);
    }
}
