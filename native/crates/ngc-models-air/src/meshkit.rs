//! The scene half of `game/js/units/air/meshkit.js` (the geometry half is `ngc_geo::airkit`): the material factories
//! `M` (RenderKit paint with the `air` detail preset), `B`, `addM`, `decal`, `glass`, and the helpers that put meshes
//! into a [`Model`]: `mesh`, `hinged`, `rod`, `tube`, `wheel`. Shared by the fixed-wing models (Tomcat, Hornet,
//! C-130, SR-71, RUNAWAY).
//!
//! Canvas textures (`canvasTex`: decals drawn with the 2D API) are not made here: a material names its canvas by the
//! JS cache key (`Material::map`), and the model's [`CanvasTex`] list says what to draw (the program's).

use ngc_core::three::{Color, ObjId, Vector3};
use ngc_geo::airkit;
use ngc_geo::gamemats::{self as gm, Detail, GlassOpts, Opts};
use ngc_geo::{Blending, BufferGeometry, Material, MaterialKind, Model, Side};

/// `M(c, o)`: `wrapFactory(c => new MeshPhongMaterial({ color: c, flatShading: true, shininess: 22, ...o }), 'paint',
/// DETAIL.air)`, RenderKit surface on. Registers the material and returns its key (`key` empty: `m<n>`).
pub fn m_mat(model: &mut Model, key: &str, c: u32, o: &Opts) -> String {
    let legacy = |c: u32, o: &Opts| Material {
        kind: MaterialKind::Phong,
        color: Color::from_hex(c as f64),
        flat_shading: o.flat_shading.unwrap_or(true),
        shininess: o.shininess.unwrap_or(22.0),
        side: o.side.unwrap_or(Side::Front),
        ..Material::default()
    };
    let f = gm::wrap_factory(legacy, "paint", Some(gm::DETAIL_AIR));
    let mut mat = f(c, o);
    mat.key = key.to_string();
    model.add_material(mat)
}

/// `B(c, o)`: `new THREE.MeshBasicMaterial({ color: c, ...o })`.
pub fn b_mat(model: &mut Model, key: &str, c: u32) -> String {
    model.add_material(Material {
        key: key.to_string(),
        kind: MaterialKind::Basic,
        color: Color::from_hex(c as f64),
        ..Material::default()
    })
}

/// `addM(c)`: additive unlit (exhaust glow, flames, lamps): transparent, opacity 0, additive, no depth write, double
/// sided, no fog.
pub fn add_m(model: &mut Model, key: &str, c: u32) -> String {
    model.add_material(Material {
        key: key.to_string(),
        kind: MaterialKind::Basic,
        color: Color::from_hex(c as f64),
        transparent: true,
        opacity: 0.0,
        blending: Blending::Additive,
        depth_write: false,
        side: Side::Double,
        fog: false,
        ..Material::default()
    })
}

/// `glass(legacy, { color, opacity })`
pub fn glass_mat(model: &mut Model, key: &str, color: u32, opacity: f64) -> String {
    let mut mat = gm::glass(&GlassOpts { color, opacity, ..GlassOpts::default() });
    mat.key = key.to_string();
    model.add_material(mat)
}

/// A canvas texture a model draws once (`canvasTex(key, w, h, draw)`): the JS cache key, the canvas size and what
/// is drawn on it (a recipe for the renderer; the drawing is the 2D API's).
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasTex {
    pub key: String,
    pub width: u32,
    pub height: u32,
    pub recipe: String,
}

/// `decal(tex, w, h, parent, name, double)`: a plane `w` x `h` with RenderKit's decal material (map, roughness 0.6,
/// polygon offset -4 / -4). Invisible when the texture is missing (`tex` None: the JS under Node without a canvas).
pub fn decal(model: &mut Model, tex: Option<&str>, w: f64, h: f64, parent: ObjId, name: &str, double: bool) -> ObjId {
    let side = if double { Side::Double } else { Side::Front };
    let mut mat = gm::decal(
        tex,
        &Opts {
            roughness: Some(0.6),
            polygon_offset_factor: Some(-4.0),
            polygon_offset_units: Some(-4.0),
            side: Some(side),
            ..Opts::default()
        },
    );
    mat.key = String::new();
    let key = model.add_material(mat);
    let geo = ngc_geo::primitives::plane_geometry(w, h, 1.0, 1.0);
    let id = model.add_mesh(parent, name, geo, &key);
    if tex.is_none() {
        model.graph[id].visible = false;
    }
    id
}

/// `mesh(geo, mat, parent, name)`
pub fn mesh(model: &mut Model, geo: BufferGeometry, key: &str, parent: ObjId, name: &str) -> ObjId {
    model.add_mesh(parent, name, geo, key)
}

/// `mesh(geo, [a, b...], parent, name)`
pub fn mesh_multi(model: &mut Model, geo: BufferGeometry, keys: &[&str], parent: ObjId, name: &str) -> ObjId {
    model.add_mesh_multi(parent, name, geo, keys)
}

/// `mesh(...)` with one material or an array of them.
pub fn mesh_any(model: &mut Model, geo: BufferGeometry, keys: &[&str], parent: ObjId, name: &str) -> ObjId {
    if keys.len() == 1 { mesh(model, geo, keys[0], parent, name) } else { mesh_multi(model, geo, keys, parent, name) }
}

/// `hinged(parent, geo, mat, p0, p1, name)`: an unnamed hinge frame at p0 (+x along p1 - p0) under `parent`, the
/// pivot group `name` in it (it rotates about the hinge: `rotation.x`), the skin mesh `name + 'Skin'` in that. Returns
/// the pivot.
pub fn hinged(
    model: &mut Model,
    parent: ObjId,
    mut geo: BufferGeometry,
    keys: &[&str],
    p0: Vector3,
    p1: Vector3,
    name: &str,
) -> ObjId {
    let o = model.graph.create();
    model.graph[o].position = p0;
    let q = ngc_core::three::Quaternion::from_unit_vectors(Vector3::new(1.0, 0.0, 0.0), p1.sub(p0).normalize());
    model.graph[o].set_quaternion(q);
    model.graph[o].update_matrix();
    let frame = model.graph[o].matrix;
    geo.apply_matrix4(&frame.invert());
    let pv = model.add_group(o, name);
    mesh_any(model, geo, keys, pv, &format!("{name}Skin"));
    model.graph.add(parent, o);
    pv
}

/// `rod(a, b, w, mat, parent, name)`: a box spanning two points.
pub fn rod(model: &mut Model, a: Vector3, b: Vector3, w: f64, key: &str, parent: ObjId, name: &str) -> ObjId {
    let (g, pos, q) = airkit::rod(a, b, w);
    let id = mesh(model, g, key, parent, name);
    model.graph[id].position = pos;
    model.graph[id].set_quaternion(q);
    id
}

/// `tube(pts, r, mat, parent, name, seg)`
pub fn tube(model: &mut Model, pts: &[[f64; 3]], r: f64, key: &str, parent: ObjId, name: &str, seg: usize) -> ObjId {
    mesh(model, airkit::tube(pts, r, seg), key, parent, name)
}

/// `wheel(r, w, parent, x, y, z, tyreM, hubM)`: an unnamed group at (x, y, z) with the `tyre` and the `hub`.
#[allow(clippy::too_many_arguments)]
pub fn wheel(model: &mut Model, r: f64, w: f64, parent: ObjId, x: f64, y: f64, z: f64, tyre: &str, hub: &str) -> ObjId {
    let wg = model.add_group(parent, "");
    model.graph[wg].position = Vector3::new(x, y, z);
    let (t, h) = airkit::wheel(r, w);
    mesh(model, t, tyre, wg, "tyre");
    mesh(model, h, hub, wg, "hub");
    wg
}

/// `V(x, y, z)`
#[inline]
pub fn v(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3::new(x, y, z)
}

/// A detail preset written in place (`{ dust, wear, ... }`).
#[allow(clippy::too_many_arguments)]
pub const fn detail(
    dust: f64,
    wear: f64,
    scale: f64,
    dust_color: u32,
    bare_color: u32,
    panel: f64,
    streak: f64,
    streak_color: u32,
) -> Detail {
    Detail {
        scale: Some(scale),
        dust: Some(dust),
        wear: Some(wear),
        wetness: None,
        camouflage: None,
        panel: Some(panel),
        streak: Some(streak),
        dust_color: Some(dust_color),
        bare_color: Some(bare_color),
        camo_color: None,
        streak_color: Some(streak_color),
    }
}

/// meshkit.js `drawStarBar(x, w, h, lowvis = false)`: the 1980 US national insignia (white star on a blue disc, white
/// bars with a red stripe; low-visibility greys).
pub fn draw_star_bar(x: &mut ngc_canvas::Ctx2d, w: f64, h: f64, lowvis: bool) {
    use ngc_core::jsmath as m;
    use std::f64::consts::PI;
    let (cx, cy, r) = (w / 2.0, h / 2.0, h * 0.46);
    let blue = if lowvis { "#5a6168" } else { "#1c2f6e" };
    let white = if lowvis { "#9aa1a8" } else { "#f4f4f0" };
    let red = if lowvis { "#7a8086" } else { "#b0202a" };
    x.set_fill_style(blue);
    x.fill_rect(cx - r * 2.05, cy - r * 0.42, r * 4.1, r * 0.84);
    x.set_fill_style(white);
    x.fill_rect(cx - r * 1.95, cy - r * 0.32, r * 3.9, r * 0.64);
    x.set_fill_style(red);
    x.fill_rect(cx - r * 1.95, cy - r * 0.11, r * 3.9, r * 0.22);
    x.set_fill_style(blue);
    x.begin_path();
    x.arc(cx, cy, r, 0.0, 7.0);
    x.fill();
    x.set_fill_style(white);
    x.begin_path();
    for i in 0..10 {
        let a = -PI / 2.0 + i as f64 * PI / 5.0;
        let rr = if i % 2 != 0 { r * 0.38 } else { r * 0.97 };
        x.line_to(cx + m::cos(a) * rr, cy + m::sin(a) * rr);
    }
    x.fill();
}

/// meshkit.js `drawRunawayMark(x, w, h, text = 'RW-')`: the RUNAWAY refit mark, a cyan IFF strip with machine glyphs.
pub fn draw_runaway_mark(x: &mut ngc_canvas::Ctx2d, w: f64, h: f64, text: &str) {
    use ngc_core::jsmath as m;
    x.set_fill_style("#7ff6ff");
    x.fill_rect(0.0, h * 0.3, w, h * 0.4);
    x.set_fill_style("#0e1418");
    x.set_font(&format!("bold {}px monospace", ngc_core::jsutil::js_num_str(m::round(h * 0.3))));
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.fill_text(&format!("\u{25C7} {text} \u{25C7}"), w / 2.0, h * 0.52);
}
