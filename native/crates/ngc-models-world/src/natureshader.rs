//! The shaders of renderkit/nature.js and renderkit/outcrops.js, for the program to write: what goes in, and the
//! formulas, transcribed from the GLSL into small `f64` functions.
//!
//! **These are a transcription checked against itself**, not against a GPU: the golden
//! (tools/golden/models/nature-shader.mjs) evaluates a JS transcription of the same GLSL written by hand, and the test
//! compares the two at `Tol::DEFAULT`. GLSL's built-ins are written as the GLSL spec defines them (`mix(x, y, a) = x *
//! (1 - a) + y * a`, `smoothstep`, `fract`, `length`, `normalize`, column-major `mat3`); a GPU evaluates them in `f32`.
//!
//! # The nature material (`natureMaterial`, every `kind`)
//!
//! A MeshLambertMaterial (vertex colours; three's lights, shadows and fog apply) patched in `onBeforeCompile`:
//!
//! - **Attributes**: the mesh's `position`, `normal`, `color` (linear, the occlusion baked), `aSway` (m above the root),
//!   `aLeaf` (1 foliage), `aLUv` (atlas uv), `aCard` (1 a leaf card); per instance `aP` (x, y, z, scale), `aR` (yaw,
//!   tilt x, tilt z, seed), `aC` (colour).
//! - **Uniforms** (one block shared by every nature material, [`crate::nature::NatureShared`]): `uWind` (s, the game
//!   clock, advanced while playing), `uClutR` (m, the tier's clutter ring), `uNatLod` = (detailR - band, detailR + band,
//!   LOD.near - LOD.blend, LOD.near + LOD.blend), `uNatSun` (the sun's direction, normalised, every frame), `uNatSunCol`
//!   (the sun's colour, every frame), `uLeafTex` (the leaf atlas); per material `uNatGain` (1.4 the trees and bushes,
//!   1.5 the rocks and stones, 1.9 the grass); with the fog of war fog.js's `uFogT`, `uFogB`, `uTime`.
//! - **Vertex**: [`nat_rot`] (yaw about y, then a tilt about the horizontal axis (tilt x, 0, tilt z) by its length,
//!   Rodrigues), the normal `natR * normal`, the position [`nat_vertex`] (scale, the clutter's shrink into the ground
//!   with distance, rotate, translate, the wind), `vColor.rgb *= aC * uNatGain` ([`nat_color`]; the grass instead
//!   [`grass_color`]).
//! - **Fragment**: the screen-door LOD masks ([`nat_door`], [`nat_lod_weights`], [`nat_door_keeps`]: detail | mid | far
//!   never overlap and never leave a gap); double-sided sets light both faces by the bent normals (three's
//!   `normal *= faceDirection` dropped) and discard the back faces of solid parts (`vCard < .5 && !gl_FrontFacing`); the
//!   leaf cards ([`card_alpha`]: the atlas mask sharpened to a one-pixel edge for alpha to coverage, held up in the small
//!   mips; RGB `*= texel.rgb * 1.35`); leaf mottling ([`leaf_mottle`]); light through the leaves added after the
//!   lighting ([`leaf_light`]); the fog of war (fog.js `fogOfWar(rgb, vNW.xz, uTime)`) before three's fog.
//! - **Depth material** (shadow maps): the same vertex transform; the cards discard where the atlas alpha is under .5,
//!   except at `mid` (whole quads).
//!
//! # NATURE_TERRAIN_GLSL
//!
//! Compiled into the terrain's shader (main.js, with RenderKit world's `rkN2` / `rkH2` noise): `rnDetail(c, n, P, wG,
//! wR, wS, wSoil, wSn, slope, dist, t)` adds dry grass and soil patches, the intertidal band and wet sand at every
//! distance, and within `uNatR` (the tier's `microR`, scaled by `uNatK` = `micro`) grass grain, pebbles, rock strata,
//! sand ripples and snow crust, each faded by `rnBand(fwidth, frequency)`; `rnLace` the swash foam line. It is the
//! terrain's shader (the ground's renderer port): kept here verbatim as [`NATURE_TERRAIN_GLSL`], checked equal to the JS.
//!
//! # The outcrop material (`rockMaterial`)
//!
//! A MeshLambertMaterial: attributes `position`, `normal`, per instance `aP` (x y z size), `aR` (yaw tilt-x tilt-z
//! seed), `aC` (tint rgb, terrain layer); uniforms the terrain's `uTA` / `uTN` (layer texture arrays: albedo and a, normal
//! and ao), `uTerK[14]` (per-layer colour factors), `uOcLod` = (lod, 15, R, 0), the fog's. Vertex: [`nat_rot`] (the same
//! rotation) and `position * size + aP.xyz`, no wind. Fragment: [`oc_door_keeps`] (near / far cross-fade and the ring's
//! edge), the triplanar rock layer ([`oc_tex_scale`], [`oc_tri_weights`], [`oc_colour`]), the bump ([`oc_normal`]).

use ngc_core::jsmath as m;

pub type V3 = [f64; 3];
/// A GLSL `mat3`: three columns.
pub type Mat3 = [V3; 3];

// ------------------------------------------------------------------------------------------------- GLSL built-ins

#[inline]
pub fn fract(x: f64) -> f64 {
    x - x.floor()
}
#[inline]
pub fn clamp(x: f64, a: f64, b: f64) -> f64 {
    m::min(m::max(x, a), b)
}
/// `smoothstep(e0, e1, x)`.
#[inline]
pub fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// `mix(x, y, a)` = x * (1 - a) + y * a.
#[inline]
pub fn mix(x: f64, y: f64, a: f64) -> f64 {
    x * (1.0 - a) + y * a
}
#[inline]
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}
#[inline]
pub fn normalize(a: V3) -> V3 {
    let l = length(a);
    [a[0] / l, a[1] / l, a[2] / l]
}
/// `M * v`.
#[inline]
pub fn mul_mv(m: &Mat3, v: V3) -> V3 {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
    ]
}
/// `A * B`.
pub fn mul_mm(a: &Mat3, b: &Mat3) -> Mat3 {
    [mul_mv(a, b[0]), mul_mv(a, b[1]), mul_mv(a, b[2])]
}

// ------------------------------------------------------------------------------------------------- nature: vertex

/// `natRot(aR)` (also outcrops.js `ocRot`): Y = the yaw `aR.x` about +y (`mat3(c,0,-s, 0,1,0, s,0,c)`); then, when the
/// tilt t = (aR.y, 0, aR.z) is longer than 1e-4, a rotation by |t| about t / |t| (Rodrigues: I + sin a K + (1 - cos a)
/// K^2), applied after the yaw.
pub fn nat_rot(r: [f64; 4]) -> Mat3 {
    let (c, s) = (m::cos(r[0]), m::sin(r[0]));
    let y: Mat3 = [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]];
    let t = [r[1], 0.0, r[2]];
    let a = length(t);
    if a < 1e-4 {
        return y;
    }
    let k = [t[0] / a, t[1] / a, t[2] / a];
    let kk: Mat3 = [[0.0, k[2], -k[1]], [-k[2], 0.0, k[0]], [k[1], -k[0], 0.0]];
    let k2 = mul_mm(&kk, &kk);
    let (sa, ca) = (m::sin(a), 1.0 - m::cos(a));
    let mut m: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for col in 0..3 {
        for row in 0..3 {
            m[col][row] = m[col][row] + sa * kk[col][row] + ca * k2[col][row];
        }
    }
    mul_mm(&m, &y)
}

/// The vertex stage's inputs of one instanced vertex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NatVertexIn {
    pub position: V3,
    pub a_p: [f64; 4],
    pub a_r: [f64; 4],
    pub a_sway: f64,
    pub a_leaf: f64,
}

/// The clutter's shrink into the ground: each instance at its own distance (`rk = fract(seed * 7.31)`, the same rank
/// the tier's density picks by: the rarer survive farther), `Ri = uClutR * (.38 + .62 * (1 - rk))`, the scale times `1 -
/// smoothstep(.72 Ri, Ri, |aP.xyz - eye|)`.
pub fn clutter_shrink(a_p: [f64; 4], seed: f64, u_clut_r: f64, eye: V3) -> f64 {
    let rk = fract(seed * 7.31);
    let ri = u_clut_r * (0.38 + 0.62 * (1.0 - rk));
    1.0 - smoothstep(ri * 0.72, ri, length([a_p[0] - eye[0], a_p[1] - eye[1], a_p[2] - eye[2]]))
}

/// The wind's offset in x / z for a vertex `h` metres above the root (`aSway` times the scale): a slow sway of the
/// whole crown growing with h^2 / (1 + .04 h^2), a cross sway, and a quick flutter of the foliage (`a_leaf`), per
/// instance phase `ph` = aP.xz . (.131, .173) + seed * 6.283; `u_wind` the clock.
pub fn nat_wind(position: V3, h: f64, ph: f64, a_leaf: f64, u_wind: f64) -> [f64; 2] {
    let sw = m::sin(u_wind * 1.13 + ph) * 0.6
        + m::sin(u_wind * 2.31 + ph * 1.7) * 0.25
        + m::sin(u_wind * 0.37 + ph * 0.3) * 0.4;
    let k = sw * 0.012 * h * h / (1.0 + 0.04 * h * h);
    let q = m::sin(u_wind * 0.97 + ph * 1.3);
    let mut wd = [
        0.8 * k + 0.6 * q * 0.004 * h * h / (1.0 + 0.04 * h * h),
        0.6 * k + -0.8 * q * 0.004 * h * h / (1.0 + 0.04 * h * h),
    ];
    let f0 = m::sin(u_wind * 5.1 + dot(position, [3.1, 2.3, 1.7]) + ph);
    let f1 = m::cos(u_wind * 4.3 + dot(position, [1.9, 2.9, 3.7]) + ph);
    let hm = m::min(h, 3.0);
    wd[0] += a_leaf * 0.035 * f0 * hm;
    wd[1] += a_leaf * 0.035 * f1 * hm;
    wd
}

/// The patched `begin_vertex`: the world position of a vertex (the sets' meshes have identity matrices: `transformed`
/// is in world space and becomes `vNW`). `clutter`: the shrink applies (`kind == 'clutter'`); `eye` = `cameraPosition`.
pub fn nat_vertex(v: &NatVertexIn, clutter: bool, u_clut_r: f64, u_wind: f64, eye: V3) -> V3 {
    let nat_r = nat_rot(v.a_r);
    let mut nat_s = v.a_p[3];
    if clutter {
        nat_s *= clutter_shrink(v.a_p, v.a_r[3], u_clut_r, eye);
    }
    let p = mul_mv(&nat_r, [v.position[0] * nat_s, v.position[1] * nat_s, v.position[2] * nat_s]);
    let mut t = [p[0] + v.a_p[0], p[1] + v.a_p[1], p[2] + v.a_p[2]];
    let h = v.a_sway * nat_s;
    let ph = v.a_p[0] * 0.131 + v.a_p[2] * 0.173 + v.a_r[3] * 6.283;
    let wd = nat_wind(v.position, h, ph, v.a_leaf, u_wind);
    t[0] += wd[0];
    t[2] += wd[1];
    t
}

/// The patched `beginnormal_vertex`: `natR * normal` (the object normal; three then applies the normal matrix,
/// identity here). `vNN` is its normalisation.
pub fn nat_normal(normal: V3, a_r: [f64; 4]) -> V3 {
    mul_mv(&nat_rot(a_r), normal)
}

/// The patched `color_vertex`: the vertex colour times the instance colour times `uNatGain`.
pub fn nat_color(color: V3, a_c: V3, gain: f64) -> V3 {
    [color[0] * a_c[0] * gain, color[1] * a_c[1] * gain, color[2] * a_c[2] * gain]
}

/// The grass's `color_vertex` (RenderKit terrain on, the game's default): the vertex colour times the ground's own
/// grass mean at the root raised to 2.2 (`pow(rtGrassMean(aP.xz, aP.y), vec3(2.2))`: terrainmat.js `RT_GRASS_GLSL`, the
/// terrain port's), the instance colour, the gain and a per-tuft brightness `.78 + .44 fract(seed * 13.7)`.
pub fn grass_color(color: V3, grass_mean: V3, a_c: V3, gain: f64, seed: f64) -> V3 {
    let b = 0.78 + 0.44 * fract(seed * 13.7);
    let mut o = [0.0; 3];
    for i in 0..3 {
        o[i] = color[i] * (m::pow(grass_mean[i], 2.2) * a_c[i] * gain * b);
    }
    o
}

// ------------------------------------------------------------------------------------------------- nature: fragment

/// `natDoor()`: the screen-door threshold of a pixel (`gl_FragCoord.xy`), an interleaved gradient noise in [0, 1).
pub fn nat_door(frag: [f64; 2]) -> f64 {
    fract(52.9829189 * fract(frag[0].floor() * 0.06711056 + frag[1].floor() * 0.00583715))
}

/// The LOD weights at distance `d` from the eye: `wD` (the detail set's share) and `wN` (detail + mid).
pub fn nat_lod_weights(d: f64, lod: [f64; 4]) -> (f64, f64) {
    (1.0 - smoothstep(lod[0], lod[1], d), 1.0 - smoothstep(lod[2], lod[3], d))
}

/// Does a pixel of a set of `kind` survive the door? detail: door < wD; mid: wD <= door < wN; far: door >= wN;
/// clutter: always (it shrinks instead).
pub fn nat_door_keeps(kind: crate::nature::MatKind, d: f64, frag: [f64; 2], lod: [f64; 4]) -> bool {
    use crate::nature::MatKind;
    let (wd, wn) = nat_lod_weights(d, lod);
    let door = nat_door(frag);
    match kind {
        MatKind::Detail => door < wd,
        MatKind::Mid => !(door < wd || door >= wn),
        MatKind::Far => door >= wn,
        MatKind::Clutter => true,
    }
}

/// A leaf card's coverage: the atlas alpha `lt_a` held up in the small mips (`ts` = the larger of the uv's screen
/// derivatives in texels, `fwidth(vLUv) * (768, 256)`), sharpened to a one-pixel edge (`fw_la` = `fwidth` of the held-up
/// alpha: the GPU's derivative). None: discarded (under .3).
pub fn card_alpha(lt_a: f64, ts: f64, fw_la: f64) -> Option<f64> {
    let la = m::min(1.0, lt_a * (1.0 + 0.3 * m::max(0.0, m::log2(ts))));
    let aw = m::max(fw_la, 0.03);
    let la = clamp((la - 0.5) / aw + 0.5, 0.0, 1.0);
    if la < 0.3 { None } else { Some(la) }
}

/// The held-up alpha whose `fwidth` [`card_alpha`] takes (the first line of the card patch).
pub fn card_alpha_raw(lt_a: f64, ts: f64) -> f64 {
    m::min(1.0, lt_a * (1.0 + 0.3 * m::max(0.0, m::log2(ts))))
}

/// Leaf mottling: the diffuse colour's factor at world point `p` (`vNW`), clusters of lit and shaded foliage fixed in
/// the world; `card` = vCard (cards mottle less).
pub fn leaf_mottle(p: V3, card: f64) -> f64 {
    let q = [p[0] * 1.9, p[1] * 1.9, p[2] * 1.9];
    let mm = m::sin(q[0] + m::sin(q[1] * 1.3 + q[2] * 0.7) * 1.7)
        * m::sin(q[2] * 1.1 + m::sin(q[0] * 0.9 - q[1]) * 1.5)
        * 0.5
        + 0.5;
    mix(0.8 + 0.4 * mm, 0.9 + 0.2 * mm, card)
}

/// Light through the leaves (added to `gl_FragColor.rgb` after three's lighting, foliage only): the sun behind the
/// canopy (`pow(V.sun, 5) * .45` for the hulls), a wrap on the shaded side (`max(0, -N.sun) * .12`), and the cards'
/// yellow-green glow against the sun (`pow(sv, 3) * .55 + pow(sv, 12) * .5`, tinted (1.05, 1.2, .55)). `world` = vNW,
/// `nn` = vNN, `diffuse` the diffuse colour after the map and the mottling.
pub fn leaf_light(world: V3, eye: V3, nn: V3, card: f64, sun: V3, sun_col: V3, diffuse: V3) -> V3 {
    let v = normalize([world[0] - eye[0], world[1] - eye[1], world[2] - eye[2]]);
    let back = m::pow(m::max(dot(v, sun), 0.0), 5.0);
    let wrap = m::max(0.0, -dot(normalize(nn), sun)) * 0.12;
    let sv = m::max(dot(v, sun), 0.0);
    let cb = card * (m::pow(sv, 3.0) * 0.55 + m::pow(sv, 12.0) * 0.5);
    let tint = [1.05, 1.2, 0.55];
    let mut o = [0.0; 3];
    for i in 0..3 {
        o[i] = diffuse[i] * sun_col[i] * (back * 0.45 * (1.0 - card) + wrap + cb * tint[i]);
    }
    o
}

// ------------------------------------------------------------------------------------------------- outcrops

/// The outcrop's vertex: `ocR * (position * size) + aP.xyz` (no wind); its normal `ocR * normal`.
pub fn oc_vertex(position: V3, a_p: [f64; 4], a_r: [f64; 4]) -> V3 {
    let p = mul_mv(&nat_rot(a_r), [position[0] * a_p[3], position[1] * a_p[3], position[2] * a_p[3]]);
    [p[0] + a_p[0], p[1] + a_p[1], p[2] + a_p[2]]
}

/// Does an outcrop pixel survive? `wN = 1 - smoothstep(lod - 15, lod + 15, d)` splits near / far; the ring's edge
/// `Rz = min(R, 70 + 55 size)` fades every rock out over (.8 Rz, Rz). near: door < wN and door < wR; far: door >= wN
/// and door < wR. `oc_lod` = uOcLod (lod, 15, R, 0); `size` = vOS (aP.w).
pub fn oc_door_keeps(near: bool, d: f64, size: f64, frag: [f64; 2], oc_lod: [f64; 4]) -> bool {
    let wn = 1.0 - smoothstep(oc_lod[0] - oc_lod[1], oc_lod[0] + oc_lod[1], d);
    let rz = m::min(oc_lod[2], 70.0 + size * 55.0);
    let wr = 1.0 - smoothstep(rz * 0.8, rz, d);
    let dr = nat_door(frag);
    if near { !(dr >= wn || dr >= wr) } else { !(dr < wn || dr >= wr) }
}

/// The triplanar texture scale (per metre): the layer's tile (7 m for a layer index past 6.5, else 9 m) and a smaller
/// tile on small rocks (x1.6 at size 0 down to x1 at size 4), so a boulder is not a tiny cliff.
pub fn oc_tex_scale(layer: f64, size: f64) -> f64 {
    1.0 / (if layer > 6.5 { 7.0 } else { 9.0 }) * mix(1.6, 1.0, clamp(size / 4.0, 0.0, 1.0))
}

/// The triplanar blend weights of a normal: |N|^4, summed to 1 (x: the zy plane, y: xz, z: xy).
pub fn oc_tri_weights(n: V3) -> V3 {
    let nn = normalize(n);
    let b = [m::pow(nn[0].abs(), 4.0), m::pow(nn[1].abs(), 4.0), m::pow(nn[2].abs(), 4.0)];
    let s = b[0] + b[1] + b[2];
    [b[0] / s, b[1] / s, b[2] / s]
}

/// The rock's diffuse colour (linear) from the blended layer albedo `a` (already times `uTerK[layer]`), the blended
/// occlusion `ao`, the instance tint, the top sample's alpha `ay_a` (moss / grass on flat tops where it is high) and
/// the normal's y: `a = mix(a * tint, (.2, .3, .12) (.8 + .4 ay_a), top * .6)`, `* 1.6 (.8 + .2 ao) (.85 + .15
/// smoothstep(-.6, .4, N.y))`, then `pow(., 2.2)` (display to linear).
pub fn oc_colour(a: V3, ao: f64, tint: V3, ay_a: f64, n_y: f64) -> V3 {
    let top = smoothstep(0.55, 0.85, n_y) * smoothstep(0.4, 0.6, ay_a);
    let moss = [0.2, 0.3, 0.12];
    let mut o = [0.0; 3];
    for i in 0..3 {
        let c = mix(a[i] * tint[i], moss[i] * (0.8 + 0.4 * ay_a), top * 0.6);
        let d = c * 1.6 * (0.8 + 0.2 * ao) * (0.85 + 0.15 * smoothstep(-0.6, 0.4, n_y));
        o[i] = m::pow(d, 2.2);
    }
    o
}

/// The bumped world normal: the triplanar bump `b` (from the layers' normal maps) made tangent to the surface normal
/// and added at 1.6 (the shader then takes it to view space).
pub fn oc_normal(n: V3, bump: V3) -> V3 {
    let wn = normalize(n);
    let d = dot(bump, wn);
    let b = [bump[0] - wn[0] * d, bump[1] - wn[1] * d, bump[2] - wn[2] * d];
    normalize([wn[0] + b[0] * 1.6, wn[1] + b[1] * 1.6, wn[2] + b[2] * 1.6])
}

/// The triplanar bump from the three normal-map samples (`bx`, `by`, `bz`: rgba in 0..1, x / y used) and the weights.
pub fn oc_bump(bx: [f64; 2], by: [f64; 2], bz: [f64; 2], w: V3) -> V3 {
    [
        (by[0] - 0.5) * w[1] + (bz[0] - 0.5) * w[2],
        (bx[1] - 0.5) * w[0] + (bz[1] - 0.5) * w[2],
        (bx[0] - 0.5) * w[0] + (by[1] - 0.5) * w[1],
    ]
}

// ------------------------------------------------------------------------------------------------- GLSL text

/// `NATURE_TERRAIN_GLSL` verbatim (the terrain shader's near detail; uniforms `uNatK` = tier.micro, `uNatR` =
/// tier.microR; it needs RenderKit world's `rkN2` / `rkH2`).
pub const NATURE_TERRAIN_GLSL: &str = include_str!("nature_terrain.glsl");
