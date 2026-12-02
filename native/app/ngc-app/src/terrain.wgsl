// The ground's surface, look steps 2 and 9 (native/app/ngc-app/src/look.rs).
//
// From step 9 (`--look 9`, the default) the ground is splatted from photographs of ground by the JS's rules: see
// "Look step 9" below. What follows describes step 2, which is what `--look 2` to `8` still draw.
//
// The terrain mesh carries one colour per vertex: the surface class's colour from the zone bake (grass, sand, rock,
// mud ...). This fragment shader, an extension of the engine's standard material, turns that flat colour into
// ground: fields and patches of lusher and drier grass with bare soil showing through, bedded rock on the slopes,
// a wet band at the water line, and a surface bump from the same noise, each scale fading out with distance
// before it can shimmer. Everything is computed from the world position: no textures, nothing to download.
//
// This is NOT a port of game/js/renderkit/terrainmat.js (14 generated texture layers, splat weights from the
// surface map, height blending). It is the native build's own first ground, written for the same purpose.
//
// The helicopter pads ARE a port: renderkit/detail.js `padGLSL` as main.js's terrain shader calls it (a broom-finished
// concrete disc, the worn white perimeter, touchdown circle and H, the owner's colour as a faded band, and round a
// pad that is not a cave island's the concrete apron in 4 m slabs). The JS finds the pad under a pixel in a lookup
// texture; here the shader walks the pads. Its colours are the JS shader's own (display-ish): squared to linear.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, globals},
}
// ngc-appgfx: the near ground patch's vertex stage (relief.rs; the block before `fragment`)
#import bevy_pbr::{forward_io::Vertex, mesh_functions, view_transformations::position_world_to_clip}
// ngc-appgfx: the sun's shadow by rays (rt.rs, rtsun.wgsl)
#import ngc1980::rtsun::{rt_weight, rt_begin, rt_end, rt_ao}

struct PadData {
    // x: how many pads
    n: vec4<f32>,
    // x, z, 1 on a cave island, the H's yaw
    place: array<vec4<f32>, 24>,
    // the owner's colour
    colour: array<vec4<f32>, 24>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> pads: PadData;

const PAD_R: f32 = 8.5;

// renderkit/detail.js padGLSL: the pad's colour at a world point (rgb, in the JS shader's own space) and how much
// of the pixel it covers (a: 0 off every pad and apron). `fwp` is the pixel's size on the ground (m), `rd` the
// distance to the eye.
fn pad_paint(wp: vec3<f32>, fwp: f32, rd: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var cover = 0.0;
    let lod_p = 1.0 - smoothstep(60.0, 160.0, rd);
    // a smooth wear field, broad stains, and mottling about a metre across that is gone before it aliases
    let n1 = 0.5 + 0.5 * sin(wp.x * 1.7 + sin(wp.z * 1.3) * 1.5) * sin(wp.z * 1.9 + sin(wp.x * 1.1));
    let b = sin(wp.x * 0.37 + sin(wp.z * 0.21) * 2.0) * sin(wp.z * 0.29 + sin(wp.x * 0.17) * 2.0);
    let mott = (sin(wp.x * 7.3 + sin(wp.z * 5.1) * 2.0) * sin(wp.z * 6.7 + sin(wp.x * 4.3) * 2.0) * 0.6
        + sin(wp.x * 2.3 - wp.z * 1.7) * 0.4) * (1.0 - smoothstep(0.05, 0.25, fwp));
    let count = i32(pads.n.x);
    for (var i = 0; i < count; i++) {
        let q = pads.place[i];
        let rp = wp.xz - q.xy;
        let d = length(rp);
        if d >= 26.0 {
            continue;
        }
        if q.z < 0.5 {
            // the concrete apron: 4 m slabs, joints, recoat patches
            let tl = abs(fract(wp.xz / 4.0) - 0.5) * 4.0;
            let joint = (1.0 - smoothstep(0.03, 0.03 + fwp, 2.0 - max(tl.x, tl.y))) * (1.0 - smoothstep(0.04, 0.2, fwp));
            let slab = fract(sin(dot(floor(wp.xz / 4.0), vec2<f32>(41.3, 17.9))) * 4375.5);
            let cc = vec3<f32>(0.4, 0.405, 0.41) * (0.93 + 0.1 * slab) * (0.94 + 0.06 * b * lod_p)
                * (1.0 + 0.045 * mott * lod_p);
            c = mix(cc, cc * 0.62, joint);
            cover = 1.0;
        }
        if d < PAD_R + 2.5 {
            let r = d;
            var conc = vec3<f32>(0.43, 0.43, 0.42) * (0.95 + 0.05 * b * lod_p) * (1.0 + 0.045 * mott * lod_p);
            // rotor wash: the centre darker with exhaust soot and oil
            conc *= 1.0 - 0.16 * (1.0 - smoothstep(1.5, 6.0, r)) - 0.08 * smoothstep(0.3, 0.9, b) * lod_p;
            var pc = conc;
            if r < PAD_R {
                let aaw = max(fwp, 0.02);
                // worn paint patches
                let wear = smoothstep(0.35, 0.75, n1 * 0.5 + 0.5 * (0.5 + 0.5 * b)) * lod_p;
                // the owner's band: the team colour as old paint, desaturated and darkened
                var own = pads.colour[i].rgb;
                let ol = dot(own, vec3<f32>(0.2126, 0.7152, 0.0722));
                own = mix(vec3<f32>(ol), own, 0.42) * 0.5;
                let band = smoothstep(PAD_R - 1.5 - aaw, PAD_R - 1.5 + aaw, r)
                    * (1.0 - smoothstep(PAD_R - 0.85 - aaw, PAD_R - 0.85 + aaw, r));
                // the white perimeter line and the touchdown circle
                let edge = smoothstep(PAD_R - 0.35 - aaw, PAD_R - 0.35 + aaw, r);
                let tdc = 1.0 - smoothstep(0.22 - aaw, 0.22 + aaw, abs(r - PAD_R * 0.52));
                // the H, turned to the pad's yaw: 3 x 4.5 m, 0.6 m strokes
                let cy = cos(q.w);
                let sy = sin(q.w);
                let ah = abs(vec2<f32>(cy * rp.x - sy * rp.y, sy * rp.x + cy * rp.y));
                let bars = step(ah.y, 2.25)
                    * (smoothstep(0.9 - aaw, 0.9 + aaw, ah.x) - smoothstep(1.5 - aaw, 1.5 + aaw, ah.x));
                let mid = step(ah.x, 1.2) * (1.0 - smoothstep(0.3 - aaw, 0.3 + aaw, ah.y));
                let h = clamp(bars + mid, 0.0, 1.0);
                let white = vec3<f32>(0.66, 0.66, 0.62);
                pc = mix(pc, own, band * (1.0 - wear * 0.45));
                pc = mix(pc, white, max(max(edge, tdc), h) * (1.0 - wear * 0.55));
            }
            c = pc;
            cover = 1.0;
        }
    }
    return vec4<f32>(c, cover);
}

fn hash2(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Gradient noise, about 0..1 with its mean at 0.5. (Value noise was tried first: interpolated lattice values show
// the lattice as blurred squares the moment they are thresholded, and the grass came out in half-metre tiles.)
fn gnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a0 = hash2(i) * 6.2831853;
    let a1 = hash2(i + vec2<f32>(1.0, 0.0)) * 6.2831853;
    let a2 = hash2(i + vec2<f32>(0.0, 1.0)) * 6.2831853;
    let a3 = hash2(i + vec2<f32>(1.0, 1.0)) * 6.2831853;
    let a = dot(vec2<f32>(cos(a0), sin(a0)), f);
    let b = dot(vec2<f32>(cos(a1), sin(a1)), f - vec2<f32>(1.0, 0.0));
    let c = dot(vec2<f32>(cos(a2), sin(a2)), f - vec2<f32>(0.0, 1.0));
    let d = dot(vec2<f32>(cos(a3), sin(a3)), f - vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y) * 0.7071 + 0.5;
}

// three octaves, each turned against the last so that no lattice lines up; about 0..1, mean 0.5
fn fbm3(p: vec2<f32>) -> f32 {
    let r = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    let q1 = r * p * 2.03 + vec2<f32>(17.3, 9.1);
    let q2 = r * q1 * 2.03 + vec2<f32>(5.7, 31.9);
    return (gnoise(p) * 0.5 + gnoise(q1) * 0.25 + gnoise(q2) * 0.125) / 0.875;
}

// the middle of a noise's range stretched to 0..1
fn spread(v: f32) -> f32 {
    return clamp((v - 0.5) * 2.6 + 0.5, 0.0, 1.0);
}

// the relief the bump is taken from (m): clods and tussocks close by, undulation further out
fn relief(p: vec2<f32>, micro_w: f32, meso_w: f32, rockiness: f32) -> f32 {
    let micro = fbm3(p * 2.3) * mix(0.035, 0.09, rockiness);
    let meso = fbm3(p * 0.19 + vec2<f32>(3.0, 11.0)) * mix(0.3, 1.2, rockiness);
    return micro * micro_w + meso * meso_w;
}

// ---------------------------------------------------------------------------------------------------------------
// Look step 9: the ground's materials.
//
// A port of the rules of game/js/renderkit/terrainmat.js (`rtSplat`, `rtSample`, `rtDetail`, `rtGrassW`, `rtMacro`)
// and of the part of main.js's terrain shader that says what lies where (the weights `W[]`, the cliffs' bedding, the
// intertidal band). **Departures:** the layers are photographs of ground (nine CC0 scans, matlib.rs's ground set)
// where the JS generates fourteen on the GPU; a scan is an albedo FACTOR round 1 on the layer's base colour, so the
// colours are this file's (`L_BASE`: linear, chosen for this renderer; the JS's are display values for its own
// lighting); meadow shares the grass scan and wet sand and snow the sand scan; the zone islands' own rock and sand
// colours (`uRockC`, `uSandC`, `uGeoS`) are not handed in yet, so every island has the same rock and half its rock
// is bedded.

struct GroundParams {
    // x: 1 = the ground's materials are on
    p0: vec4<f32>,
    // per array layer: the mean correction for r, g, b and the gain (matlib.rs)
    k: array<vec4<f32>, 9>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> ground: GroundParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var ground_a: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var ground_a_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var ground_b: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var ground_b_s: sampler;

// ---- ngc-appgfx BEGIN: the sun's shadow by rays (rt.rs, rtsun.wgsl): the rays' texture and its texel here
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var rt_mask_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var rt_mask_s: sampler;
fn rt_texel(p: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(rt_mask_tex));
    let c = vec2<i32>(p);
    if c.x < 0 || c.y < 0 || c.x >= size.x || c.y >= size.y {
        return vec4<f32>(0.0);
    }
    return textureLoad(rt_mask_tex, c, 0);
}
// ---- ngc-appgfx END

// the logical layers (terrainmat.js `TL` without tarmac and track, which no weight ever names)
const NL: i32 = 12;
const T_GRASS: i32 = 0;
const T_DRY: i32 = 1;
const T_MEADOW: i32 = 2;
const T_SOIL: i32 = 3;
const T_MUD: i32 = 4;
const T_FOREST: i32 = 5;
const T_CLIFF: i32 = 6;
const T_GRANITE: i32 = 7;
const T_SAND: i32 = 8;
const T_WETSAND: i32 = 9;
const T_SNOW: i32 = 10;
const T_GRAVEL: i32 = 11;
// which scan a logical layer reads (matlib.rs GROUND_LAYERS: grass dry forest soil mud cliff granite sand gravel)
const L_ARR = array<i32, 12>(0, 1, 0, 3, 4, 2, 5, 6, 7, 7, 7, 8);
// 1 / metres a repeat: the scans' real sizes, but the rock (a 2 m scan of a cliff is lost on a 60 m face: 3 x and
// 2 x), the meadow (off the grass's lattice) and the wet sand and snow
const L_TILE = array<f32, 12>(0.5, 0.5, 0.59, 0.77, 0.77, 0.5, 0.185, 0.21, 0.4, 0.4, 0.33, 0.455);
const L_TRI = array<f32, 12>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0);
// each layer's own colour, linear
const L_BASE = array<vec3<f32>, 12>(
    vec3<f32>(0.095, 0.165, 0.05),
    vec3<f32>(0.20, 0.185, 0.075),
    vec3<f32>(0.11, 0.18, 0.055),
    vec3<f32>(0.20, 0.145, 0.085),
    vec3<f32>(0.17, 0.13, 0.09),
    vec3<f32>(0.10, 0.085, 0.05),
    vec3<f32>(0.205, 0.19, 0.17),
    vec3<f32>(0.215, 0.21, 0.20),
    vec3<f32>(0.60, 0.52, 0.35),
    vec3<f32>(0.36, 0.31, 0.21),
    vec3<f32>(0.85, 0.87, 0.90),
    vec3<f32>(0.34, 0.33, 0.30),
);
// the full treatment's radius (terrainmat.js TERRAIN_TIERS.high.nearR)
const NEAR_R: f32 = 220.0;

// renderkit/world.js rkN2: value noise on rkH2 (this file's hash2 is rkH2)
fn rk_n2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), f.x),
        mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), f.x),
        f.y,
    );
}

// terrainmat.js rtGrassW: the shares of lush, dry and meadow grass
fn rt_grass_w(xz: vec2<f32>, y: f32) -> vec3<f32> {
    var dry = smoothstep(0.58, 0.9, rk_n2(xz * 0.045 + 11.0) * 0.8 + rk_n2(xz * 0.31 + 2.0) * 0.2) * 0.65
        + smoothstep(140.0, 320.0, y) * 0.35;
    var mead = smoothstep(0.5, 0.78, rk_n2(xz * 0.023 + 5.3)) * (1.0 - smoothstep(60.0, 160.0, y));
    dry = clamp(dry, 0.0, 1.0);
    mead *= 1.0 - dry;
    return vec3<f32>(max(0.0, 1.0 - dry - mead), dry, mead);
}

// terrainmat.js rtMacro: 0..1, about 90 / 21 / 5 m
fn rt_macro(xz: vec2<f32>) -> f32 {
    return rk_n2(xz * 0.011) * 0.55 + rk_n2(xz * 0.047 + 3.1) * 0.3 + rk_n2(xz * 0.19 + 7.7) * 0.15;
}

// terrainmat.js rtDetail: how much of the small detail to keep: 1 on foot, 0 where a pixel covers more ground than
// the detail has
fn rt_detail(px: vec3<f32>, py: vec3<f32>) -> f32 {
    let fp = sqrt(max(dot(px, px), dot(py, py)));
    return 1.0 - smoothstep(0.03, 0.18, fp);
}

struct Samp {
    // the albedo factor (round 1) and the height
    a: vec4<f32>,
    // roughness, occlusion
    r: vec2<f32>,
    // the bump as a world-space tilt
    d: vec3<f32>,
}

fn g_a(uv: vec2<f32>, layer: i32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    return textureSampleGrad(ground_a, ground_a_s, uv, layer, dx, dy);
}
fn g_b(uv: vec2<f32>, layer: i32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    return textureSampleGrad(ground_b, ground_b_s, uv, layer, dx, dy);
}

// terrainmat.js rtSample: one layer: an anti-tiled planar sample (two offsets chosen per noise cell, blended on the
// noise with the colour difference sharpening the seam), or triplanar on steep rock (the beds level with the world)
fn rt_sample(l: i32, p: vec3<f32>, n: vec3<f32>, k: f32, near: bool, tri: bool, px: vec3<f32>, py: vec3<f32>) -> Samp {
    var arr = L_ARR;
    var tiles = L_TILE;
    var tris = L_TRI;
    let layer = arr[l];
    let s = tiles[l];
    let kk = ground.k[layer];
    let fac = 2.0 * kk.rgb * kk.w;
    let uv = p.xz * s;
    let dx = px.xz * s;
    let dy = py.xz * s;
    var a: vec4<f32>;
    var b: vec4<f32>;
    if near {
        let i = floor(k);
        let f = fract(k);
        let o1 = vec2<f32>(hash2(vec2<f32>(i, 3.1)), hash2(vec2<f32>(i, 7.7)));
        let o2 = vec2<f32>(hash2(vec2<f32>(i + 1.0, 3.1)), hash2(vec2<f32>(i + 1.0, 7.7)));
        let a1 = g_a(uv + o1, layer, dx, dy);
        let a2 = g_a(uv + o2, layer, dx, dy);
        let b1 = g_b(uv + o1, layer, dx, dy);
        let b2 = g_b(uv + o2, layer, dx, dy);
        let t = smoothstep(0.2, 0.8, f - 0.1 * dot(a1.rgb - a2.rgb, vec3<f32>(1.0)));
        a = mix(a1, a2, t);
        b = mix(b1, b2, t);
    } else {
        a = g_a(uv, layer, dx, dy);
        b = g_b(uv, layer, dx, dy);
    }
    var o: Samp;
    o.a = vec4<f32>(a.rgb * fac, a.a);
    o.d = vec3<f32>(b.x * 2.0 - 1.0, 0.0, b.y * 2.0 - 1.0);
    o.r = b.zw;
    if tri && tris[l] > 0.5 {
        var bw = pow(abs(n), vec3<f32>(4.0));
        bw /= bw.x + bw.y + bw.z;
        let ux = p.zy * s;
        let uz = p.xy * s;
        let ax = g_a(ux, layer, px.zy * s, py.zy * s);
        let az = g_a(uz, layer, px.xy * s, py.xy * s);
        let bx = g_b(ux, layer, px.zy * s, py.zy * s);
        let bz = g_b(uz, layer, px.xy * s, py.xy * s);
        o.a = o.a * bw.y + vec4<f32>(ax.rgb * fac, ax.a) * bw.x + vec4<f32>(az.rgb * fac, az.a) * bw.z;
        o.r = o.r * bw.y + bx.zw * bw.x + bz.zw * bw.z;
        o.d = o.d * bw.y
            + vec3<f32>(0.0, bx.y * 2.0 - 1.0, bx.x * 2.0 - 1.0) * bw.x
            + vec3<f32>(bz.x * 2.0 - 1.0, bz.y * 2.0 - 1.0, 0.0) * bw.z;
    }
    return o;
}

struct RtOut {
    // ngc-appgfx: the relief's height above the flat ground (m), blended as the colour is (relief.rs's patch)
    h: f32,
    a: vec3<f32>,
    n: vec3<f32>,
    r: f32,
    ao: f32,
}

// terrainmat.js rtSplat: the strongest layers, height-blended (a layer shows where its height + weight is within
// 0.2 of the highest: grass in the cracks of the rock), their bump as a tilt of the smooth normal
fn rt_splat(
    p: vec3<f32>,
    n: vec3<f32>,
    w_in: array<f32, 12>,
    ti_in: array<vec3<f32>, 12>,
    dist: f32,
    px: vec3<f32>,
    py: vec3<f32>,
) -> RtOut {
    var w = w_in;
    var ti = ti_in;
    var base = L_BASE;
    let det = rt_detail(px, py);
    let hblend = det;
    let near = dist < NEAR_R;
    let tri = near && (1.0 - n.y) > 0.22;
    var kmax = 4;
    if dist > NEAR_R * 1.8 {
        kmax = 2;
    }
    // anti-tiling: which offsets where (cells of 3 to 9 m)
    let k = (rk_n2(p.xz * 0.11) * 0.7 + rk_n2(p.xz * 0.37 + 5.0) * 0.3) * 8.0;
    var id: array<i32, 4>;
    var wt: array<f32, 4>;
    var tot = 0.0;
    for (var j = 0; j < 4; j++) {
        id[j] = 0;
        wt[j] = 0.0;
        if j >= kmax {
            continue;
        }
        var best = -1.0;
        var bi = 0;
        for (var l = 0; l < NL; l++) {
            var used = false;
            for (var q = 0; q < j; q++) {
                if id[q] == l {
                    used = true;
                }
            }
            if !used && w[l] > best {
                best = w[l];
                bi = l;
            }
        }
        id[j] = bi;
        wt[j] = max(best, 0.0);
        tot += wt[j];
    }
    tot = max(tot, 1e-4);
    var sa: array<Samp, 4>;
    var hm = -1.0;
    for (var j = 0; j < 4; j++) {
        if j >= kmax || wt[j] <= 0.001 {
            continue;
        }
        sa[j] = rt_sample(id[j], p, n, k, near, tri, px, py);
        hm = max(hm, sa[j].a.a * hblend + wt[j] / tot);
    }
    var bs = 0.0;
    var a = vec3<f32>(0.0);
    var d = vec3<f32>(0.0);
    var r = vec2<f32>(0.0);
    var hd = 0.0; // ngc-appgfx: the relief's height
    for (var j = 0; j < 4; j++) {
        if j >= kmax || wt[j] <= 0.001 {
            continue;
        }
        var b = max(sa[j].a.a * hblend + wt[j] / tot - hm + 0.2, 0.0);
        b *= b;
        // grass: its blade relief half as strong (the cavity occlusion and bump between the blades are busy at the feet)
        var gs = 1.0;
        if id[j] < 3 {
            gs = 0.45;
        }
        a += base[id[j]] * mix(vec3<f32>(1.0), sa[j].a.rgb, 0.25 + 0.75 * det) * ti[id[j]] * b;
        d += sa[j].d * gs * b;
        r += mix(vec2<f32>(sa[j].r.x, 1.0), sa[j].r, det * gs) * b;
        hd += sa[j].a.a * relief_depth_g(id[j]) * b; // ngc-appgfx
        bs += b;
    }
    bs = max(bs, 1e-5);
    var o: RtOut;
    o.a = a / bs;
    o.h = hd / bs; // ngc-appgfx
    d /= bs;
    r /= bs;
    o.r = r.x;
    o.ao = r.y;
    d -= n * dot(d, n);
    o.n = normalize(n + d * 0.9 * det);
    return o;
}

struct GroundOut {
    col: vec3<f32>,
    n: vec3<f32>,
    rough: f32,
    // the cavities' occlusion (1 = none)
    ao: f32,
    // ngc-appgfx: the relief's height above the flat ground (m): relief.rs's patch
    h: f32,
}

// What lies at a point, and how it looks: main.js's terrain shader under RK_TERRAIN. `sw`: the surface map's sand,
// rock, mud, dirt (grass is the remainder); `sw.x < 0`: outside the zone, where height and slope decide.
fn ground_splat(wp: vec3<f32>, n: vec3<f32>, sw_in: vec4<f32>, dist: f32, time: f32) -> GroundOut {
    return ground_splat_d(wp, n, sw_in, dist, time, dpdx(wp), dpdy(wp));
}
// (ngc-appgfx: the same with the pixel's footprint given, so that the near patch's vertex stage can call it)
fn ground_splat_d(wp: vec3<f32>, n: vec3<f32>, sw_in: vec4<f32>, dist: f32, time: f32, px: vec3<f32>, py: vec3<f32>) -> GroundOut {
    let xz = wp.xz;
    let y = wp.y;
    let det = rt_detail(px, py);
    let wild = sw_in.x < -0.5;
    let sw = max(sw_in, vec4<f32>(0.0));
    let m1 = rk_n2(xz * 0.011);
    let m2 = rk_n2(xz * 0.047 + 3.1);
    let sl = 1.0 - n.y;
    let na = rk_n2(xz * 0.43 + 17.0);

    var w: array<f32, 12>;
    var ti: array<vec3<f32>, 12>;
    for (var l = 0; l < NL; l++) {
        w[l] = 0.0;
        ti[l] = vec3<f32>(1.0);
    }
    // bare soil patches in the grass
    let soil_n = smoothstep(0.8, 0.92, rk_n2(xz * 0.19 + 3.0) * 0.72 + mix(0.14, rk_n2(xz * 0.83 + 9.0) * 0.28, det) + sl * 0.35);
    var rock_w: f32;
    var snow_w = 0.0;
    var sand_w: f32;
    var mud_w = 0.0;
    var soil_w = 0.0;
    var grav_w = 0.0;
    var scree = 0.0;
    var forest_f = 0.0;
    var strata: f32;
    var rk_t = vec3<f32>(1.0);
    if wild {
        // the wild lands: sand at the shore, rock where it is high or steep, snow on the tops
        let beach = 1.0 - smoothstep(0.0, 3.0 + 2.5 * (m2 - 0.5), y);
        // ---- BEGIN native-terrain: the wild lands' slope and height rules (ngc/native-terrain owns this block)
        // The ranges now have valleys and benches high up (the native profile: ridges at the threshold angle, 1 - n.y
        // 0.27-0.44, with floors and cols between them): above the old rock line only the slopes are bare; the
        // gentle ground up there is alpine grass under the snow. Loose stone lies on the 20-40 degree feet of the high
        // slopes everywhere above 150 m (the scree aprons the slides leave), and by the noise below it.
        let high = smoothstep(170.0, 300.0, y + 60.0 * (m1 - 0.5) + 18.0 * sin(wp.x * 0.013 + wp.z * 0.009));
        let rk = max(
            high * smoothstep(0.06, 0.18, sl + 0.06 * (m2 - 0.5)),
            smoothstep(0.2, 0.4, sl + 0.12 * (m2 - 0.5)),
        );
        let snow = smoothstep(440.0, 520.0, y + 120.0 * (m1 - 0.5) + 30.0 * (m2 - 0.5))
            * (1.0 - smoothstep(0.3, 0.75, sl + 0.2 * (m2 - 0.5)));
        rock_w = rk * (1.0 - snow) * (1.0 - beach);
        snow_w = snow * (1.0 - beach);
        sand_w = beach;
        scree = smoothstep(0.16, 0.28, sl) * (1.0 - smoothstep(0.34, 0.48, sl))
            * max(smoothstep(0.5, 0.7, rk_n2(xz * 0.05 + 1.7)), 0.85 * smoothstep(150.0, 320.0, y));
        // ---- END native-terrain
        // forest floor in the wooded middle heights
        forest_f = smoothstep(0.62, 0.8, rk_n2(xz * 0.013 + 8.2)) * smoothstep(40.0, 120.0, y) * (1.0 - smoothstep(380.0, 450.0, y));
        strata = step(0.5, rk_n2(xz * 0.0011 + 2.0));
        rk_t = mix(vec3<f32>(0.84, 0.78, 0.7), vec3<f32>(1.1, 1.08, 1.07), m2);
    } else {
        // the zone: the per-point surface types decide; shingle is stored as rock .59 + dirt .41
        let sh = clamp(min(sw.y / 0.59, sw.w / 0.41), 0.0, 1.0);
        let g = max(0.0, 1.0 - dot(sw, vec4<f32>(1.0)));
        let cl = g * smoothstep(0.3, 0.5, sl + 0.1 * (m2 - 0.5));
        rock_w = sw.y * (1.0 - sh) + cl;
        sand_w = sw.x;
        mud_w = sw.z;
        soil_w = sw.w * (1.0 - sh);
        grav_w = sh;
        // (the JS takes each island's own bedding from its geology; here every other 900 m of the zone is bedded)
        strata = step(0.5, rk_n2(xz * 0.0011 + 2.0));
        rk_t = vec3<f32>(0.92 + 0.16 * m2);
    }
    let grass_w = max(0.0, 1.0 - rock_w - snow_w - sand_w - mud_w - soil_w - grav_w);
    let gw = rt_grass_w(xz, y);
    let sp = grass_w * soil_n * 0.5;
    let fo = grass_w * forest_f * (1.0 - soil_n);
    let gr = grass_w - sp - fo;
    w[T_GRASS] = gr * gw.x;
    w[T_DRY] = gr * gw.y;
    w[T_MEADOW] = gr * gw.z;
    w[T_SOIL] = soil_w + sp;
    w[T_MUD] = mud_w;
    w[T_FOREST] = fo;
    w[T_CLIFF] = rock_w * strata * (1.0 - scree * 0.6);
    w[T_GRANITE] = rock_w * (1.0 - strata) * (1.0 - scree * 0.6);
    w[T_GRAVEL] = grav_w + rock_w * scree * 0.6;
    // the swash: wet sand comes and goes
    let wet = 1.0 - smoothstep(0.25, 0.9 + 0.3 * sin(time * 0.55 + rk_n2(xz * 0.05) * 6.0) * 0.5 + 0.3 * na, y);
    w[T_SAND] = sand_w * (1.0 - wet);
    w[T_WETSAND] = sand_w * wet;
    w[T_SNOW] = snow_w;
    // ragged edges between the families
    for (var l = 0; l < NL; l++) {
        var e = 1.0 - na;
        if l < 3 {
            e = na;
        }
        w[l] *= 1.0 + (0.5 * e - 0.25) * (0.3 + 0.7 * det);
    }
    ti[T_CLIFF] = rk_t;
    ti[T_GRANITE] = rk_t;
    ti[T_GRAVEL] = mix(vec3<f32>(1.0), rk_t, 0.5);

    let o = rt_splat(wp, n, w, ti, dist, px, py);
    // the same macro variation as the clutter's tufts take (rtGrassMean)
    let m = rt_macro(xz);
    var c = o.a * (0.86 + 0.28 * m) * mix(vec3<f32>(1.0), vec3<f32>(1.06, 1.03, 0.9), smoothstep(0.55, 0.9, m));
    // (native, not the JS's: from the air its 14 % of macro variation leaves the grass one flat green. On the grass's
    // share: fields that differ over 300 m and patches over 50 m, as step 2 had, with a drift towards olive)
    let all_w = max(0.001, w[0] + w[1] + w[2] + w[3] + w[4] + w[5] + w[6] + w[7] + w[8] + w[9] + w[11]);
    let grass_share = clamp((w[T_GRASS] + w[T_DRY] + w[T_MEADOW]) / all_w, 0.0, 1.0);
    let field = spread(fbm3(xz * 0.0035));
    let patches = spread(fbm3(xz * 0.021 + vec2<f32>(31.0, 7.0)));
    let vary = mix(0.78, 1.14, patches) * mix(0.9, 1.08, field);
    let olive = mix(vec3<f32>(1.0), vec3<f32>(1.16, 1.0, 0.78), smoothstep(0.35, 0.8, field * 0.6 + patches * 0.4) * 0.6);
    c *= mix(vec3<f32>(1.0), vary * olive, grass_share);
    // (native, not the JS's: a rock face seen from 200 m has lost the scan's detail to `rt_detail` and is one smooth
    // colour: a dune. The same scans once more at 46 m a repeat, triplanar, as crags: shade and tilt that survive
    // the distance. The bedded scan on the sides, the massive one from above.)
    var n_out = o.n;
    let rock_share = clamp((w[T_CLIFF] + w[T_GRANITE]) / all_w, 0.0, 1.0);
    if rock_share > 0.02 {
        let cs = 1.0 / 46.0;
        var bw = pow(abs(n), vec3<f32>(4.0));
        bw /= bw.x + bw.y + bw.z;
        let fx = g_a(wp.zy * cs, 5, px.zy * cs, py.zy * cs).rgb * 2.0 * ground.k[5].rgb;
        let fz = g_a(wp.xy * cs, 5, px.xy * cs, py.xy * cs).rgb * 2.0 * ground.k[5].rgb;
        let fy = g_a(wp.xz * cs, 6, px.xz * cs, py.xz * cs).rgb * 2.0 * ground.k[6].rgb;
        let bx = g_b(wp.zy * cs, 5, px.zy * cs, py.zy * cs);
        let bz = g_b(wp.xy * cs, 5, px.xy * cs, py.xy * cs);
        let by = g_b(wp.xz * cs, 6, px.xz * cs, py.xz * cs);
        let lum = dot(fx * bw.x + fz * bw.z + fy * bw.y, vec3<f32>(0.3333));
        let crag = clamp(1.0 + (lum - 1.0) * 2.2, 0.45, 1.6);
        c = mix(c, c * crag, rock_share);
        var dd = vec3<f32>(0.0, bx.y * 2.0 - 1.0, bx.x * 2.0 - 1.0) * bw.x
            + vec3<f32>(bz.x * 2.0 - 1.0, bz.y * 2.0 - 1.0, 0.0) * bw.z
            + vec3<f32>(by.x * 2.0 - 1.0, 0.0, by.y * 2.0 - 1.0) * bw.y;
        dd -= n * dot(dd, n);
        n_out = normalize(n_out + dd * 1.1 * rock_share);
    }
    var rough = o.r;
    // wet sand and mud shine (the scans are dry)
    rough = mix(rough, rough * 0.45, clamp(w[T_WETSAND] / max(sand_w + grass_w + rock_w, 1e-3), 0.0, 1.0));

    // cliffs: bedding bands (level, wavy, 2.5 to 4 m), a warm / cool tint over tens of metres, thin grassy ledges
    // along the bands, a dark wet foot at the sea
    var cl_ao = 0.0;
    let cliff = (w[T_CLIFF] + w[T_GRANITE]) / all_w * smoothstep(0.3, 0.65, sl);
    if cliff > 0.01 {
        let yy = y + 4.0 * rk_n2(xz * 0.017) + 1.3 * rk_n2(xz * 0.09 + 2.0);
        let band = fract(yy / (3.0 + 0.9 * rk_n2(xz * 0.006 + 4.0)));
        let st = 1.05 + 0.4 * smoothstep(0.05, 0.35, band) * (1.0 - smoothstep(0.55, 0.9, band))
            + 0.25 * rk_n2(vec2<f32>(floor(yy / 3.4), 3.7));
        let tint = mix(vec3<f32>(1.1, 1.0, 0.86), vec3<f32>(0.88, 0.93, 1.04), rk_n2(xz * 0.011 + vec2<f32>(yy * 0.02, 0.0)));
        let ledge = smoothstep(0.86, 0.97, band) * smoothstep(0.4, 0.55, rk_n2(xz * 0.21 + 9.0)) * smoothstep(4.0, 9.0, y);
        // (the JS's beds only lighten a face, 1.05 to 1.7, for its shadowed cliffs; under this exposure a sunlit
        // peak went to 222 of 255. Here the same beds lie round 1: 0.85 to 1.24)
        c = mix(c, c * ((st - 1.3) * 0.6 + 1.0) * tint, cliff);
        c = mix(c, vec3<f32>(0.04, 0.096, 0.017) * (0.85 + 0.3 * rk_n2(xz * 0.7)), ledge * cliff * 0.85);
        c *= 1.0 - 0.4 * cliff * (1.0 - smoothstep(1.0, 5.0, y));
        cl_ao = cliff;
    }
    // the shore: the dark intertidal band on rock (weed and wet stone)
    let tide = 1.15 + 0.25 * rk_n2(xz * 0.15) + 0.08 * sin(time * 0.4 + xz.x * 0.03);
    let inter = (1.0 - smoothstep(tide - 0.35, tide, y)) * (w[T_CLIFF] + w[T_GRANITE] + w[T_GRAVEL])
        / max(0.001, w[T_CLIFF] + w[T_GRANITE] + w[T_GRAVEL] + grass_w + sand_w + mud_w + soil_w);
    let weed = mix(vec3<f32>(0.012, 0.014, 0.008), vec3<f32>(0.026, 0.04, 0.012), mix(0.5, rk_n2(xz * 1.7), det))
        * (1.0 + (0.4 * rk_n2(xz * 5.0) - 0.2) * det);
    c = mix(c, weed, inter * 0.8);
    rough = mix(rough, 0.3, inter);
    // the sea bed darkens with depth (ground.rs did it in the vertex colour)
    c *= clamp(1.0 + min(y, 0.0) / 8.0, 0.25, 1.0);

    var out: GroundOut;
    out.col = c;
    out.n = n_out;
    out.rough = clamp(rough, 0.08, 1.0);
    out.ao = mix(o.ao, 1.0, cl_ao * 0.8);
    out.h = o.h; // ngc-appgfx
    return out;
}

// ==== FLORA CANOPY (app-flora3, the vegetation agent's block; nature.rs `FAR_TREES`, `FAR_SCRUB_END`) ====
// Beyond the trees' last level the woods are the ground's own shading. The zone's trees and scrub stand where main.js
// puts them (ngc_world::naturehost `zone_trees`, `build_shrubs`): tries spread evenly over the zone and kept with a
// probability from a woodland field (the trees: the JS's gradient noise, `fbm` of three octaves at 900 m and one
// `noise` at 240 m, its permutation table below; the scrub: a product of sines), on land of the right height and
// slope. The expected number of trees a square metre is that probability times a constant (the tries per square
// metre: 0.002629 for the trees, 0.002996 for the scrub, worked out from the real counts, 9,600 and 6,000; in 100 m
// cells the expectation follows the real trees with a correlation of 0.93, the scrub 0.80). From the density: the
// share of the ground a crown hides as seen from the eye (more at a low angle: a crown is taller than it is wide) and
// the share in a crown's shadow; the ground takes the crowns' colour and the shadows' tone by those shares. It comes
// in as the trees' far cards go (the same distances, linear: nature.rs), so the woods do not end at a radius.
var<private> FLORA_PERM: array<u32, 64> = array<u32, 64>(
    299422935u, 160171781u, 3912547698u, 1029278456u, 4207807029u, 589209272u, 2305894259u, 1672561113u,
    3143576966u, 2739525195u, 1362201489u, 971649842u, 1302196773u, 3108203293u, 2450996015u, 1326830919u,
    2965884320u, 1700692031u, 1403523828u, 1534399678u, 4267350453u, 677799920u, 2585426750u, 3281494405u,
    2771298760u, 3884094849u, 2105013660u, 3486109762u, 1484336380u, 2399975255u, 2265926271u, 2200008278u,
    2884405254u, 4044582627u, 413582052u, 3803624250u, 1286236674u, 3322646057u, 77536428u, 3124231656u,
    3253618245u, 3312436332u, 1079888411u, 3219874534u, 2422856600u, 1745403055u, 1426027521u, 4217492092u,
    2027117772u, 950476868u, 3760638754u, 3751208438u, 1014690707u, 4149584996u, 3977884173u, 4016902175u,
    3698365665u, 4182642349u, 819634909u, 1613449438u, 2216996406u, 3222678142u, 13717507u, 3030078093u,
);
fn flora_perm(i: u32) -> u32 {
    let k = i & 255u;
    return (FLORA_PERM[k >> 2u] >> ((k & 3u) * 8u)) & 255u;
}
fn flora_grad(h: u32, dx: f32, dz: f32) -> f32 {
    var gx = array<f32, 8>(1.0, -1.0, 1.0, -1.0, 1.414, -1.414, 0.0, 0.0);
    var gz = array<f32, 8>(1.0, 1.0, -1.0, -1.0, 0.0, 0.0, 1.414, -1.414);
    let k = h & 7u;
    return gx[k] * dx + gz[k] * dz;
}
// ngc_world::noise::noise (world.js `noise`)
fn flora_noise(x: f32, z: f32) -> f32 {
    let xi = floor(x);
    let zi = floor(z);
    let xf = x - xi;
    let zf = z - zi;
    let xx = u32(i32(xi) & 255);
    let zz = u32(i32(zi) & 255);
    let u = xf * xf * xf * (xf * (xf * 6.0 - 15.0) + 10.0);
    let v = zf * zf * zf * (zf * (zf * 6.0 - 15.0) + 10.0);
    let a = flora_grad(flora_perm(flora_perm(xx) + zz), xf, zf);
    let b = flora_grad(flora_perm(flora_perm(xx + 1u) + zz), xf - 1.0, zf);
    let c = flora_grad(flora_perm(flora_perm(xx) + zz + 1u), xf, zf - 1.0);
    let d = flora_grad(flora_perm(flora_perm(xx + 1u) + zz + 1u), xf - 1.0, zf - 1.0);
    return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
// ngc_world::noise::fbm(x, z, 3)
fn flora_fbm3(x0: f32, z0: f32) -> f32 {
    var x = x0;
    var z = z0;
    var s = 0.0;
    var a = 1.0;
    var n = 0.0;
    for (var o = 0; o < 3; o++) {
        s += flora_noise(x, z) * a;
        n += a;
        a *= 0.5;
        let t = x * 1.6 - z * 1.2;
        z = x * 1.2 + z * 1.6;
        x = t + 17.3;
    }
    return s / n;
}
// A hash of a cell of the far woods' lattice: (present, x, z, size), each 0..1.
fn flora_cell(c: vec2<f32>) -> vec4<f32> {
    var p4 = fract(vec4<f32>(c.x, c.y, c.x, c.y) * vec4<f32>(0.1031, 0.103, 0.0973, 0.1099));
    p4 += dot(p4, p4.wzxy + 33.33);
    return fract((p4.xxyz + p4.yzzw) * p4.zywx);
}

// The far woods and scrub on the ground's colour `col` at `wp` (normal `n`, `dist` from the eye).
// The trees are a stipple: on a 14 m lattice each cell holds a crown with the woods' probability (the density above
// times the cell's area), at a place and size of its own; a crown is drawn as the ellipse it hides on the ground as
// seen from the eye (a sphere of radius r at 1.6 r up: stretched along the view by 1 / sin of the view's angle, and
// set back from its root by the crown's height), its shadow as the ellipse the sun throws, so that the far woods
// keep the dots the trees made, with their shadows. Where a crown is smaller than a pixel across the stipple gives way
// to its average (the smooth term). The scrub is always the smooth term (its crowns cover under 1 % of the ground).
fn flora_canopy(col: vec3<f32>, wp: vec3<f32>, n: vec3<f32>, dist: f32) -> vec3<f32> {
    // the trees' far cards go from 2,000 to 3,000 m, the scrub's from 410 to 630 m (nature.rs `FAR_TREES`,
    // `FAR_SCRUB_END`)
    let wt = clamp((dist - 2000.0) / 1000.0, 0.0, 1.0);
    let ws = clamp((dist - 410.0) / 220.0, 0.0, 1.0);
    if (wt <= 0.0 && ws <= 0.0) || wp.y < 2.5 || abs(wp.x) > 2560.0 || abs(wp.z) > 2560.0 {
        return col;
    }
    let x = wp.x;
    let z = wp.z;
    // the trees: woodland, mixed, open (0.85, 0.25, 0.025 of the tries kept), below ~300 m, on slopes under ~37 deg
    // (the noise only where the trees' term is on: from the air most of the picture lies between 410 and 2,000 m)
    var pt = 0.0;
    if wt > 0.0 {
        let wd = flora_fbm3(x / 900.0 + 5.5, z / 900.0 + 9.2) + 0.3 * flora_noise(x / 240.0 + 1.3, z / 240.0 - 4.1);
        pt = select(select(0.025, 0.25, wd > -0.02), 0.85, wd > 0.12);
        pt *= step(wp.y, 300.0 - 40.0 * flora_noise(x / 300.0, z / 300.0)) * step(0.8, n.y);
    }
    // the scrub: stands where a product of sines says, 3 to 280 m, slopes under ~44 deg
    let stand = sin(x * 0.021 + sin(z * 0.017) * 2.3) * sin(z * 0.019 - x * 0.006 + 1.3);
    var ps = min(1.0, 0.08 + 0.7 * max(0.0, stand - 0.15));
    ps *= step(3.0, wp.y) * step(wp.y, 280.0) * step(0.72, n.y);
    // crowns a square metre of ground (density times a crown's area: an oak or pine about 25 m2, a scrub 6.6 m2)
    let rt = 0.002629 * pt * 25.0;
    let rs = 0.002996 * ps * 6.6 * ws;
    let v = normalize(wp - view.world_position);
    let sin_e = max(abs(v.y), 0.08);
    let cot = min(length(v.xz) / max(abs(v.y), 0.03), 8.0);
    // the smooth term: a crown hides more ground at a low angle (trees 1.2 times as tall as wide, scrub 0.8); in a
    // crown's shadow (the sun about 25 deg up: about twice a crown's area), of the ground still seen
    let cv_s = 1.0 - exp(-(rt * (1.0 + 1.2 * cot) + rs * (1.0 + 0.8 * cot)));
    let csh_s = (1.0 - exp(-(rt + rs) * 2.0)) * (1.0 - cv_s);
    var cv = cv_s * mix(ws * rs / max(rt + rs, 1e-6), 1.0, wt);
    var csh = csh_s * mix(ws * rs / max(rt + rs, 1e-6), 1.0, wt);
    // the stipple, where a crown (about 2.9 m across its radius) is a pixel or more (the footprint across the view:
    // about the distance over 935 at 1080 lines and 60 deg)
    let foot = dist * 0.00107;
    let w_st = (1.0 - smoothstep(1.0, 2.5, foot / 2.9)) * wt * step(0.001, pt);
    if w_st > 0.0 {
        let g = 14.0;
        let eh = normalize(v.xz + vec2<f32>(1e-5, 0.0));
        let side = vec2<f32>(-eh.y, eh.x);
        // the sun (main.rs: the light at (0.55, 0.42, 0.72) looking at the origin)
        let sun = normalize(vec3<f32>(0.55, 0.42, 0.72));
        let sh_dir = -normalize(sun.xz);
        let prob = pt * 0.002629 * g * g;
        var cover = 0.0;
        var shade = 0.0;
        // the crowns that can hide this point stand between it and the eye (up to ~50 m back); those whose shadow
        // falls on it stand towards the sun (up to ~17 m)
        for (var k = 0; k < 6; k++) {
            for (var i = -1; i <= 1; i++) {
                var at = wp.xz - eh * (f32(k) * g * 0.8) + side * (f32(i) * g);
                if k >= 4 {
                    at = wp.xz - sh_dir * (f32(k - 4) * g) + side * (f32(i) * g);
                }
                let c = floor(at / g);
                let h = flora_cell(c);
                if h.x >= prob {
                    continue;
                }
                let r = 2.9 * (0.75 + 0.5 * h.w);
                let hc = 1.6 * r;
                let root = (c + vec2<f32>(0.15) + 0.7 * h.yz) * g;
                let soft = clamp(foot / r, 0.08, 1.0);
                // the crown as the eye sees it on the ground
                let d = wp.xz - (root + eh * hc * cot);
                let m = sqrt(pow(dot(d, eh) * sin_e / r, 2.0) + pow(dot(d, side) / r, 2.0));
                cover = max(cover, 1.0 - smoothstep(1.0 - soft, 1.0 + soft, m));
                // its shadow
                let ds = wp.xz - (root + sh_dir * hc * length(sun.xz) / sun.y);
                let ms = sqrt(pow(dot(ds, sh_dir) * sun.y / r, 2.0) + pow(dot(ds, vec2<f32>(-sh_dir.y, sh_dir.x)) / r, 2.0));
                shade = max(shade, 1.0 - smoothstep(1.0 - soft, 1.0 + soft, ms));
            }
        }
        cv = mix(cv, max(cover, cv_s * rs / max(rt + rs, 1e-6)), w_st);
        csh = mix(csh, shade * (1.0 - cover), w_st);
    }
    // the crowns' colour (trees.rs `SPECIES`' leaf albedo, three quarters for their own shade); shadowed ground keeps
    // about a third of its light
    let crown = vec3<f32>(0.052, 0.09, 0.028);
    return col * (1.0 - cv - 0.68 * csh) + crown * cv;
}
// ==== END FLORA CANOPY ====

// ---- ngc-appgfx BEGIN: the near ground displaced as geometry (relief.rs: what tessellation is for, without one)
// relief.rs draws the zone grid's cells round the eye once more, each 2.5 m cell cut into a fine grid that lies
// exactly on the ground's own triangles (the same heights, normals and weights, interpolated as the rasteriser
// would). Here each of its vertices is lifted along the normal by the blended scans' own height (the same blend the
// colour takes: `ground_splat_d`, `RtOut.h`), faded out with distance so that the patch's edge is the plain ground.
// Only upwards: the plain ground under it loses the depth test, and a wheel or a boot on the simulation's ground is
// in the relief by at most its depth, never above it. The prepass (and with it the occlusion, the contact shadows
// and the rays) sees the flat ground.
// Each scan's depth at full strength (m; matlib.rs GROUND_LAYERS order): the grasses' scans are blades (the grass
// is the clutter's), so barely; soil and mud clods; the rocks' faces; sand ripples; the gravel's stones.
fn relief_depth_g(l: i32) -> f32 {
    var arr = L_ARR;
    var d = array<f32, 9>(0.01, 0.01, 0.03, 0.025, 0.03, 0.10, 0.08, 0.015, 0.04);
    return d[arr[l]];
}
#ifdef NGC_RELIEF_PATCH
// x, y: the fade's start and end (m from the eye), z: the vertices' spacing (m), w: strength (`--relief-ground`)
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> patch_p: vec4<f32>;
@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
    var wp = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif
#ifdef VERTEX_UVS_B
    out.uv_b = vertex.uv_b;
#endif
#ifdef VERTEX_COLORS
    out.color = vertex.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
    let dist = distance(view.world_position, wp.xyz);
    let fade = (1.0 - smoothstep(patch_p.x, patch_p.y, dist)) * patch_p.w;
#ifdef VERTEX_UVS_B
    if fade > 0.001 && ground.p0.x > 0.5 {
        let n = normalize(out.world_normal);
        // the footprint: a pixel's or the spacing, whichever is larger (the height filtered to what the vertices
        // can hold, the same at every frame for a vertex that does not move)
        let fp = max(dist * 2.0 / (view.clip_from_view[1][1] * view.viewport.w), patch_p.z);
        let g = ground_splat_d(wp.xyz, n, vec4<f32>(vertex.uv, vertex.uv_b), dist, globals.time,
            vec3<f32>(fp, 0.0, 0.0), vec3<f32>(0.0, 0.0, fp));
        wp = vec4<f32>(wp.xyz + n * g.h * fade, 1.0);
    }
#endif
    out.world_position = wp;
    out.position = position_world_to_clip(wp.xyz);
    return out;
}
#endif
// ---- ngc-appgfx END

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    // the engine's occlusion comes out in shallow bands on flat ground seen at an angle (unit.wgsl says why):
    // occlusion shallower than 12 % is taken as none
    pbr_input.diffuse_occlusion = saturate(pbr_input.diffuse_occlusion / 0.88);
    pbr_input.specular_occlusion = saturate(pbr_input.specular_occlusion / 0.88);

    let wp = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let dist = distance(view.world_position, wp);
    // each scale is gone before its pattern is smaller than a pixel
    let micro_w = 1.0 - smoothstep(50.0, 200.0, dist);
    let meso_w = 1.0 - smoothstep(900.0, 3500.0, dist);

    var col = pbr_input.material.base_color.rgb;
    var rough = 0.95;
    var bumped = n;
    var cavity = 1.0;
    if ground.p0.x > 0.5 {
        // ---- step 9: the ground's materials (the surface weights ride in the two UV sets: ground.rs)
#ifdef VERTEX_UVS_B
        let sw = vec4<f32>(in.uv, in.uv_b);
#else
        let sw = vec4<f32>(0.0);
#endif
        let g = ground_splat(wp, n, sw, dist, globals.time);
        col = g.col;
        // ==== FLORA CANOPY (app-flora3): the far woods and scrub (the block above `fragment`) ====
        col = flora_canopy(col, wp, n, dist);
        rough = g.rough;
        bumped = g.n;
        cavity = g.ao;
    } else {
    // ---- step 2 (not indented: it is the older path, kept whole for `--look 2` to `8`)
    // how much of this point is vegetation: the class colours are green only for grass and marsh
    let green = clamp((col.g - max(col.r, col.b)) * 12.0, 0.0, 1.0);

    let field = fbm3(wp.xz * 0.0035);                       // 300 m: whole fields differ
    let patches = fbm3(wp.xz * 0.021 + vec2<f32>(31.0, 7.0)); // 50 m
    let meso = fbm3(wp.xz * 0.19);                          // 5 m
    let micro = fbm3(wp.xz * 2.3 + vec2<f32>(1.7, 4.2));    // 0.4 m

    // ---- grass: lush and dry, mottled, worn to soil in places
    // (the noises cluster round 0.5: `spread` stretches that to the whole of 0..1)
    let dry = smoothstep(0.35, 0.75, spread(field) * 0.6 + spread(patches) * 0.4);
    // a field's grass is duller than the class colour: less saturated, and straw-coloured where it is dry
    let grey = dot(col, vec3<f32>(0.3, 0.6, 0.1));
    var grass = mix(vec3<f32>(grey), col, 0.82) * mix(0.72, 1.12, spread(patches));
    grass = mix(grass, grass * vec3<f32>(1.55, 1.18, 0.74), dry * 0.6);
    grass *= mix(1.0, mix(0.84, 1.16, spread(meso)), meso_w * 0.85);
    grass *= mix(1.0, mix(0.8, 1.2, spread(micro)), micro_w);
    let soil = vec3<f32>(0.165, 0.118, 0.072);
    let worn = (1.0 - smoothstep(0.16, 0.34, spread(micro) * 0.5 + spread(meso) * 0.5)) * micro_w * mix(0.3, 0.75, dry);
    grass = mix(grass, soil * mix(0.85, 1.15, spread(micro)), worn);

    // ---- everything else (sand, mud, shingle, the sea bed): grain and patches only
    var bare = col * mix(0.88, 1.12, spread(patches));
    bare *= mix(1.0, mix(0.86, 1.14, spread(micro)), micro_w) * mix(1.0, mix(0.92, 1.08, spread(meso)), meso_w);
    col = mix(bare, grass, green);

    // ---- rock where the ground is steep: beds that run level round a slope, broken by the noise
    let slope = 1.0 - n.y;
    let rock_w = smoothstep(0.20, 0.42, slope + (meso - 0.5) * 0.5 * meso_w);
    let beds = spread(fbm3(vec2<f32>(wp.y * 0.85 + meso * 4.0, (wp.x + wp.z) * 0.015)));
    var rock = mix(vec3<f32>(0.145, 0.135, 0.12), vec3<f32>(0.36, 0.335, 0.30), beds);
    rock *= mix(1.0, mix(0.8, 1.2, spread(micro)), micro_w);
    // lichen and grass keep a hold where the rock is not too steep
    rock = mix(rock, rock * vec3<f32>(0.8, 0.95, 0.7), green * (1.0 - smoothstep(0.42, 0.7, slope)) * spread(patches));
    col = mix(col, rock, rock_w);

    // ---- wet at the water line (not on grass)
    let wet = (1.0 - smoothstep(0.1, 1.0, wp.y)) * (1.0 - green) * (1.0 - rock_w * 0.5);
    col = mix(col, col * 0.6, wet);

    rough = mix(0.93, 0.97, green);
    rough = mix(rough, 0.86, rock_w);
    rough = mix(rough, 0.32, wet * 0.85);

    // ---- the bump, from the relief's slope in world x and z
    let eps = 0.12;
    let rockiness = rock_w;
    let h0 = relief(wp.xz, micro_w, meso_w, rockiness);
    let hx = relief(wp.xz + vec2<f32>(eps, 0.0), micro_w, meso_w, rockiness);
    let hz = relief(wp.xz + vec2<f32>(0.0, eps), micro_w, meso_w, rockiness);
    let g = vec2<f32>(hx - h0, hz - h0) / eps;
    bumped = normalize(n + vec3<f32>(-g.x, 0.0, -g.y) * mix(0.55, 0.9, rock_w));
    }

    // ---- the helicopter pads and their aprons, over everything else (the paint's colours squared to linear)
    let fwp = max(fwidth(wp.x), fwidth(wp.z));
    let pad = pad_paint(wp, fwp, dist);
    col = mix(col, pad.rgb * pad.rgb, pad.a);
    rough = mix(rough, 0.9, pad.a);

    // the cavities between blades and stones shut out some of the sky (not on a pad)
    let occ = mix(1.0, cavity, 0.8 * (1.0 - pad.a));
    pbr_input.diffuse_occlusion *= occ;
    pbr_input.specular_occlusion *= occ;
    // ---- ngc-appgfx BEGIN: the rays' texel (rt.rs); their occlusion where it is deeper (rtsun.wgsl)
    let rt_m = rt_texel(in.position.xy);
    // (the occlusion rays are two a pixel: their share is averaged over the pixel and its four neighbours)
    var rt_a = rt_m;
    rt_a.g = (2.0 * rt_m.g + rt_texel(in.position.xy + vec2<f32>(1.0, 0.0)).g
        + rt_texel(in.position.xy - vec2<f32>(1.0, 0.0)).g + rt_texel(in.position.xy + vec2<f32>(0.0, 1.0)).g
        + rt_texel(in.position.xy - vec2<f32>(0.0, 1.0)).g) / 6.0;
    rt_ao(&pbr_input, rt_a);
    // ---- ngc-appgfx END
    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    pbr_input.material.perceptual_roughness = rough;
    // (concrete is flat: the ground's bump stops at the pad's edge)
    pbr_input.N = normalize(mix(bumped, n, pad.a));

    var out: FragmentOutput;
    // ---- ngc-appgfx BEGIN: the sun's shadow by rays near the eye (rtsun.wgsl says how)
    let sun_vis = rt_begin(&pbr_input, rt_m.r, rt_weight(rt_m, wp), 1.0);
    out.color = apply_pbr_lighting(pbr_input);
    out.color = rt_end(out.color, pbr_input, sun_vis, rt_m);
    // ---- ngc-appgfx END
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
