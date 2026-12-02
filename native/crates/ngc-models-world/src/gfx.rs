//! `game/js/world/gfx.js`: the THREE side of the lived-in world's geometry.
//!
//! - **The vertex-colour convention.** kit.js stores colours as `sqrt(linear)` in a normalised `Uint8Array` (more
//!   precision in the darks); the world material squares them back in the vertex shader (`vColor.rgb *= color.rgb`,
//!   patched after `<color_vertex>`). A renderer must do the same: the colour of a vertex is `(byte / 255)^2`, linear.
//!   Normals are a normalised `Int8Array` (per triangle: flat shading), positions `Float32Array`, and with RenderKit
//!   surface on (the game's default) a fourth attribute `rkSurf` (two `Uint8` a vertex, not normalised: the surface
//!   class, constant over the triangle, and the baked contact occlusion 0-255) feeds the procedural detail shader.
//! - **The materials** ([`world_material`], [`ground_material`]) as descriptions: one Lambert material with vertex
//!   colours for everything built, the chunk's level-of-detail band, the zone's fog of war, the surface detail by
//!   triangle class; the ground overlays (roads, fields, squares) pulled towards the camera (polygon offset -1 / -4)
//!   and lifted a little with distance in the vertex shader. The shader patches are named in `Material::patches` for
//!   the renderer to match: `world<key>` (customProgramCacheKey), `colorSqrt`, `fogOfWar`, `groundLift:near|far`,
//!   `lod:<band>`, `rkworldDetail:<class>`.
//! - [`geo_from`]: `geoFrom(d)`, a kit build as a `BufferGeometry` with its bounding sphere.

use ngc_geo::gamemats::RK_DETAIL;
use ngc_geo::worldkit::GeoBuild;
use ngc_geo::{Array, BufferAttribute, BufferGeometry, Material, MaterialKind, Side};

/// `DETAIL_ON` (renderkit/detail.js): RenderKit surface on and a detail tier above 0 (the game's default).
pub const DETAIL_ON: bool = RK_DETAIL;

/// The level-of-detail band a world material draws (`lod`: world/visibility.js `lodShader`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    Near,
    Far,
    Detail,
    All,
}

impl Lod {
    pub fn name(self) -> &'static str {
        match self {
            Lod::Near => "near",
            Lod::Far => "far",
            Lod::Detail => "detail",
            Lod::All => "all",
        }
    }
}

/// `worldMaterial`'s options (`fog` and `uTime` as a flag: the zone's fog of war; `detail`: false, true or a class).
#[derive(Clone, Copy, Debug)]
pub struct WorldMat {
    pub fog: bool,
    pub side: Side,
    pub lod: Option<Lod>,
    /// `detail`: `None` = false; `Some(class)` = on, with the class for geometry without rkSurf (true: 0)
    pub detail: Option<i32>,
    /// the `extra` patch's key (`gn` / `gf`: groundMaterial's lift)
    pub extra: Option<&'static str>,
}

impl Default for WorldMat {
    fn default() -> Self {
        WorldMat { fog: false, side: Side::Front, lod: None, detail: Some(0), extra: None }
    }
}

/// `worldMaterial(opts)`: MeshLambertMaterial, vertex colours, the shader patches named.
pub fn world_material(o: &WorldMat) -> Material {
    let det = DETAIL_ON && o.detail.is_some() && o.lod != Some(Lod::Far);
    let def_cls = o.detail.unwrap_or(0);
    let key = format!(
        "world{}{}{}{}",
        if o.fog { "F" } else { "" },
        o.extra.unwrap_or(""),
        o.lod.map(Lod::name).unwrap_or(""),
        if det { format!("D{def_cls}") } else { String::new() }
    );
    let mut patches = vec![key, "colorSqrt".to_string()];
    if o.fog {
        patches.push("fogOfWar".to_string());
    }
    if let Some(e) = o.extra {
        patches.push(format!("groundLift:{}", if e == "gf" { "far" } else { "near" }));
    }
    if let Some(l) = o.lod {
        patches.push(format!("lod:{}", l.name()));
    }
    if det {
        patches.push(format!("rkworldDetail:{def_cls}"));
    }
    Material { kind: MaterialKind::Lambert, vertex_colors: true, side: o.side, patches, ..Material::default() }
}

/// `groundMaterial({ fog, uTime, far, lod })`: a world material for ground overlays, polygon offset -1 / -4 and the
/// distance lift (`far`: clamp((d - 300) / 500) * 3 m; near: clamp((d - 120) / 380) * 0.6 m).
pub fn ground_material(fog: bool, far: bool, lod: Option<Lod>) -> Material {
    let mut m =
        world_material(&WorldMat { fog, lod, extra: Some(if far { "gf" } else { "gn" }), ..WorldMat::default() });
    m.polygon_offset = Some((-1.0, -4.0));
    m
}

/// `geoFrom(d)`: position (Float32, 3), normal (Int8 normalised, 3), color (Uint8 normalised, 3: sqrt of linear),
/// rkSurf (Uint8, 2: class, occlusion) when the detail is on; the bounding sphere computed.
pub fn geo_from(d: &GeoBuild) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::new(Array::F32(d.pos.clone()), 3, false));
    g.set_attribute("normal", BufferAttribute::new(Array::I8(d.nrm.clone()), 3, true));
    g.set_attribute("color", BufferAttribute::new(Array::U8(d.col.clone()), 3, true));
    if DETAIL_ON {
        g.set_attribute("rkSurf", BufferAttribute::new(Array::U8(d.srf.clone()), 2, false));
    }
    g.compute_bounding_sphere();
    g
}

/// The linear colour of a stored vertex colour byte (what the patched vertex shader computes).
#[inline]
pub fn byte_to_linear(b: u8) -> f64 {
    let v = b as f64 / 255.0;
    v * v
}
