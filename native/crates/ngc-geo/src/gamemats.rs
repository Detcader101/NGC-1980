//! `game/js/renderkit/gamemats.js`: the game's unit materials with RenderKit surface on (the game's default), as
//! descriptions ([`Material`]). Every model port gets its materials here.
//!
//! What gamemats.js decides and this module reproduces: the ROLE (painted metal, lusterless army paint, armour, bare
//! steel, rubber, canvas, glass, lamps...) and its roughness / metalness, the colour and the legacy options a
//! MeshStandardMaterial takes (side, transparency, maps, emissive...), the fallback environment map and its intensity
//! for glass, lamps and bare metal, and the procedural unit detail (renderkit/detail.js `applyUnitDetail`: dust,
//! wear, panel lines, streaks) with the preset values it was given. The shaders are the renderer's.
//!
//! - [`pbr`]: `pbr(legacy, color, o, base, baseDetail)`; [`wrap_factory`] is the kit-factory form.
//! - [`glass`], [`decal`], [`world_surface`].
//! - With `rk: false` the JS returns the legacy (Phong / Lambert) material it was handed: here the `legacy` closure's.
//!
//! Module state the JS keeps: `_env` (the fallback sky texture, built once) and `_envMats` (the materials holding it,
//! so main.js can swap in the scene environment with `useSceneEnvironment()`): a material here names the texture
//! ([`FALLBACK_ENV`]); the swap is the renderer's.

use crate::model::{Material, MaterialKind, Physical, Side, UnitDetail};
use ngc_core::three::Color;

/// A RenderKit role: roughness / metalness for the hemisphere + sun rig.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Role {
    pub name: &'static str,
    pub roughness: f64,
    pub metalness: f64,
}

const fn r(name: &'static str, roughness: f64, metalness: f64) -> Role {
    Role { name, roughness, metalness }
}

/// `ROLES`, in the JS order.
pub const ROLES: [Role; 15] = [
    r("paint", 0.58, 0.0),
    r("flat", 0.8, 0.0),
    r("armor", 0.78, 0.0),
    r("hull", 0.66, 0.0),
    r("metal", 0.42, 0.35),
    r("grimy", 0.74, 0.2),
    r("chrome", 0.28, 0.45),
    r("rubber", 0.94, 0.0),
    r("fabric", 0.97, 0.0),
    r("skin", 0.72, 0.0),
    r("dark", 0.72, 0.0),
    r("concrete", 0.93, 0.0),
    r("wood", 0.86, 0.0),
    r("ceramic", 0.5, 0.0),
    r("lamp", 0.3, 0.0),
];

/// `ROLES[name]`.
pub fn role(name: &str) -> Option<&'static Role> {
    ROLES.iter().find(|r| r.name == name)
}

/// renderkit/detail.js `DETAIL_TIER` with no `?rkdetail` query: 2 (high: 150 m, bump on).
pub const DETAIL_TIER: u32 = 2;
/// `RK_DETAIL` (`DETAIL_TIER > 0`).
pub const RK_DETAIL: bool = DETAIL_TIER > 0;

/// The name a material's `envMap` carries when gamemats.js gave it the fallback sky (a 64 x 32 equirect of the game's
/// sky gradient over a dark sea, built by `fallbackEnv()`).
pub const FALLBACK_ENV: &str = "rk-fallback-env";

/// `ENV_ROLES`: role -> envMapIntensity.
pub const ENV_ROLES: [(&str, f64); 5] =
    [("metal", 0.5), ("grimy", 0.2), ("chrome", 0.9), ("lamp", 1.0), ("glass", 0.7)];

/// A procedural detail preset or option object (`DETAIL.air`, `{ ...DETAIL.army, dust: 0.08 }`): the keys the JS
/// object has (`None`: the key is absent, `applyUnitDetail` takes its default).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Detail {
    pub scale: Option<f64>,
    pub dust: Option<f64>,
    pub wear: Option<f64>,
    pub wetness: Option<f64>,
    pub camouflage: Option<f64>,
    pub panel: Option<f64>,
    pub streak: Option<f64>,
    pub dust_color: Option<u32>,
    pub bare_color: Option<u32>,
    pub camo_color: Option<u32>,
    pub streak_color: Option<u32>,
}

impl Detail {
    /// `{ ...this, dust }`
    pub fn dust(mut self, v: f64) -> Self {
        self.dust = Some(v);
        self
    }
    pub fn wear(mut self, v: f64) -> Self {
        self.wear = Some(v);
        self
    }
    pub fn streak(mut self, v: f64) -> Self {
        self.streak = Some(v);
        self
    }
    pub fn panel(mut self, v: f64) -> Self {
        self.panel = Some(v);
        self
    }
    pub fn scale(mut self, v: f64) -> Self {
        self.scale = Some(v);
        self
    }
    pub fn wetness(mut self, v: f64) -> Self {
        self.wetness = Some(v);
        self
    }
    pub fn camouflage(mut self, v: f64) -> Self {
        self.camouflage = Some(v);
        self
    }
    pub fn camo_color(mut self, v: u32) -> Self {
        self.camo_color = Some(v);
        self
    }
}

const fn preset(
    dust: f64,
    wear: Option<f64>,
    scale: f64,
    dust_color: u32,
    bare_color: Option<u32>,
    panel: Option<f64>,
    streak: Option<f64>,
    streak_color: Option<u32>,
) -> Detail {
    Detail {
        scale: Some(scale),
        dust: Some(dust),
        wear,
        wetness: None,
        camouflage: None,
        panel,
        streak,
        dust_color: Some(dust_color),
        bare_color,
        camo_color: None,
        streak_color,
    }
}

/// `DETAIL.air`
pub const DETAIL_AIR: Detail =
    preset(0.1, Some(0.1), 1.6, 0x8f8a7c, Some(0x9a9ea0), Some(0.85), Some(0.16), Some(0x34302a));
/// `DETAIL.army`
pub const DETAIL_ARMY: Detail =
    preset(0.22, Some(0.06), 1.4, 0x8d7d5e, Some(0x6c6c66), Some(0.0), Some(0.2), Some(0x5a4a34));
/// `DETAIL.armor`
pub const DETAIL_ARMOR: Detail =
    preset(0.36, Some(0.08), 1.1, 0x8a7a5a, Some(0x6a6a64), Some(0.0), Some(0.22), Some(0x4a3e2c));
/// `DETAIL.ship`
pub const DETAIL_SHIP: Detail =
    preset(0.18, Some(0.1), 0.35, 0x6e5a48, Some(0x5a5856), Some(2.4), Some(0.28), Some(0x5e4024));
/// `DETAIL.rw` (RUNAWAY: grime, no chips)
pub const DETAIL_RW: Detail = preset(0.08, Some(0.0), 0.9, 0xa29c8e, None, Some(1.1), Some(0.06), Some(0x6a665e));
/// `DETAIL.site` (structures: grime)
pub const DETAIL_SITE: Detail = preset(0.22, Some(0.0), 0.6, 0x7c705a, None, None, None, None);

/// `DETAIL[name]`.
pub fn detail(name: &str) -> Option<Detail> {
    Some(match name {
        "air" => DETAIL_AIR,
        "army" => DETAIL_ARMY,
        "armor" => DETAIL_ARMOR,
        "ship" => DETAIL_SHIP,
        "rw" => DETAIL_RW,
        "site" => DETAIL_SITE,
        _ => return None,
    })
}

/// renderkit/detail.js `applyUnitDetail(material, opts)`: the uniforms with its defaults filled in (the material must
/// be a MeshStandardMaterial and not patched yet, as the JS asserts).
pub fn apply_unit_detail(m: &mut Material, d: &Detail) {
    assert!(
        matches!(m.kind, MaterialKind::Standard | MaterialKind::Physical),
        "applyUnitDetail requires a MeshStandardMaterial"
    );
    assert!(m.detail.is_none(), "applyUnitDetail: material already patched");
    let c = |v: Option<u32>, def: u32| Color::from_hex(v.unwrap_or(def) as f64);
    m.detail = Some(UnitDetail {
        scale: d.scale.unwrap_or(3.0),
        dust: d.dust.unwrap_or(0.12),
        wear: d.wear.unwrap_or(0.08),
        wetness: d.wetness.unwrap_or(0.0),
        camouflage: d.camouflage.unwrap_or(0.0),
        panel: d.panel.unwrap_or(0.0),
        streak: d.streak.unwrap_or(0.18),
        dust_color: c(d.dust_color, 0x9f9278),
        bare_color: c(d.bare_color, 0x818789),
        camo_color: c(d.camo_color, 0x303c30),
        streak_color: c(d.streak_color, 0x3a3428),
    });
    m.patches.push(format!("rkud{DETAIL_TIER}"));
}

/// The `rk` option of a material call: absent, `false`, a role name, or `{ role, detail }`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Rk<'a> {
    /// no `rk` key: the role comes from the legacy hints (`autoRole`)
    #[default]
    Auto,
    /// `rk: false`: keep the legacy material
    Off,
    /// `rk: 'metal'`
    Role(&'a str),
    /// `rk: { role, detail }` (`role` may be absent; `detail: true` is the factory's base preset)
    Spec { role: Option<&'a str>, detail: DetailSpec },
}

/// `detail` in `rk: { detail }`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DetailSpec {
    /// absent, `false` or `null`
    #[default]
    None,
    /// `true`: the factory's base preset
    Base,
    /// an option object
    Preset(Detail),
}

/// The options object of a material call (`o`): the keys the game's call sites use. `None` = absent. `shininess`
/// and `specular` only steer the role (they are legacy-only and stripped); everything else is passed to the
/// MeshStandardMaterial after the role's roughness / metalness and the colour, as `{ ...ROLES[role], color, ...strip(o) }`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opts<'a> {
    pub rk: Rk<'a>,
    pub shininess: Option<f64>,
    pub color: Option<u32>,
    pub emissive: Option<u32>,
    pub emissive_intensity: Option<f64>,
    pub roughness: Option<f64>,
    pub metalness: Option<f64>,
    pub env_map_intensity: Option<f64>,
    pub side: Option<Side>,
    pub transparent: Option<bool>,
    pub opacity: Option<f64>,
    pub depth_write: Option<bool>,
    pub depth_test: Option<bool>,
    pub flat_shading: Option<bool>,
    pub vertex_colors: Option<bool>,
    pub polygon_offset: Option<bool>,
    pub polygon_offset_factor: Option<f64>,
    pub polygon_offset_units: Option<f64>,
    pub fog: Option<bool>,
    pub wireframe: Option<bool>,
    pub tone_mapped: Option<bool>,
    pub map: Option<String>,
    pub bump_map: Option<String>,
    pub bump_scale: Option<f64>,
    pub roughness_map: Option<String>,
    pub alpha_map: Option<String>,
    pub alpha_test: Option<f64>,
}

/// `Object.assign`-style application of `strip(o)` onto a material (after the role and the colour).
fn apply_opts(m: &mut Material, o: &Opts) {
    if let Some(c) = o.color {
        m.color = Color::from_hex(c as f64);
    }
    if let Some(c) = o.emissive {
        m.emissive = Color::from_hex(c as f64);
    }
    macro_rules! set {
        ($($f:ident),*) => { $(if let Some(v) = o.$f.clone() { m.$f = v; })* };
    }
    set!(
        emissive_intensity,
        roughness,
        metalness,
        env_map_intensity,
        side,
        transparent,
        opacity,
        depth_write,
        depth_test,
        flat_shading,
        vertex_colors,
        fog,
        wireframe,
        tone_mapped,
        bump_scale,
        alpha_test
    );
    if o.map.is_some() {
        m.map = o.map.clone();
    }
    if o.bump_map.is_some() {
        m.bump_map = o.bump_map.clone();
    }
    if o.roughness_map.is_some() {
        m.roughness_map = o.roughness_map.clone();
    }
    if o.alpha_map.is_some() {
        m.alpha_map = o.alpha_map.clone();
    }
    // polygonOffset / Factor / Units are three separate keys in the JS; the description carries the pair when on
    let (on, f, u) = match m.polygon_offset {
        Some((f, u)) => (true, f, u),
        None => (false, 0.0, 0.0),
    };
    let on = o.polygon_offset.unwrap_or(on);
    let f = o.polygon_offset_factor.unwrap_or(f);
    let u = o.polygon_offset_units.unwrap_or(u);
    m.polygon_offset = if on { Some((f, u)) } else { None };
}

/// `lum(c)`: the linear luminance of a hex colour (white when absent).
fn lum(color: Option<u32>) -> f64 {
    let c = Color::from_hex(color.unwrap_or(0xffffff) as f64);
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

/// `autoRole(color, o, base)`: shiny -> metal / chrome, near-black and dull -> rubber.
fn auto_role<'a>(color: Option<u32>, o: &Opts, base: &'a str) -> &'a str {
    let l = lum(color);
    if let Some(sh) = o.shininess {
        if sh >= 45.0 {
            return if l > 0.35 { "chrome" } else { "metal" };
        }
        if sh <= 6.0 && l < 0.02 {
            return "rubber";
        }
    }
    base
}

/// `withEnv(m, role)`: glass, lamps and bare metal get the fallback sky (`_env === false` after useSceneEnvironment is
/// the renderer's business).
fn with_env(m: &mut Material, role: &str) {
    if let Some((_, k)) = ENV_ROLES.iter().find(|(r, _)| *r == role) {
        m.env_map = Some(FALLBACK_ENV.to_string());
        m.env_map_intensity = *k;
    }
}

const PAINTED: [&str; 7] = ["paint", "flat", "armor", "hull", "metal", "grimy", "chrome"];

/// `pbr(legacy, color, o, base = 'paint', baseDetail = null)`: the PBR equivalent of a legacy material.
pub fn pbr(
    legacy: impl FnOnce() -> Material,
    color: Option<u32>,
    o: &Opts,
    base: &str,
    base_detail: Option<&Detail>,
) -> Material {
    let (role_spec, detail_spec) = match o.rk {
        Rk::Off => return legacy(),
        Rk::Auto => (None, DetailSpec::None),
        Rk::Role(r) => (Some(r), DetailSpec::None),
        Rk::Spec { role, detail } => (role, detail),
    };
    let role_name = match role_spec {
        Some(r) if !r.is_empty() => r,
        _ => auto_role(color, o, base),
    };
    let rl = role(role_name).unwrap_or_else(|| panic!("no RenderKit role {role_name}"));
    let mut m = Material {
        kind: MaterialKind::Standard,
        roughness: rl.roughness,
        metalness: rl.metalness,
        ..Material::default()
    };
    if let Some(c) = color {
        m.color = Color::from_hex(c as f64);
    }
    apply_opts(&mut m, o);
    m.name = format!("RK/{role_name}");
    m.role = Some(role_name.to_string());
    with_env(&mut m, role_name);
    let d = match detail_spec {
        DetailSpec::None => None,
        DetailSpec::Base => base_detail.copied(),
        DetailSpec::Preset(d) => Some(d),
    };
    if let Some(mut d) = d
        && RK_DETAIL
    {
        // exposed-metal wear only where paint sits on metal; panel lines on painted, ceramic and concrete skins
        if !PAINTED.contains(&role_name) {
            d.wear = Some(0.0);
        }
        if !(PAINTED.contains(&role_name) || role_name == "ceramic" || role_name == "concrete") {
            d.panel = Some(0.0);
        }
        apply_unit_detail(&mut m, &d);
    }
    m
}

/// `wrapFactory(legacy, base, baseDetail)(c, o)`: a kit's material factory.
pub fn wrap_factory<'d>(
    legacy: impl Fn(u32, &Opts) -> Material + 'd,
    base: &'d str,
    base_detail: Option<Detail>,
) -> impl Fn(u32, &Opts) -> Material + 'd {
    move |c, o| pbr(|| legacy(c, o), Some(c), o, base, base_detail.as_ref())
}

/// `glass(legacy, opts)`'s options: `color = 0x9fc6d8, opacity = 0.25, side = DoubleSide, roughness = 0.05`, and the
/// rest passed on (`alphaMap`, `alphaTest`...).
#[derive(Clone, Debug, PartialEq)]
pub struct GlassOpts {
    pub color: u32,
    pub opacity: f64,
    pub side: Side,
    pub roughness: f64,
    pub rest: Opts<'static>,
}

impl Default for GlassOpts {
    fn default() -> Self {
        GlassOpts { color: 0x9fc6d8, opacity: 0.25, side: Side::Double, roughness: 0.05, rest: Opts::default() }
    }
}

/// `glass(legacy, opts)`: RenderKit glass without transmission (a transparent physical dielectric, IOR 1.5), the tint
/// cut to 40 % because the environment reflection adds to it.
pub fn glass(o: &GlassOpts) -> Material {
    // renderkit/materials.js createGlassMaterial's defaults, then gamemats' options
    let mut m = Material {
        kind: MaterialKind::Physical,
        name: "RenderKit/glass".to_string(),
        color: Color::from_hex(0xd7e4db as f64),
        metalness: 0.0,
        roughness: 0.08,
        physical: Some(Physical {
            ior: 1.5,
            transmission: 0.92,
            thickness: 0.15,
            attenuation_color: Color::from_hex(0xb1c8bd as f64),
            attenuation_distance: 6.0,
        }),
        ..Material::default()
    };
    m.color = Color::from_hex(o.color as f64).multiply_scalar(0.4);
    if let Some(p) = m.physical.as_mut() {
        p.transmission = 0.0;
        p.thickness = 0.0;
    }
    m.transparent = true;
    m.opacity = o.opacity;
    m.depth_write = false;
    m.side = o.side;
    m.roughness = o.roughness;
    apply_opts(&mut m, &o.rest);
    m.name = "RK/glass".to_string();
    m.role = Some("glass".to_string());
    with_env(&mut m, "glass");
    m
}

/// `decal(legacy, { map, ...o })`: a lit decal material with a depth offset (the map multiplies the colour, so the
/// colour defaults to white). No role: the JS gives it none.
pub fn decal(map: Option<&str>, o: &Opts) -> Material {
    let mut m = Material {
        kind: MaterialKind::Standard,
        name: "RenderKit/decal".to_string(),
        color: Color::from_hex(0x302c26 as f64),
        roughness: 0.95,
        transparent: true,
        depth_write: false,
        polygon_offset: Some((-2.0, -2.0)),
        ..Material::default()
    };
    m.map = map.map(str::to_string);
    m.color = Color::from_hex(0xffffff as f64);
    m.roughness = 0.85;
    apply_opts(&mut m, o);
    m.name = "RK/decal".to_string();
    m
}

/// `worldSurface(legacy, { side = FrontSide, role = 'concrete', detail = true })`: the vertex-coloured world material
/// (the colours squared back in the vertex shader) with the per-triangle class detail when `detail`.
pub fn world_surface(side: Side, role_name: &str, detail: bool) -> Material {
    let rl = role(role_name).unwrap_or_else(|| panic!("no RenderKit role {role_name}"));
    let det = detail && RK_DETAIL;
    Material {
        kind: MaterialKind::Standard,
        name: format!("RK/world-{role_name}"),
        role: Some(role_name.to_string()),
        roughness: rl.roughness,
        metalness: rl.metalness,
        vertex_colors: true,
        side,
        patches: vec![if det { "rkworldD".to_string() } else { "rkworld".to_string() }],
        ..Material::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_and_presets() {
        assert_eq!(role("flat").unwrap().roughness, 0.8);
        assert!(role("glass").is_none());
        let m =
            pbr(Material::default, Some(0x45484a), &Opts { shininess: Some(50.0), ..Opts::default() }, "flat", None);
        assert_eq!(m.role.as_deref(), Some("metal"));
        assert_eq!(m.env_map.as_deref(), Some(FALLBACK_ENV));
        assert_eq!(m.env_map_intensity, 0.5);
        let d = DETAIL_ARMY.dust(0.08).streak(0.08);
        let m = pbr(
            Material::default,
            Some(0xffffff),
            &Opts { rk: Rk::Spec { role: Some("rubber"), detail: DetailSpec::Preset(d) }, ..Opts::default() },
            "rubber",
            None,
        );
        let u = m.detail.unwrap();
        assert_eq!((u.dust, u.wear, u.panel, u.streak), (0.08, 0.0, 0.0, 0.08));
        assert_eq!(m.patches, vec!["rkud2".to_string()]);
    }
}
