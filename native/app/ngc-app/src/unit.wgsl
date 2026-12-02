// The surface of every model part, look steps 4 and 5 (native/app/ngc-app/src/look.rs).
//
// A PORT of game/js/renderkit/detail.js as an extension of the engine's standard material: frameGLSL and bumpGLSL,
// and on them
// - step 4, the unit half (applyUnitDetail, unitGLSL, the roughness / metalness lines). A vehicle, aircraft or ship
//   is flat colour per face; this adds what a painted surface has between its edges: dust mottling, paint worn to
//   bare metal, panel lines, rain and oil streaks down the sides, grime underneath, a fine paint grain, roughness
//   that varies with all of it, and a bump from the same height. Camouflage is the kit's 3D pattern.
// - step 5, the world half (worldDetailShader, worldGLSL at the high tier). The built world is vertex-coloured
//   merged geometry with a surface CLASS per triangle (renderkit/surfclass.js, the attribute rkSurf); the class
//   picks plaster, concrete, sandbags, tarmac, painted steel, wood, brick, stone, clay tile, slate, corrugated
//   iron, earth, turf, canvas, worn markings or window glass, and the same attribute carries a baked occlusion.
//
// A material with neither (lamps, gauge faces, anything the JS does not patch) goes straight through to the
// standard lighting: the same picture as the engine's own material.
//
// Coordinates are the mesh's own (three's `position` attribute), so the pattern never swims on a moving unit. The
// adapter (model.rs mesh_of) hands them over in two channels the engine passes through untouched and a detailed
// part does not use: x and y as the SECOND UV SET, z as the vertex COLOUR'S ALPHA (a detailed material is opaque).
// The world position will not do: it is a 32-bit float, in steps of 0.12 mm at the home island and 1 mm at the
// air base 8 km out, too coarse to take a face's frame from or to lay 4 mm panel lines by. The world's rkSurf
// (class, occlusion 0..255) travels as the FIRST UV SET (the world's geometry has no UVs of its own).
//
// Noise is the JS's one generated 256 x 256 tile (ngc_geo::detailnoise, byte-identical), three fetches a fragment.
//
// Departures from the JS, each because of the shading language: the noise is fetched whether or not the fragment
// is inside the detail range (a fetch may not sit in a branch on a per-pixel value), and the bump's surface
// derivatives are taken in the mesh's space and turned to world space (the JS takes them in view space).
// Step 7, the texture sets (matlib.rs; a PORT of the world path of the JS's renderkit/matlib.js on its branch
// ngc/look-materials: rkMatClass, rkMatPlane, rkMatN, rkMatFinish, rkMatApply as the world calls it, the brick's pale
// mortar, rkMatSAA): where a surface class has a scanned set, the set is sampled in the face's frame at its real
// size and gives an albedo factor on the surface's own colour, a normal from its slopes, its roughness and
// occlusion, and dust in the hollows of up-facing surfaces; the procedural micro-pattern steps back (`mr`).
// Not carried from it: the generated layers (sandbags, painted steel, canvas keep the procedural detail), the
// decals, wetness, the unit path.
//
// Window glass is a departure in mechanism: the JS adds a sky reflection of its own after the lighting; here the
// pane is made a smooth dielectric whose normal wobbles a little, and the engine reflects the real sky and sun in it.
// Not carried: the medium tier (?rkdetail=1), the XR range.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::{STANDARD_MATERIAL_FLAGS_UNLIT_BIT, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_OPAQUE},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, lights},
    mesh_functions::get_world_from_local,
    mesh_bindings::mesh,
    decal::clustered::apply_decals,
}

#ifdef VISIBILITY_RANGE_DITHER
#import bevy_pbr::pbr_functions::visibility_range_dither;
#endif
// ---- ngc-appgfx: the sun's shadow by rays (rt.rs, rtsun.wgsl)
#import ngc1980::rtsun::{rt_weight, rt_begin, rt_end, rt_ao}

struct UnitParams {
    // x: 0 = no detail, 1 = a unit's, 2 = the world's; y: scale (a unit) or the class of geometry without rkSurf
    // (the world); z: dust (a unit) or 1 when the texture sets are on (the world); w: wear
    p0: vec4<f32>,
    // x: wetness, y: camouflage, z: panel size (m; 0 = none), w: streak
    p1: vec4<f32>,
    // x: the detail's range (m), y: bump strength, z: 1 = show the face kinds instead (a check), w: an interior's
    // share of the screen-space occlusion given back (0 = not an interior; look.rs INTERIOR says why)
    p2: vec4<f32>,
    dust_color: vec4<f32>,
    bare_color: vec4<f32>,
    camo_color: vec4<f32>,
    streak_color: vec4<f32>,
    // per texture set: the mean correction for r, g, b and the perceptual gain (matlib.rs)
    mat_k: array<vec4<f32>, 7>,
    // x: look step 15, the light the ground throws back (0 = off); y: look step 17, the baked occlusion's share
    p3: vec4<f32>,
}

#ifdef BINDLESS
#import bevy_render::bindless::{bindless_samplers_filtering, bindless_textures_2d, bindless_textures_2d_array}

// where this extension's resources are in the shared arrays (look.rs: the index table's entries 50 to 56)
struct UnitIndices {
    params: u32,
    noise: u32,
    noise_sampler: u32,
    mat_a: u32,
    mat_a_sampler: u32,
    mat_b: u32,
    mat_b_sampler: u32,
    // ngc-appgfx: the rays' texture (look.rs entries 57, 58)
    rt_mask: u32,
    rt_mask_sampler: u32,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage> unit_indices: array<UnitIndices>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<storage> unit_array: array<UnitParams>;
#else   // BINDLESS
@group(#{MATERIAL_BIND_GROUP}) @binding(50) var<uniform> unit_data: UnitParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(51) var noise_tile: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(52) var noise_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(53) var mat_a_tex: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(54) var mat_a_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(55) var mat_b_tex: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(56) var mat_b_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(57) var rt_mask_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(58) var rt_mask_sampler: sampler;
#endif  // BINDLESS

// ---- ngc-appgfx: the rays' texel at this pixel (rt.rs)
fn rt_texel(p: vec2<f32>, slot: u32) -> vec4<f32> {
    let c = vec2<i32>(p);
#ifdef BINDLESS
    let size = vec2<i32>(textureDimensions(bindless_textures_2d[unit_indices[slot].rt_mask]));
    if c.x < 0 || c.y < 0 || c.x >= size.x || c.y >= size.y {
        return vec4<f32>(0.0);
    }
    return textureLoad(bindless_textures_2d[unit_indices[slot].rt_mask], c, 0);
#else   // BINDLESS
    let size = vec2<i32>(textureDimensions(rt_mask_tex));
    if c.x < 0 || c.y < 0 || c.x >= size.x || c.y >= size.y {
        return vec4<f32>(0.0);
    }
    return textureLoad(rt_mask_tex, c, 0);
#endif  // BINDLESS
}

// the noise tile at uv (`slot` is the material's slot in bindless mode)
fn noise_at(uv: vec2<f32>, slot: u32) -> vec4<f32> {
#ifdef BINDLESS
    return textureSample(
        bindless_textures_2d[unit_indices[slot].noise],
        bindless_samplers_filtering[unit_indices[slot].noise_sampler],
        uv,
    );
#else   // BINDLESS
    return textureSample(noise_tile, noise_sampler, uv);
#endif  // BINDLESS
}

// ---- the texture sets (matlib.rs LAYERS, in the arrays' order)
const M_NONE: i32 = -1;
const M_CONCRETE: i32 = 0;
const M_CFLOOR: i32 = 1;
const M_PLASTER: i32 = 2;
const M_BRICK: i32 = 3;
const M_ASPHALT: i32 = 4;
const M_DIRT: i32 = 5;
const M_WOOD: i32 = 6;

// A set's two fetches at a layer, with the uv's screen derivatives.
struct MatFetch {
    a: vec4<f32>,
    b: vec4<f32>,
}
fn mat_fetch(layer: i32, uv: vec2<f32>, du: vec2<f32>, dv: vec2<f32>, slot: u32) -> MatFetch {
    var f: MatFetch;
#ifdef BINDLESS
    f.a = textureSampleGrad(
        bindless_textures_2d_array[unit_indices[slot].mat_a],
        bindless_samplers_filtering[unit_indices[slot].mat_a_sampler],
        uv, layer, du, dv,
    );
    f.b = textureSampleGrad(
        bindless_textures_2d_array[unit_indices[slot].mat_b],
        bindless_samplers_filtering[unit_indices[slot].mat_b_sampler],
        uv, layer, du, dv,
    );
#else   // BINDLESS
    f.a = textureSampleGrad(mat_a_tex, mat_a_sampler, uv, layer, du, dv);
    f.b = textureSampleGrad(mat_b_tex, mat_b_sampler, uv, layer, du, dv);
#endif  // BINDLESS
    return f;
}

// rkMatClass: the surface class's set (a concrete floor takes the floor scan); M_NONE: procedural detail only
fn mat_class(c: f32, kind: f32) -> i32 {
    if c == S_CONCRETE {
        if kind == 0.0 {
            return M_CFLOOR;
        }
        return M_CONCRETE;
    }
    if c == S_PLASTER {
        return M_PLASTER;
    }
    if c == S_BRICK {
        return M_BRICK;
    }
    if c == S_TARMAC || c == S_MARKING {
        return M_ASPHALT;
    }
    if c == S_WOOD {
        return M_WOOD;
    }
    if c == S_EARTH {
        return M_DIRT;
    }
    return M_NONE;
}

// matlib.rs LAYERS: x 1 / tile (m), y slope strength, z the set's share of the roughness, w albedo strength
fn mat_t(layer: i32) -> vec4<f32> {
    var t = array<vec4<f32>, 7>(
        vec4<f32>(1.0 / 2.16, 1.0, 0.5, 1.0),
        vec4<f32>(1.0 / 2.0, 1.0, 0.5, 1.0),
        vec4<f32>(1.0 / 2.0, 0.8, 0.4, 1.0),
        vec4<f32>(1.0 / 3.0, 1.0, 0.5, 1.0),
        vec4<f32>(1.0 / 2.08, 1.0, 0.6, 1.0),
        vec4<f32>(1.0 / 2.0, 1.0, 0.6, 1.0),
        vec4<f32>(1.0 / 1.6, 1.0, 0.6, 1.0),
    );
    return t[layer];
}
// x occlusion strength, y the response to dust
fn mat_w(layer: i32) -> vec2<f32> {
    var w = array<vec2<f32>, 7>(
        vec2<f32>(0.7, 0.5),
        vec2<f32>(0.7, 0.5),
        vec2<f32>(0.6, 0.4),
        vec2<f32>(0.5, 0.3),
        vec2<f32>(0.6, 0.4),
        vec2<f32>(0.7, 0.0),
        vec2<f32>(0.7, 0.4),
    );
    return w[layer];
}

// rkMatN: the set's slopes (b.xy) as a normal round `nv`, in the frame the uv's and the position's screen
// derivatives span (`dp2perp` = cross(dP/dy, nv), `dp1perp` = cross(nv, dP/dx), all as OpenGL takes them: y up)
fn mat_n(b: vec4<f32>, dp2perp: vec3<f32>, dp1perp: vec3<f32>, du: vec2<f32>, dv: vec2<f32>, nv: vec3<f32>, strength: f32) -> vec3<f32> {
    let t = dp2perp * du.x + dp1perp * dv.x;
    let bt = dp2perp * du.y + dp1perp * dv.y;
    let im = inverseSqrt(max(max(dot(t, t), dot(bt, bt)), 1e-24));
    let sl = (b.xy * 2.0 - 1.0) * strength;
    return normalize(t * (im * sl.x) + bt * (im * sl.y) + nv);
}
// rkMatGain: the perceptual gain at full strength while texels are about pixel-sized, gone by the mip where 32
// texels share a pixel; tp: texels a pixel
fn mat_gain(g: f32, tp: f32) -> f32 {
    return mix(g, 1.0, smoothstep(1.0, 5.0, log2(max(tp, 1e-3))));
}
// rkMatSAA (Tokuyoshi and Kaplanyan 2019): the shading normal's screen variance widens the highlight, so a
// normal-mapped surface far off does not sparkle
fn mat_saa(n: vec3<f32>, rough: f32) -> f32 {
    let ddx = dpdx(n);
    let ddy = dpdy(n);
    let v = 0.25 * (dot(ddx, ddx) + dot(ddy, ddy));
    let a2 = rough * rough * rough * rough + min(2.0 * v, 0.18);
    return sqrt(sqrt(a2));
}

// ---- ngc-appgfx BEGIN: relief, what tessellation is for without a tessellation stage (findings/native-app-gfx.md)
// Parallax occlusion with its own shadow on the texture sets: the set's height (array A's alpha, 1 = the top) is
// taken as a real depth below the face, the eye's ray is marched down into it in the face's frame and the colour,
// slopes, roughness and occlusion are read where it meets the surface; then a short march from there towards the sun
// says whether the relief itself hides it. Silhouettes stay flat (a wall's edge, a road's kerb line), and the depth
// written is the face's, so the occlusion and the contact shadows see the flat face.
// Each set's depth (m) at full strength: brick joints, the dirt's clods, concrete's pitting, the boards' gaps.
fn relief_depth(layer: i32) -> f32 {
    var d = array<f32, 7>(0.006, 0.004, 0.003, 0.016, 0.006, 0.014, 0.007);
    return d[layer];
}
fn mat_height(layer: i32, uv: vec2<f32>, du: vec2<f32>, dv: vec2<f32>, slot: u32) -> f32 {
#ifdef BINDLESS
    return textureSampleGrad(
        bindless_textures_2d_array[unit_indices[slot].mat_a],
        bindless_samplers_filtering[unit_indices[slot].mat_a_sampler],
        uv, layer, du, dv,
    ).a;
#else   // BINDLESS
    return textureSampleGrad(mat_a_tex, mat_a_sampler, uv, layer, du, dv).a;
#endif  // BINDLESS
}
struct Relief {
    uv: vec2<f32>,
    // the sun's share the relief lets through (1 = all)
    sun: f32,
}
// `vt`, `lt`: the directions to the eye and to the sun in the face's frame (u, v, out of the face); `depth`: the
// relief's full depth in the set's texture units
fn relief_march(layer: i32, uv0: vec2<f32>, du: vec2<f32>, dv: vec2<f32>, vt: vec3<f32>, lt: vec3<f32>, depth: f32, slot: u32) -> Relief {
    var r: Relief;
    r.uv = uv0;
    r.sun = 1.0;
    if depth <= 0.0 || vt.z <= 0.02 {
        return r;
    }
    // the uv's travel from the top to the full depth along the eye's ray (bounded: a ray along the face would go
    // on for ever)
    let delta = -vt.xy / max(vt.z, 0.12) * depth;
    // more steps the more grazing the view: 6 head-on, 24 at a grazing angle
    let n = i32(mix(24.0, 6.0, clamp(vt.z, 0.0, 1.0)));
    let step = 1.0 / f32(n);
    var d_prev = 0.0;
    var gap_prev = -(1.0 - mat_height(layer, uv0, du, dv, slot));
    var d_hit = 1.0;
    for (var i = 1; i <= 24; i = i + 1) {
        if i > n {
            break;
        }
        let d = f32(i) * step;
        // (depth of the ray) - (depth of the surface): > 0 once the ray is under the surface
        let gap = d - (1.0 - mat_height(layer, uv0 + delta * d, du, dv, slot));
        if gap >= 0.0 {
            // between the last two steps, where the two lines cross
            let t = gap_prev / (gap_prev - gap);
            d_hit = mix(d_prev, d, clamp(t, 0.0, 1.0));
            break;
        }
        d_prev = d;
        gap_prev = gap;
    }
    r.uv = uv0 + delta * d_hit;
    // the relief's own shadow: from the point found, up towards the sun, six steps to the top
    if lt.z > 0.02 {
        let up = lt.xy / max(lt.z, 0.12) * depth;
        var lit = 1.0;
        for (var j = 1; j <= 6; j = j + 1) {
            let rise = d_hit * f32(j) / 6.0;
            let at = d_hit - rise;
            let surf = 1.0 - mat_height(layer, r.uv + up * rise, du, dv, slot);
            // how far the surface stands above the ray (in the relief's depth units): soft over an eighth of it
            lit = min(lit, 1.0 - clamp((at - surf) * 8.0, 0.0, 1.0));
        }
        r.sun = lit;
    }
    return r;
}
// ---- ngc-appgfx END

// Look step 15: what the ground sends back of the light that falls on it (grass and soil in daylight, linear).
const GROUND_ALBEDO: vec3<f32> = vec3<f32>(0.105, 0.125, 0.07);

// Occlusion shallower than this is taken as none (see the fragment function).
const AO_CEILING: f32 = 0.88;

// renderkit/detail.js commonGLSL
fn rk_h2(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
// 0 where a pattern of this period would alias at this pixel footprint, 1 where it is well resolved
fn rk_aa(fw: f32, period: f32) -> f32 {
    return 1.0 - smoothstep(0.18 * period, 0.5 * period, fw);
}
// a soft line mask: 1 on the line (half width w), band-limited by the pixel footprint fw
fn rk_line(dist: f32, w: f32, fw: f32) -> f32 {
    return 1.0 - smoothstep(w, w + max(fw, 1e-4), dist);
}

// renderkit/glsl.js noiseGLSL (the camouflage's pattern)
fn rk_hash(p0: vec3<f32>) -> f32 {
    var p = fract(p0 * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}
fn rk_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(rk_hash(i), rk_hash(i + vec3<f32>(1.0, 0.0, 0.0)), f.x),
            mix(rk_hash(i + vec3<f32>(0.0, 1.0, 0.0)), rk_hash(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y),
        mix(mix(rk_hash(i + vec3<f32>(0.0, 0.0, 1.0)), rk_hash(i + vec3<f32>(1.0, 0.0, 1.0)), f.x),
            mix(rk_hash(i + vec3<f32>(0.0, 1.0, 1.0)), rk_hash(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y),
        f.z);
}
fn rk_fbm(p: vec3<f32>) -> f32 {
    return rk_noise(p) * 0.57 + rk_noise(p * 2.03 + 7.1) * 0.28 + rk_noise(p * 4.11 + 19.7) * 0.15;
}

// ---- renderkit/detail.js worldGLSL (the high tier): the built world's surfaces by class.
// renderkit/surfclass.js SURF
const S_GENERIC: f32 = 0.0;
const S_PLASTER: f32 = 1.0;
const S_CONCRETE: f32 = 2.0;
const S_BAG: f32 = 3.0;
const S_TARMAC: f32 = 4.0;
const S_METAL: f32 = 5.0;
const S_WOOD: f32 = 6.0;
const S_BRICK: f32 = 7.0;
const S_TILE: f32 = 8.0;
const S_SLATE: f32 = 9.0;
const S_CORRUGATED: f32 = 10.0;
const S_EARTH: f32 = 11.0;
const S_STONE: f32 = 12.0;
const S_PLAIN: f32 = 13.0;
const S_CANVAS: f32 = 14.0;
const S_TURF: f32 = 15.0;
const S_MARKING: f32 = 16.0;
const S_GLASS: f32 = 17.0;

// What a class makes of a surface point.
struct WorldOut {
    // the colour (the base where the detail has faded out)
    col: vec3<f32>,
    // bump height (m)
    h: f32,
    // roughness offset
    rgh: f32,
}

// `c` the class, `base` the surface's colour, `uv` / `fw` / `kind` / `t` the face frame, `op` the mesh's own position,
// `na` / `nb` / `ns` the three shared noise fetches (stretched), `gr` the wood grain's fetch, `lod` the range fade.
fn world_detail(
    c: f32,
    base: vec3<f32>,
    uv: vec2<f32>,
    fw: f32,
    kind: f32,
    t: vec2<f32>,
    op: vec3<f32>,
    na: vec4<f32>,
    nb: vec4<f32>,
    ns: vec4<f32>,
    gr_in: f32,
    lod: f32,
    // 1 where a texture set carries the fine detail (matlib.js rkMR)
    mr: f32,
) -> WorldOut {
    var o: WorldOut;
    o.col = base;
    o.h = 0.0;
    o.rgh = 0.0;
    if !(lod > 0.001 && c != S_PLAIN) {
        return o;
    }
    var col = base;
    var k = 1.0;
    let b1 = na.r;      // blotches: stains, recoats, damp
    let b2 = na.g;
    let g1 = nb.g;      // grain
    let sp = nb.b;      // speckle
    let lump = nb.r;    // lumps
    let a_g = rk_aa(fw, 0.05) * (1.0 - mr);
    let a_s = rk_aa(fw, 0.012) * (1.0 - mr);
    // (the plank scan has its own grain)
    let gr = mix(gr_in, 0.5, mr);
    // rain streaks down any wall, stronger where the blotch noise is high
    var st = 0.0;
    if kind == 1.0 {
        st = smoothstep(0.6, 0.9, ns.r) * (0.6 + 0.4 * b1);
    }
    var h = 0.0;
    var rgh = 0.0;
    if c == S_GLASS {
        // glass: no pattern (its reflection is the engine's, see the fragment function)
        st = 0.0;
    } else if c == S_PLASTER {
        k = (0.88 + 0.24 * b1) * (0.96 + 0.08 * b2) * (1.0 - 0.09 * st) * (1.0 + (sp - 0.5) * 0.08 * a_s);
        h = (g1 - 0.5) * 0.004 * (1.0 - 0.5 * mr) + (sp - 0.5) * 0.0008 * a_s;
    } else if c == S_CONCRETE {
        k = (0.85 + 0.3 * b1) * (0.95 + 0.1 * b2) * (0.94 + 0.12 * lump) * (1.0 - 0.18 * st);
        // air holes: small round pits
        let pore = smoothstep(0.9, 0.97, sp) * a_s * smoothstep(0.3, 0.6, lump);
        k *= 1.0 - 0.35 * pore;
        h = (g1 - 0.5) * 0.003 - pore * 0.0015;
        if kind == 1.0 {
            // form-work lines
            let fl = abs(fract(uv.y / 1.2) - 0.5) * 1.2;
            // (the board-formed scan has its own)
            k *= 1.0 - 0.1 * rk_line(0.6 - fl, 0.006, fw) * rk_aa(fw, 0.1) * (1.0 - mr);
        } else if kind == 0.0 {
            // slab joints
            let jx = abs(fract(uv.x / 4.0) - 0.5) * 4.0;
            let jz = abs(fract(uv.y / 4.0) - 0.5) * 4.0;
            let j = max(rk_line(2.0 - jx, 0.01, fw), rk_line(2.0 - jz, 0.01, fw)) * rk_aa(fw, 0.2);
            k *= 1.0 - 0.3 * j;
            h -= j * 0.004;
        }
        rgh = 0.06 * (b1 - 0.5);
    } else if c == S_BAG {
        // woven poly / hessian: each bag a pillow (rounded top and bottom edges, the rows 0.3 m from the site's
        // ground), lumpy fill, mud and bleaching
        let wv = (sp - 0.5) * a_s;
        var pil = 1.0;
        if kind == 1.0 {
            pil = sin(3.14159 * fract(op.y / 0.3)) * rk_aa(fw, 0.12);
        }
        k = (0.84 + 0.3 * lump) * (0.92 + 0.16 * b2) * (0.93 + 0.14 * g1) * (1.0 + 0.12 * wv) * (0.74 + 0.3 * pil);
        h = (lump - 0.5) * 0.02 + (g1 - 0.5) * 0.014 + pil * 0.03 + wv * 0.0003;
        col = mix(base, base * vec3<f32>(1.06, 0.98, 0.86), smoothstep(0.45, 0.75, b1) * 0.6);
        rgh = 0.03;
    } else if c == S_TARMAC {
        let ag = sp;    // aggregate chips
        k = (0.8 + 0.34 * b1) * (0.95 + 0.1 * b2) * (1.0 + (ag - 0.5) * 0.4 * a_s);
        // cracks along ridge lines
        let crack = (1.0 - smoothstep(0.015, 0.015 + fw * 0.1, na.a)) * rk_aa(fw, 0.08) * smoothstep(0.3, 0.7, b2);
        // oil / tyre stains: few, soft-edged
        let oil = smoothstep(0.84, 0.98, b2) * smoothstep(0.4, 0.8, b1);
        k *= (1.0 - 0.5 * crack) * (1.0 - 0.24 * oil);
        h = (ag - 0.5) * 0.0025 * a_s - crack * 0.006;
        rgh = -0.25 * oil + 0.04 * (ag - 0.5);
    } else if c == S_METAL {
        // painted steel: mottled paint, rust running down from fixings, chipped to primer / bare steel
        k = (0.9 + 0.2 * b1) * (0.97 + 0.06 * g1);
        var rs = 0.0;
        if kind == 1.0 {
            rs = smoothstep(0.62, 0.85, ns.g);
        }
        let chip = smoothstep(0.82, 0.9, b2 * 0.6 + g1 * 0.4) * a_g;
        col = mix(base, vec3<f32>(0.16, 0.075, 0.035), rs * 0.45);
        col = mix(col, vec3<f32>(0.2, 0.2, 0.19), chip * 0.7);
        h = (g1 - 0.5) * 0.0015 - chip * 0.0006;
        rgh = 0.12 * rs - 0.2 * chip;
    } else if c == S_WOOD {
        // boards along the face's horizontal, grain along them, dark gaps
        let bd = abs(fract(uv.y / 0.18) - 0.5) * 0.18;
        let gap = rk_line(0.09 - bd, 0.004, fw) * rk_aa(fw, 0.04) * (1.0 - mr);
        let tone = mix(rk_h2(vec2<f32>(floor(uv.y / 0.18), 3.0)), 0.5, mr);
        k = (0.78 + 0.3 * gr + 0.18 * tone) * (1.0 - 0.45 * gap) * (0.92 + 0.16 * b1);
        // silvered, weathered boards
        col = mix(base, base * vec3<f32>(0.78, 0.8, 0.84), smoothstep(0.45, 0.75, b1) * 0.5);
        h = gr * 0.0015 - gap * 0.004;
    } else if c == S_BRICK || c == S_STONE {
        let st2 = c == S_STONE;
        var bs = vec2<f32>(0.225, 0.075);
        if st2 {
            bs = vec2<f32>(0.52, 0.3);
        }
        var a_b = 0.0;
        if kind == 1.0 {
            // (the brick scan has its own courses)
            a_b = rk_aa(fw, bs.y) * (1.0 - mr);
        }
        let row = floor(uv.y / bs.y);
        var bx = uv.x / bs.x + 0.5 * (row - 2.0 * floor(row / 2.0));
        if st2 {
            bx += rk_h2(vec2<f32>(row, 5.0));
        }
        let cell = vec2<f32>(floor(bx), row);
        let mx = min(fract(bx), 1.0 - fract(bx)) * bs.x;
        let my = min(fract(uv.y / bs.y), 1.0 - fract(uv.y / bs.y)) * bs.y;
        var mw = 0.005;
        if st2 {
            mw = 0.012;
        }
        let mort = rk_line(min(mx, my), mw, fw) * a_b;
        let tint = rk_h2(cell);
        if st2 {
            k = 0.78 + 0.4 * tint;
        } else {
            k = 0.84 + 0.3 * tint;
        }
        k *= (0.9 + 0.2 * b1) * (0.96 + 0.08 * g1);
        // mortar: pale lime; stone joints dark
        if st2 {
            col = mix(base, base * 0.55, mort);
        } else {
            col = mix(base, vec3<f32>(0.42, 0.4, 0.36), mort);
            // a few redder / browner bricks
            col *= mix(vec3<f32>(1.0), vec3<f32>(1.08, 0.94, 0.9), (tint - 0.5) * a_b);
        }
        k = mix(1.0, k, max(a_b, 0.35)) * (1.0 - 0.14 * st);
        var relief = 0.004;
        if st2 {
            relief = 0.012;
        }
        h = (1.0 - mort) * relief * a_b + (g1 - 0.5) * 0.002;
        rgh = 0.04 * mort;
    } else if c == S_TILE || c == S_SLATE {
        let sl = c == S_SLATE;
        var ts = vec2<f32>(0.27, 0.19);
        if sl {
            ts = vec2<f32>(0.3, 0.15);
        }
        var a_t = 0.0;
        if kind == 2.0 {
            a_t = rk_aa(fw, ts.y);
        }
        let crs = uv.y / ts.y;
        let fr = fract(crs);
        let row = floor(crs);
        let tx = uv.x / ts.x + 0.5 * (row - 2.0 * floor(row / 2.0));
        let tint = rk_h2(vec2<f32>(floor(tx), row));
        // the course above overlaps and shades this one
        let shadow = smoothstep(0.7, 1.0, fr);
        let joint = rk_line(min(fract(tx), 1.0 - fract(tx)) * ts.x, 0.004, fw);
        var tone = 0.8 + 0.36 * tint;
        if sl {
            tone = 0.86 + 0.24 * tint;
        }
        k = (tone * (1.0 - 0.35 * shadow) * (1.0 - 0.3 * joint) - 1.0) * a_t + 1.0;
        k *= 0.88 + 0.24 * b1;
        // lichen / moss
        col = mix(base, base * vec3<f32>(0.85, 1.0, 0.7), smoothstep(0.7, 0.92, b2) * 0.45);
        var lap = 0.015;
        if sl {
            lap = 0.008;
        }
        h = (fr * lap - joint * 0.002) * a_t;
        if sl {
            rgh = -0.08;
        }
    } else if c == S_CORRUGATED {
        let a_c = rk_aa(fw, 0.076);
        // ridges across the face's horizontal (round a quonset arc, down a wall)
        let rip = sin(dot(op.xz, t) * 82.67);
        k = (0.88 + 0.24 * b1) * (1.0 + 0.06 * rip * a_c);
        let rs = smoothstep(0.6, 0.85, ns.g);
        col = mix(base, vec3<f32>(0.2, 0.09, 0.04), rs * 0.35);
        h = rip * 0.009 * a_c;
        rgh = 0.1 * rs;
    } else if c == S_EARTH || c == S_TURF {
        // pebbles / clods
        let pb = smoothstep(0.86, 0.95, lump * 0.4 + sp * 0.6) * a_g;
        k = (0.76 + 0.44 * b1) * (0.88 + 0.24 * g1) * (1.0 + 0.25 * pb);
        if c == S_TURF {
            // dry patches
            col = mix(base, base * vec3<f32>(1.15, 1.05, 0.7), smoothstep(0.65, 0.9, b2) * 0.6);
        }
        h = (g1 - 0.5) * 0.01 + pb * 0.008;
    } else if c == S_CANVAS {
        let wv = (sp - 0.5) * a_s;
        k = (0.84 + 0.32 * b1) * (1.0 + 0.1 * wv) * (0.94 + 0.12 * g1);
        h = wv * 0.0002 + (g1 - 0.5) * 0.004;
    } else if c == S_MARKING {
        // worn road / pad paint: broken up by traffic, the surface underneath showing through
        let wear = smoothstep(0.6, 0.75, b2 * 0.55 + g1 * 0.45);
        col = mix(base, vec3<f32>(0.07, 0.07, 0.075), wear * 0.75);
        k = 0.92 + 0.12 * b1;
        h = (1.0 - wear) * 0.0008;
        rgh = -0.06;
    } else {
        // GENERIC: painted / rendered anything: a fine grain and gentle mottling
        k = (0.92 + 0.16 * b1) * (0.97 + 0.06 * g1) * (1.0 - 0.1 * st);
        h = (g1 - 0.5) * 0.0015;
    }
    // soffits / overhang undersides: damp, cobwebs, no sky
    if kind == 3.0 {
        k *= 0.8;
    }
    o.col = mix(base, col * k, lod);
    o.h = h;
    o.rgh = rgh * lod;
    return o;
}

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_output;

#ifdef VISIBILITY_RANGE_DITHER
    visibility_range_dither(in.position, in.visibility_range_dither);
#endif

#ifdef BINDLESS
    let slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let unit = unit_array[unit_indices[slot].params];
#else   // BINDLESS
    let slot = 0u;
    let unit = unit_data;
#endif  // BINDLESS

    // the mesh's own position, out of the second UV set and the colour's alpha (see the head of this file)
    var detailed = false;
    var op = vec3<f32>(0.0);
    // the world's rkSurf: class, baked occlusion 0..255
    var surf = vec2<f32>(0.0);
#ifdef VERTEX_UVS_B
#ifdef VERTEX_COLORS
    if unit.p0.x > 0.5 {
        detailed = true;
        op = vec3<f32>(in.uv_b, in.color.a);
        in.color.a = 1.0;
#ifdef VERTEX_UVS_A
        surf = in.uv;
#endif
    }
#endif
#endif
    let world = unit.p0.x > 1.5;

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
    apply_decals(&pbr_input);

    // The engine's ambient occlusion reads depths kept as 16-bit floats (steps of a thousandth of the distance:
    // 1.2 cm at 12 m). On a flat wall seen at an angle those steps are false horizons, and the occlusion comes out
    // in diagonal bands a few percent deep (found 2026-11-13 on the village's shaded walls; more samples do not
    // help, it is not noise). Occlusion that shallow is cut off: what is left is stretched back to the full range,
    // so creases and the ground under a hull darken as before.
    pbr_input.diffuse_occlusion = saturate(pbr_input.diffuse_occlusion / AO_CEILING);
    pbr_input.specular_occlusion = saturate(pbr_input.specular_occlusion / AO_CEILING);

    // a cockpit's interior: most of the screen-space occlusion is given back (look.rs INTERIOR)
    if unit.p2.w > 0.0 {
        pbr_input.diffuse_occlusion = mix(pbr_input.diffuse_occlusion, vec3<f32>(1.0), unit.p2.w);
        pbr_input.specular_occlusion = mix(pbr_input.specular_occlusion, 1.0, unit.p2.w);
    }

#ifdef VERTEX_TANGENTS
    // Look step 17: the occlusion baked into the model (bake.rs: how much of each vertex's hemisphere the model
    // itself fills, in the tangent's w). It is taken off the fill light only (the sky's, and the ground's of step
    // 15): the sun has its own shadows. Where the screen-space occlusion already found the crease the deeper of
    // the two counts, not their product.
    if unit.p3.y > 0.0 {
        let baked = mix(1.0, clamp(abs(in.world_tangent.w), 0.0, 1.0), unit.p3.y);
        pbr_input.diffuse_occlusion = min(pbr_input.diffuse_occlusion, vec3<f32>(baked));
        pbr_input.specular_occlusion = min(pbr_input.specular_occlusion, mix(1.0, baked, 0.6));
    }
#endif

    // ---- ngc-appgfx BEGIN: the rays' texel at this pixel (rt.rs); their occlusion where it is deeper (rtsun.wgsl)
    let rt_m = rt_texel(in.position.xy, slot);
    // (the occlusion rays are two a pixel: their share is averaged over the pixel and its four neighbours)
    var rt_a = rt_m;
    rt_a.g = (2.0 * rt_m.g + rt_texel(in.position.xy + vec2<f32>(1.0, 0.0), slot).g
        + rt_texel(in.position.xy - vec2<f32>(1.0, 0.0), slot).g + rt_texel(in.position.xy + vec2<f32>(0.0, 1.0), slot).g
        + rt_texel(in.position.xy - vec2<f32>(0.0, 1.0), slot).g) / 6.0;
    rt_ao(&pbr_input, rt_a);
    // ---- ngc-appgfx END

    var kind_shown = vec3<f32>(0.0);
    // ngc-appgfx: the share of the sun the relief lets through (relief_march; 1 = all)
    var relief_sun = 1.0;
    if detailed {
        let scale = unit.p0.y;
        let dust = unit.p0.z;
        let wear = unit.p0.w;
        let wet = clamp(unit.p1.x, 0.0, 1.0);
        let camo = unit.p1.y;
        let panel = unit.p1.z;
        let streak = unit.p1.w;
        let far = unit.p2.x;
        let streak_col = unit.streak_color.rgb;

        // ---- frameGLSL: the face's frame from its geometric normal, in the mesh's space
        // (the screen's y runs down here and up in WebGL: the cross product is turned over to give the same normal,
        // the one towards the eye)
        let dx = dpdx(op);
        let dy = dpdy(op);
        var n = cross(dy, dx);
        let nl = length(n);
        if nl > 0.0 {
            n = n / nl;
        } else {
            n = vec3<f32>(0.0, 1.0, 0.0);
        }
        let an = abs(n);
        let nxz = length(n.xz);
        var t = vec2<f32>(1.0, 0.0);
        if nxz > 0.02 {
            t = normalize(vec2<f32>(-n.z, n.x));
        }
        // 0 floor, 1 wall, 2 slope, 3 underside
        var kind = 2.0;
        if n.y > 0.93 {
            kind = 0.0;
        } else if n.y < -0.5 {
            kind = 3.0;
        } else if an.y < 0.3 {
            kind = 1.0;
        }
        var uv = op.xz;
        if kind == 1.0 {
            uv = vec2<f32>(dot(op.xz, t), op.y);
        } else if kind == 2.0 {
            uv = vec2<f32>(dot(op.xz, t), op.y / max(nxz, 0.2));
        }
        let fw2 = fwidth(uv);
        let fw = max(fw2.x, fw2.y);
        // the face uv's and the surface's screen derivatives (the surface's are the mesh-space ones turned to world
        // space by the mesh's matrix: exact; the world position's own are too coarse)
        let uv_dx = dpdx(uv);
        let uv_dy = dpdy(uv);
        let m = get_world_from_local(in.instance_index);
        let m3 = mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
        let px = m3 * dx;
        let py = m3 * dy;
        let dist = distance(view.world_position, in.world_position.xyz);
        let lod = 1.0 - smoothstep(far * 0.55, far, dist);
        var h = 0.0;      // bump height (m)
        var rgh = 0.0;    // roughness offset
        // a unit's seed; the world's is its class's (the class is the same at a triangle's three corners)
        var seed = vec2<f32>(0.71, 0.23);
        var cls = 0.0;
        if world {
            cls = floor(surf.x + 0.5);
            if cls < 0.5 {
                cls = unit.p0.y;
            }
            seed = vec2<f32>(0.37, 0.11) * cls;
        }
        // 20 m tile: r 5..1.2 m blotches, g 1.2..0.3 m, a ridges
        var na = noise_at(uv * 0.05 + seed, slot);
        // 4 m tile: r 1 m..25 cm, g 25..6 cm, b 1.6 cm speckle
        var nb = noise_at(uv * 0.25 + seed.yx + 0.5, slot);
        // stretched down the face: rain / rust runs
        var ns = noise_at(vec2<f32>(uv.x * 0.45, uv.y * 0.03) + seed, slot);
        // a fourth fetch: a unit's dust mottle (r), the world's wood grain along the boards (g)
        var fourth_at = uv * scale * 0.05 + 0.3;
        if world {
            fourth_at = vec2<f32>(uv.x * 0.03, uv.y * 1.2);
        }
        let fourth = noise_at(fourth_at, slot);
        let mottle = fourth.r;
        // the pane's wobble is taken from the fine fetch before it is stretched
        let wobble = nb.rg - 0.5;
        if lod > 0.001 {
            // value-noise fbm sits in about .3-.7: stretched to the full range
            na = vec4<f32>(smoothstep(vec2<f32>(0.22), vec2<f32>(0.78), na.rg), na.b, na.a);
            nb = vec4<f32>(smoothstep(vec2<f32>(0.22), vec2<f32>(0.78), nb.rg), nb.b, nb.a);
            ns = vec4<f32>(smoothstep(vec2<f32>(0.25), vec2<f32>(0.75), ns.rg), ns.b, ns.a);
        } else {
            na = vec4<f32>(0.5);
            nb = vec4<f32>(0.5);
            ns = vec4<f32>(0.5);
        }

        if world {
            // ---- worldGLSL, then the baked contact occlusion
            // the class's texture set, if it has one and step 7 is on
            var layer = M_NONE;
            if unit.p0.z > 0.5 {
                layer = mat_class(cls, kind);
            }
            var mr = 0.0;
            if layer != M_NONE {
                mr = 1.0;
            }
            let wo = world_detail(cls, pbr_input.material.base_color.rgb, uv, fw, kind, t, op, na, nb, ns, fourth.g, lod, mr);
            var lit = wo.col * (1.0 - surf.y / 255.0);
            h = wo.h;
            var rough = clamp(pbr_input.material.perceptual_roughness + wo.rgh, 0.05, 1.0);
            if layer != M_NONE && lod > 0.001 {
                // ---- rkMatPlane: the set in the face's frame, at its real size. (OpenGL's screen y runs up: the y
                // derivatives are negated to give the frame the JS builds.)
                let tt = mat_t(layer);
                let ww = mat_w(layer);
                let kk = unit.mat_k[layer];
                var suv = uv * tt.x;
                let sdu = uv_dx * tt.x;
                let sdv = -uv_dy * tt.x;
                // ---- ngc-appgfx BEGIN: relief (parallax occlusion and its shadow) within 30 m, fading from 12 m
                let rel_w = unit.p3.w * (1.0 - smoothstep(12.0, 30.0, dist));
                if rel_w > 0.001 && kind != 3.0 {
                    // the face's frame in the mesh's space, as the uv above is laid
                    var fu = vec3<f32>(1.0, 0.0, 0.0);
                    var fv = vec3<f32>(0.0, 0.0, 1.0);
                    if kind == 1.0 || kind == 2.0 {
                        fu = vec3<f32>(t.x, 0.0, t.y);
                        fv = vec3<f32>(0.0, 1.0, 0.0);
                    }
                    // the eye and the sun turned into the mesh's space (the matrix's rotation and scale: its transpose
                    // turns a direction back up to scale, and the scale goes with the normalisation)
                    let to_eye = normalize(transpose(m3) * normalize(view.world_position - in.world_position.xyz));
                    let to_sun = normalize(transpose(m3) * lights.directional_lights[0].direction_to_light);
                    let vt = vec3<f32>(dot(to_eye, fu), dot(to_eye, fv), dot(to_eye, n));
                    let lt = vec3<f32>(dot(to_sun, fu), dot(to_sun, fv), dot(to_sun, n));
                    let rel = relief_march(layer, suv, sdu, sdv, vt, lt, relief_depth(layer) * rel_w * tt.x, slot);
                    suv = rel.uv;
                    relief_sun = mix(1.0, rel.sun, rel_w);
                }
                // ---- ngc-appgfx END
                let f = mat_fetch(layer, suv, sdu, sdv, slot);
                let nv = pbr_input.N;
                let m_n = mat_n(f.b, cross(-py, nv), cross(nv, px), sdu, sdv, nv, tt.y);
                let tp = max(length(sdu), length(sdv)) * 1024.0;
                // rkMatFinish
                let m_alb = mix(vec3<f32>(1.0), f.a.rgb * 2.0 * kk.rgb * mat_gain(kk.w, tp), tt.w);
                let m_h = f.a.a;
                let m_r = f.b.z;
                let m_ao = mix(1.0, f.b.w, ww.x);
                // rkMatApply as the world calls it: no chips, no wetness; dust 0.25 on up-facing surfaces and in
                // the hollows
                let up = clamp(nv.y, 0.0, 1.0);
                let dust = clamp(0.25 * ww.y * (0.2 + 0.8 * up * up) * (1.15 - 0.6 * m_h), 0.0, 1.0) * lod;
                lit = mix(lit, lit * m_alb * m_ao, lod);
                lit = mix(lit, vec3<f32>(0.42, 0.38, 0.3), dust * 0.75);
                pbr_input.N = normalize(mix(nv, m_n, lod));
                rough = clamp(mix(rough, m_r, tt.z * lod), 0.05, 1.0);
                rough = mix(rough, 0.95, dust);
                pbr_input.material.metallic = pbr_input.material.metallic * (1.0 - dust);
                // brick: the scan's joints are dark; the game's brick has pale lime mortar: the joints (the scan's
                // lowest heights) take that colour, shaded by the scan
                if layer == M_BRICK {
                    let mo = (1.0 - smoothstep(0.34, 0.47, m_h)) * lod;
                    let mortar = vec3<f32>(0.42, 0.4, 0.36) * (0.75 + 0.25 * m_ao)
                        * clamp(dot(m_alb, vec3<f32>(0.3333)) * 1.6, 0.6, 1.2);
                    lit = mix(lit, mortar, mo * 0.75);
                }
                rough = mat_saa(pbr_input.N, rough);
            }
            pbr_input.material.base_color = vec4<f32>(lit, pbr_input.material.base_color.a);
            pbr_input.material.perceptual_roughness = rough;
            if cls == S_GLASS {
                // window glass (see the head of this file): smooth, reflecting 16 % head-on as the JS's floor is,
                // the normal wobbling with the position on the pane
                pbr_input.material.perceptual_roughness = 0.06;
                pbr_input.material.reflectance = vec3<f32>(1.0);
                let nw = pbr_input.N;
                var along = cross(vec3<f32>(0.0, 1.0, 0.0), nw);
                if dot(along, along) < 1e-6 {
                    along = vec3<f32>(1.0, 0.0, 0.0);
                }
                along = normalize(along);
                let up = cross(nw, along);
                pbr_input.N = normalize(nw + (along * wobble.x + up * wobble.y) * 0.05);
            }
        } else {
            // ---- unitGLSL
            let d = clamp(dust * mottle, 0.0, 1.0);
            let w = clamp(wear * smoothstep(0.56, 0.78, mottle), 0.0, 1.0);
            var col = pbr_input.material.base_color.rgb;
            if camo > 0.0 {
                let pattern = smoothstep(0.42, 0.5, rk_fbm(op * scale * 0.28));
                col = mix(col, unit.camo_color.rgb, pattern * clamp(camo, 0.0, 1.0));
            }
            let base = col;
            if lod > 0.001 {
                // panel lines: an irregular box-projected layout in model space (some frames missing, the horizontal
                // joins staggered per bay, as on a real skin), the joins slightly dark and recessed; at least about a
                // pixel wide, gone before they alias
                var pl = 0.0;
                if panel > 0.0 {
                    let pg = uv / vec2<f32>(panel, panel * 0.62);
                    let ix = floor(pg.x + 0.5);
                    let bay = floor(pg.x);
                    let py = pg.y + rk_h2(vec2<f32>(bay, 9.7));
                    let iy = floor(py + 0.5);
                    let ddx = abs(pg.x - ix) * panel;
                    let ddy = abs(py - iy) * panel * 0.62;
                    let lw = max(0.004, fw * 0.5);
                    pl = max(
                        rk_line(ddx, lw, fw) * step(0.3, rk_h2(vec2<f32>(ix, 3.1))),
                        rk_line(ddy, lw, fw) * step(0.3, rk_h2(vec2<f32>(bay, iy))),
                    );
                    pl *= rk_aa(fw, panel * 0.3);
                }
                // streaks: rain / exhaust / oil running down vertical faces; rust on ships (the streak colour)
                var st = 0.0;
                if kind == 1.0 {
                    st = smoothstep(0.65, 0.92, ns.r);
                }
                let g1 = nb.g;
                var under = 0.0;
                if kind == 3.0 {
                    under = 1.0;
                }
                var c = base * ((1.0 - 0.22 * pl) * (0.94 + 0.12 * na.g) * (0.97 + 0.06 * g1));
                // relative to the paint (a tinted darkening), so a dark hull gets darker runs, not a brown wash
                c *= mix(vec3<f32>(1.0), streak_col / max(dot(streak_col, vec3<f32>(0.3333)), 1e-3) * 0.5, st * streak);
                // oil, exhaust and road dirt under the belly / hull
                c = mix(c, c * 0.62, under * dust * 1.2);
                col = mix(base, c, lod);
                h = (g1 - 0.5) * 0.0008 - pl * 0.0012;
                rgh = (0.1 * (mottle - 0.5) + 0.12 * st * streak + 0.05 * (g1 - 0.5)) * lod;
            }
            col = mix(col, unit.bare_color.rgb, w);
            col = mix(col, unit.dust_color.rgb, d);
            col *= 1.0 - wet * 0.23;
            pbr_input.material.base_color = vec4<f32>(col, pbr_input.material.base_color.a);

            // ---- the roughness and metalness lines (three's roughness is the engine's perceptual roughness)
            var r = clamp(pbr_input.material.perceptual_roughness + rgh, 0.05, 1.0);
            r = mix(r, 0.4, w);
            r = mix(r, 0.96, d);
            r = clamp(mix(r, 0.16, wet), 0.045, 1.0);
            pbr_input.material.perceptual_roughness = r;
            pbr_input.material.metallic = mix(pbr_input.material.metallic, 0.85, w) * (1.0 - d);
        }

        // ---- bumpGLSL: three's derivative bump on the height
        let b = unit.p2.y * lod;
        let hx = dpdx(h) * b;
        let hy = dpdy(h) * b;
        let nn = pbr_input.N;
        let r1 = cross(py, nn);
        let r2 = cross(nn, px);
        let det = dot(px, r1);
        let g = sign(det) * (hx * r1 + hy * r2);
        if abs(det) > 1e-12 {
            pbr_input.N = normalize(abs(det) * nn - g);
        }

        // the check view: floor green, wall blue, slope yellow, underside red
        if kind == 0.0 {
            kind_shown = vec3<f32>(0.1, 0.8, 0.1);
        } else if kind == 1.0 {
            kind_shown = vec3<f32>(0.1, 0.2, 0.9);
        } else if kind == 2.0 {
            kind_shown = vec3<f32>(0.9, 0.8, 0.1);
        } else {
            kind_shown = vec3<f32>(0.9, 0.1, 0.1);
        }
    }

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        // ---- ngc-appgfx BEGIN: the sun's shadow by rays near the eye, on opaque surfaces (rtsun.wgsl says how)
        var sun_vis = -1.0;
        if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) == STANDARD_MATERIAL_FLAGS_ALPHA_MODE_OPAQUE {
            sun_vis = rt_begin(&pbr_input, rt_m.r, rt_weight(rt_m, in.world_position.xyz), relief_sun);
        }
        out.color = apply_pbr_lighting(pbr_input);
        out.color = rt_end(out.color, pbr_input, sun_vis, rt_m);
        // ---- ngc-appgfx END
        // Look step 15: the light the ground throws back. The engine lights a surface with the sun and with the
        // sky (the atmosphere as an environment map), and that map is dark below the horizon: nothing in it stands
        // for sunlit grass. So a wall's shaded side got half the sky and a helicopter's belly nothing at all, and
        // both came out near black beside a sunlit field. Here the ground is one wide lamp below: its radiance is
        // what a matt surface of GROUND_ALBEDO sends back of the sun (and of the sky, taken as a fifth of the sun
        // on level ground), and a face gets of it the share of its view that the ground fills: none looking up,
        // half standing upright, all looking down. A face looking straight down sees mostly the shadow of the
        // thing it belongs to, so the share falls off again there. Matt reflection only; opaque surfaces only.
        if unit.p3.x > 0.0 && pbr_input.material.base_color.a > 0.99 {
            let sun = lights.directional_lights[0];
            let up = max(sun.direction_to_light.y, 0.0);
            let ground = GROUND_ALBEDO * sun.color.rgb * (up + 0.2) / 3.14159265;
            let ny = pbr_input.N.y;
            let share = 0.5 * (1.0 - ny) * mix(1.0, 0.45, smoothstep(0.3, 1.0, -ny));
            // (inside a cockpit the ground is seen through the windows only)
            let inside = 1.0 - 0.7 * step(0.001, unit.p2.w);
            let matt = pbr_input.material.base_color.rgb * (1.0 - pbr_input.material.metallic);
            let back = matt * ground * share * inside * pbr_input.diffuse_occlusion * view.exposure * unit.p3.x;
            out.color = vec4<f32>(out.color.rgb + back, out.color.a);
        }
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    if detailed && unit.p2.z > 0.5 {
        out.color = vec4<f32>(kind_shown, 1.0);
    }
    return out;
}
