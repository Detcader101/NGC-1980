//! The scene half of `game/js/units/wheeled/modelkit.js` (its geometry half is `ngc_geo::wheelkit`, hash-equal to the
//! JS): the material factory `mat` with its RenderKit role table (`WROLE`, `wheelRole`), `glassMat`, `lampMat`, the
//! per-material `builder` turned into meshes, `wheelMesh` with its geometry cache, `decal` with the canvas decals it
//! names (`decalTex`, `starTex`, `stencilTex`), the look the models animate from (`lookFrom`'s output) and `charModel`.
//!
//! Module state the JS keeps, kept here where it can change a result:
//! - `_wheelCache` (`wheelMesh`): the wheel geometry with its wear colours, keyed by `JSON.stringify(o) + side` only, so
//!   the FIRST caller's tyre and rim colours are baked into every later wheel with the same key: a per-thread cache
//!   ([`reset_caches`] for a fresh process).
//! - `_mats` (`mat`): one material object per `color + JSON.stringify(o)`, shared by every model of the process: here a
//!   model registers it once under that key ([`mat`] returns the key), so the meshes of one model share it as in the JS.
//! - `_decals` (`decalTex`): one canvas per key: [`CanvasTex`] lists them per model, by the JS key.
//! - `_char` (`charModel`): one charred copy per material: `<key>#char` in the model.

pub use crate::canvas::Draw;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Color, ObjId};
use ngc_geo::gamemats::{self as gm, DETAIL_ARMY, DetailSpec, GlassOpts, Opts, Rk};
use ngc_geo::primitives::plane_geometry;
use ngc_geo::wheelkit::{self, BuildMat, Builder, Wear, WheelOpts};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::cell::RefCell;
use std::collections::HashMap;

pub use ngc_geo::wheelkit::pal;

/// `mat(color, o)`'s options as the call sites use them (`None`: the key is absent).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MatOpts {
    /// `vc: false`: no vertex colours
    pub vc: Option<bool>,
    pub emissive: Option<u32>,
    pub emissive_intensity: Option<f64>,
    pub transparent: Option<bool>,
    pub opacity: Option<f64>,
    pub depth_write: Option<bool>,
    pub side: Option<Side>,
}

fn side_num(s: Side) -> &'static str {
    match s {
        Side::Front => "0",
        Side::Back => "1",
        Side::Double => "2",
    }
}

impl MatOpts {
    pub const NO_VC: MatOpts = MatOpts {
        vc: Some(false),
        emissive: None,
        emissive_intensity: None,
        transparent: None,
        opacity: None,
        depth_write: None,
        side: None,
    };

    /// `{ side }`
    pub fn side(s: Side) -> MatOpts {
        MatOpts { side: Some(s), ..MatOpts::default() }
    }

    /// `JSON.stringify(o)` (in one fixed key order: the cache key only has to tell option sets apart).
    pub fn json(&self) -> String {
        let mut f: Vec<String> = Vec::new();
        if let Some(v) = self.vc {
            f.push(format!("\"vc\":{v}"));
        }
        if let Some(v) = self.emissive {
            f.push(format!("\"emissive\":{v}"));
        }
        if let Some(v) = self.emissive_intensity {
            f.push(format!("\"emissiveIntensity\":{}", js_num_str(v)));
        }
        if let Some(v) = self.transparent {
            f.push(format!("\"transparent\":{v}"));
        }
        if let Some(v) = self.opacity {
            f.push(format!("\"opacity\":{}", js_num_str(v)));
        }
        if let Some(v) = self.depth_write {
            f.push(format!("\"depthWrite\":{v}"));
        }
        if let Some(v) = self.side {
            f.push(format!("\"side\":{}", side_num(v)));
        }
        format!("{{{}}}", f.join(","))
    }
}

/// `WROLE`: palette colour -> RenderKit role.
fn wrole(color: u32) -> Option<&'static str> {
    use pal::*;
    Some(match color {
        OD | OD_DARK | OD_LIGHT => "od",
        CANVAS | CANVAS_DARK => "canvas",
        SEAT => "fabric",
        BLACK => "dark",
        RUBBER | TREAD | TYRE_WALL => "rubber",
        STEEL | STEEL_DARK => "grimy",
        BARE => "metal",
        RUST => "flat",
        BLACKOUT => "dark",
        WOOD => "wood",
        DASH => "flat",
        GAUGE => "dark",
        CHROME => "chrome",
        INTERIOR => "dark",
        VINYL => "dark",
        _ => return None,
    })
}

/// `wheelRole(color, o)`: OD paints flat with the army detail, canvas as fabric with it, lamps (emissive) as lamps,
/// anything not in the palette as semi-gloss paint.
fn wheel_role(color: u32, o: &MatOpts) -> Rk<'static> {
    let r = wrole(color);
    if o.emissive.is_some_and(|e| e != 0) && r != Some("chrome") {
        return Rk::Role(if [pal::LAMP_W, pal::LAMP_A, pal::LAMP_R].contains(&color) { "lamp" } else { "fabric" });
    }
    match r {
        Some("od") => Rk::Spec { role: Some("flat"), detail: DetailSpec::Base },
        Some("canvas") => Rk::Spec { role: Some("fabric"), detail: DetailSpec::Preset(DETAIL_ARMY) },
        Some(r) => Rk::Role(r),
        None => Rk::Role("paint"),
    }
}

/// The key `mat(color, o)` caches its material under (`color + JSON.stringify(o)`, the colour in hex here).
pub fn mat_key(color: u32, o: &MatOpts) -> String {
    format!("{color:06x}{}", o.json())
}

/// The material `mat(color, o)` builds (RenderKit surface on): glass when `transparent`, else a flat-shaded
/// MeshStandardMaterial with vertex colours (unless `vc: false`) in the role `wheelRole` picks.
pub fn mat_material(color: u32, o: &MatOpts) -> Material {
    let mut m = if o.transparent == Some(true) {
        // glass(legacy, { color, opacity: o.opacity, side: o.side }): undefined takes glass()'s defaults
        gm::glass(&GlassOpts {
            color,
            opacity: o.opacity.unwrap_or(0.25),
            side: o.side.unwrap_or(Side::Double),
            ..GlassOpts::default()
        })
    } else {
        let mut opts = Opts {
            rk: wheel_role(color, o),
            flat_shading: Some(true),
            vertex_colors: Some(o.vc != Some(false)),
            emissive: o.emissive,
            emissive_intensity: o.emissive_intensity,
            transparent: o.transparent,
            opacity: o.opacity,
            depth_write: o.depth_write,
            side: o.side,
            ..Opts::default()
        };
        if color == pal::CHROME {
            opts.emissive = Some(0); // chrome: the env reflection replaces the fake glow
        }
        gm::pbr(Material::default, Some(color), &opts, "paint", Some(&DETAIL_ARMY))
    };
    m.key = mat_key(color, o);
    m
}

/// `mat(color, o)`: registers the material once per model and returns its key.
pub fn mat(model: &mut Model, color: u32, o: &MatOpts) -> String {
    let key = mat_key(color, o);
    if model.material(&key).is_none() {
        model.add_material(mat_material(color, o));
    }
    key
}

/// `glassMat(tint = PAL.glass, op = 0.28)`
pub fn glass_mat(model: &mut Model, tint: u32, op: f64) -> String {
    mat(
        model,
        tint,
        &MatOpts {
            vc: Some(false),
            transparent: Some(true),
            opacity: Some(op),
            depth_write: Some(false),
            side: Some(Side::Double),
            ..MatOpts::default()
        },
    )
}

/// `lampMat(c, glow = 0.35)`
pub fn lamp_mat(model: &mut Model, c: u32, glow: f64) -> String {
    mat(model, c, &MatOpts { vc: Some(false), emissive: Some(c), emissive_intensity: Some(glow), ..MatOpts::default() })
}

/// `m.userData.noWear = true` (civmodel.js): the builder gives that material plain colours.
pub fn set_no_wear(model: &mut Model, key: &str) {
    let m = model.material_mut(key).expect("material");
    if !m.extra.iter().any(|(k, _)| k == "noWear") {
        m.extra.push(("noWear".to_string(), "true".to_string()));
    }
}

/// What `builder` reads of a material: its identity (the index in the model), colour (`color.getHex()`),
/// `vertexColors`, `userData.noWear`.
pub fn bm(model: &Model, key: &str) -> BuildMat {
    let id = model.materials.iter().position(|m| m.key == key).unwrap_or_else(|| panic!("no material {key}"));
    let m = &model.materials[id];
    BuildMat {
        id,
        color: m.color.get_hex(),
        vertex_colors: m.vertex_colors,
        no_wear: m.extra.iter().any(|(k, v)| k == "noWear" && v == "true"),
    }
}

/// `builder(wearOpts)`: `None` is `builder(false)`.
pub fn builder(w: Option<Wear>) -> Builder {
    Builder::new(w)
}

/// `wear` options with the JS defaults for the keys a call site leaves out.
pub fn wear(dust: f64, mud: f64, grime: f64, y_dust: f64, y_mud: f64) -> Wear {
    Wear { dust, mud, grime, y_dust, y_mud, ..Wear::default() }
}

/// A builder's `add(geo, m)`.
pub fn add(model: &Model, b: &mut Builder, geo: BufferGeometry, key: &str) {
    b.add(geo, bm(model, key));
}

/// A builder's `build(parent, name)`: one merged mesh per material in first-use order, each named `name`, under
/// `parent`. (`build(parent, name, false)`: set `b.wear = None` first.)
pub fn build(model: &mut Model, b: &mut Builder, parent: ObjId, name: &str) -> Vec<ObjId> {
    let out = b.build();
    out.into_iter()
        .map(|(mt, g)| {
            let key = model.materials[mt.id].key.clone();
            model.add_mesh(parent, name, g, &key)
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------ wheels

/// `wheelMesh`'s options object `o` (also its cache key): `None` = the key is absent from the call site's object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelKey {
    pub r: f64,
    pub w: f64,
    pub rim: Option<&'static str>,
    pub tread: Option<&'static str>,
    pub rim_r: Option<f64>,
    pub studs: Option<usize>,
}

impl WheelKey {
    /// `JSON.stringify(o)` (the call sites write r, w, rim, tread, rimR, studs in this order).
    pub fn json(&self) -> String {
        let mut f = vec![format!("\"r\":{}", js_num_str(self.r)), format!("\"w\":{}", js_num_str(self.w))];
        if let Some(v) = self.rim {
            f.push(format!("\"rim\":\"{v}\""));
        }
        if let Some(v) = self.tread {
            f.push(format!("\"tread\":\"{v}\""));
        }
        if let Some(v) = self.rim_r {
            f.push(format!("\"rimR\":{}", js_num_str(v)));
        }
        if let Some(v) = self.studs {
            f.push(format!("\"studs\":{v}"));
        }
        format!("{{{}}}", f.join(","))
    }

    /// `wheelGeo(o)`'s options with its defaults.
    pub fn opts(&self) -> WheelOpts<'static> {
        let d = WheelOpts::default();
        WheelOpts {
            r: self.r,
            w: self.w,
            rim: self.rim.unwrap_or(d.rim),
            tread: self.tread.unwrap_or(d.tread),
            rim_r: self.rim_r,
            studs: self.studs.unwrap_or(d.studs),
            seg: d.seg,
        }
    }
}

thread_local! {
    /// `_wheelCache`
    static WHEELS: RefCell<HashMap<String, (BufferGeometry, BufferGeometry)>> = RefCell::new(HashMap::new());
}

/// Empties the process caches (`_wheelCache`): a fresh JS process.
pub fn reset_caches() {
    WHEELS.with(|c| c.borrow_mut().clear());
}

/// `wheelMesh(o, side, tyreM, rimM)`: a group `wheel` (spin about x) with the meshes `tyre` and `rim`, added to
/// `parent`. The geometry (with its wear colours) comes from the process cache.
pub fn wheel_mesh(model: &mut Model, parent: ObjId, o: &WheelKey, side: f64, tyre_m: &str, rim_m: &str) -> ObjId {
    let k = o.json() + &js_num_str(side);
    let cached = WHEELS.with(|c| c.borrow().get(&k).cloned());
    let (t, r) = match cached {
        Some(g) => g,
        None => {
            let (mut t, mut r) = wheelkit::wheel_geo(&o.opts());
            if side < 0.0 {
                t = wheelkit::mirror_x(&t);
                r = wheelkit::mirror_x(&r);
            }
            let th = model.material(tyre_m).unwrap().color.get_hex();
            let rh = model.material(rim_m).unwrap().color.get_hex();
            wheelkit::wear(
                &mut t,
                th as f64,
                &Wear { dust: 0.07, mud: 0.0, y_dust: 99.0, grime: 0.5, ..Wear::default() },
            );
            wheelkit::wear(
                &mut r,
                rh as f64,
                &Wear { dust: 0.22, mud: 0.0, y_dust: 99.0, grime: 0.4, ..Wear::default() },
            );
            WHEELS.with(|c| c.borrow_mut().insert(k, (t.clone(), r.clone())));
            (t, r)
        }
    };
    let grp = model.add_group(parent, "wheel");
    model.add_mesh(grp, "tyre", t, tyre_m);
    model.add_mesh(grp, "rim", r, rim_m);
    grp
}

// ------------------------------------------------------------------------------------------------ decals

/// A canvas texture drawn with the 2D API (`decalTex(key, w, h, draw)`): the JS cache key, the size, what is drawn.
/// The drawing is the renderer's (fillText, antialiased paths and `Math.random` chips: no JS oracle pixel for pixel).
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasTex {
    pub key: String,
    pub width: u32,
    pub height: u32,
    pub recipe: String,
    /// what is drawn (the drawing port: [`crate::canvas`])
    pub draw: Draw,
}

/// `starTex(ring)`: the US white star (#e6e2d2, alpha 0.9, r 0.42 w), with `ring` a circle round it; 60 random chips.
pub fn star_tex(ring: bool) -> CanvasTex {
    CanvasTex {
        key: format!("star{ring}"),
        width: 256,
        height: 256,
        recipe: format!("modelkit starTex(ring {ring}): white star #e6e2d2, 60 chips"),
        draw: Draw::Star { ring },
    }
}

/// `stencilTex(text, w = 512, h = 96, color = '#e2dfcf', font = 'bold 64px "Arial Narrow", Arial, sans-serif')`
pub fn stencil_tex(text: &str, w: u32, h: u32, color: &str) -> CanvasTex {
    CanvasTex {
        key: format!("st:{text}{w}{h}{color}"),
        width: w,
        height: h,
        recipe: format!("modelkit stencilTex: {text:?} centred, {color}, bold 64px Arial Narrow; 40 worn rects"),
        draw: Draw::Stencil { text: text.into(), color: color.into(), font: STENCIL_FONT.into() },
    }
}

/// `stencilTex`'s default font.
pub const STENCIL_FONT: &str = "bold 64px \"Arial Narrow\", Arial, sans-serif";

/// `stencilTex(text)` with its defaults.
pub fn stencil(text: &str) -> CanvasTex {
    stencil_tex(text, 512, 96, "#e2dfcf")
}

/// `decal(tex, w, h, opacity = 0.92)`: a plane with its own RenderKit decal material (map = the canvas), added to
/// `parent` (the call sites add it before anything else joins the parent). The canvas is listed in `canvases`.
pub fn decal(
    model: &mut Model,
    canvases: &mut Vec<CanvasTex>,
    parent: ObjId,
    tex: CanvasTex,
    w: f64,
    h: f64,
    opacity: f64,
) -> ObjId {
    let m = gm::decal(Some(&tex.key), &Opts { opacity: Some(opacity), ..Opts::default() });
    if !canvases.iter().any(|c| c.key == tex.key) {
        canvases.push(tex);
    }
    let key = model.add_material(m);
    model.add_mesh(parent, "", plane_geometry(w, h, 1.0, 1.0), &key)
}

// ------------------------------------------------------------------------------------------------ animation input

/// One wheel of `lookFrom(sim)`: strut travel from the static ride (`P.wk[i].s0 - W.s`), steer angle with toe
/// (`W.steer + W.toe`), spin angle (`W.spin`), camber (`W.camber`), the flat tyre (`W.ts.flat`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelLook {
    pub dy: f64,
    pub steer: f64,
    pub spin: f64,
    pub camber: f64,
    pub flat: f64,
}

/// What the models animate from (`modelkit.lookFrom(sim, ctl)`), the fields the models and the interiors read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub wheels: Vec<WheelLook>,
    pub steer: f64,
    pub throttle: f64,
    pub brake: f64,
    pub clutch: f64,
    pub handbrake: f64,
    /// `sim.gear` (-1 reverse, 0 neutral)
    pub gear: i32,
    /// `sim.range`: 'H' | 'N' | 'L'
    pub range: char,
    pub fwd: bool,
    pub horn: bool,
    // ---- what the instrument panels read (interior.js PANELS[..].draw(c, W, H, L)), from ngc_ground's wheeled sim:
    /// `sim.kmh` (signed; the dials take its magnitude)
    pub kmh: f64,
    /// `sim.odometer` (m)
    pub odo: f64,
    /// `sim.fuelL / sim.spec.fuel.capacity` (0..1)
    pub fuel: f64,
    /// `sim.eng.temp` (°C)
    pub temp: f64,
    /// `sim.eng.oilP` (psi)
    pub oil: f64,
    /// `sim.eng.rpm`
    pub rpm: f64,
    /// `sim.airPsi` (the M35's air system)
    pub air: f64,
    /// `sim.battery` (0..1)
    pub battery: f64,
    /// `sim.eng.running`
    pub running: bool,
    /// `sim.genOn` (`gen`: a reserved word in Rust 2024)
    pub generator: bool,
    /// `!!sim.lights`
    pub lights: bool,
    /// `!!ctl.starter`
    pub starter: bool,
    /// `ctl.ignition !== false` (lookFrom); false in the panel's first drawing (the JS's look there has none)
    pub ignition: bool,
    /// `sim.dmg.state.fire` (0 without a damage model)
    pub fire: f64,
}

// ------------------------------------------------------------------------------------------------ wrecks

/// `charModel(group, on)`: every opaque mesh of the subtree swapped for a charred copy of its material (cached per
/// material: `<key>#char`), and back. `saved` is the meshes' `userData._mat`.
pub fn char_model(model: &mut Model, root: ObjId, on: bool, saved: &mut HashMap<ObjId, String>) {
    for o in model.graph.subtree(root) {
        let Some(part) = model.scene.meshes.get(&o) else { continue };
        let key = part.material.clone();
        if model.material(&key).is_some_and(|m| m.transparent) {
            continue;
        }
        if on {
            if saved.contains_key(&o) {
                continue;
            }
            let ck = format!("{key}#char");
            if model.material(&ck).is_none() {
                let base = model.material(&key).unwrap().clone();
                // clone(): the shader patches (onBeforeCompile) are not copied; the RenderKit detail goes with them
                let mut c = base.clone();
                c.key = ck.clone();
                c.color = Color::from_hex(0x2a2420 as f64).lerp(base.color, 0.12);
                c.emissive = Color::from_hex(0x000000 as f64);
                c.map = None;
                c.emissive_map = None;
                if matches!(c.kind, MaterialKind::Standard | MaterialKind::Physical) {
                    c.roughness = 0.95;
                    c.metalness = 0.0;
                    c.env_map = None;
                }
                c.patches.clear();
                c.detail = None;
                model.add_material(c);
            }
            saved.insert(o, key);
            model.scene.meshes.get_mut(&o).unwrap().material = ck;
        } else if let Some(k) = saved.remove(&o) {
            model.scene.meshes.get_mut(&o).unwrap().material = k;
        }
    }
}
