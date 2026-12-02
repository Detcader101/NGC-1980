// Trees (native/app/ngc-app/src/nature.rs): the fragment stage of renderkit/nature.js `natureMaterial`, as an
// extension of the engine's standard material.
//
// PORTED from the JS material's patches: the leaf cards (the atlas mask held up in the small mips and sharpened to a
// one-pixel edge, the leaf-to-leaf shade), the leaf mottling fixed in the world, the light through the leaves
// (the sun behind the canopy, a wrap on the shaded side, the cards' glow against the sun), the instance colour and
// gain on the vertex colour, the back faces of trunks and hulls dropped, both faces of a card lit by the bent
// normal. The maths is `ngc_models_world::natureshader` (tested against a transcription of the GLSL).
//
// What the engine does instead of the JS: the LOD cross-fade (its visibility ranges, dithered), and the lighting
// (the JS is three's Lambert; here the standard material, matt).
//
// The vertex's extra values arrive in the engine's standard slots (nature.rs `mesh_of`): `aCard` as the vertex
// colour's alpha, `aLUv` as the first UV set, (`aSway`, `aLeaf`) as the second. The instance's colour `aC` and its
// seed are the mesh's tag.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, lights, globals, visibility_ranges, VISIBILITY_RANGE_UNIFORM_BUFFER_SIZE},
    mesh_bindings::mesh,
    mesh_functions,
    view_transformations::position_world_to_clip,
}

// ---- the levels' hand-over (app-flora3; a native departure from the engine's dithered cross-fade). KEEP IN STEP
// with nature_prepass.wgsl: `lod_presence`, `card_grow`, `lod_noise`.
// The engine fades a level in and out across its visibility range's bands with a 4 x 4 screen-door pattern in 16
// steps: a chequer in a still, a shimmer in motion. Here the same range is read as a continuous presence (1 inside
// the level's range, 0..1 across a band, measured from the view's LOD origin as the engine does, so the shadow
// passes fade with the picture); a card tree's turning cards grow and shrink about their pivots, each on its own
// part of the band; everything else dissolves by a noise that changes every frame, which the temporal
// anti-aliasing resolves into a blend. The prepass draws the same pixels (the same noise on the same pixel and
// frame), as the picture's depth test needs.
fn lod_presence(instance_index: u32, origin: vec3<f32>) -> f32 {
#if AVAILABLE_STORAGE_BUFFER_BINDINGS >= 6
    let n = arrayLength(&visibility_ranges);
#else
    let n = u32(VISIBILITY_RANGE_UNIFORM_BUFFER_SIZE);
#endif
    let i = mesh[instance_index].flags & 0xffffu;
    if i >= n {
        return 1.0;
    }
    let r = visibility_ranges[i];
    let d = length(view.lod_view_world_position.xyz - origin);
    let fin = select(clamp((d - r.x) / max(r.y - r.x, 1e-3), 0.0, 1.0), 1.0, r.y <= r.x);
    let fout = select(clamp((r.w - d) / max(r.w - r.z, 1e-3), 0.0, 1.0), 1.0, r.w <= r.z);
    return min(fin, fout);
}

// A turning card's size (0..1) at its level's presence: each card (by a hash of its pivot) grows over its own 40 %
// of the band, so a crown thins and fills card by card instead of all at once.
fn card_grow(presence: f32, pivot: vec3<f32>) -> f32 {
    let h = fract(sin(dot(pivot, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453);
    let g = clamp((presence - 0.6 * h) / 0.4, 0.0, 1.0);
    return g * g * (3.0 - 2.0 * g);
}

// The dissolve's noise at a pixel (interleaved gradient noise, moved every frame).
fn lod_noise(frag: vec2<f32>) -> f32 {
    let p = frag + 5.588238 * f32(globals.frame_count % 64u);
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

struct NatureParams {
    // x: uNatGain; y: 1 for the clutter (it shrinks into the ground with distance); z: the clutter's radius (m);
    // w: 1 for grass (the tuft takes the ground's grass colour)
    p0: vec4<f32>,
    // rgb: the ground's grass colour; w: 1 = the ground is splatted (look step 9): the tuft takes the grass's mean
    // colour at its own place instead (`ground_grass_mean`)
    p1: vec4<f32>,
}

#ifdef BINDLESS
#import bevy_render::bindless::{bindless_samplers_filtering, bindless_textures_2d}

struct NatureIndices {
    params: u32,
    atlas: u32,
    atlas_sampler: u32,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage> nature_indices: array<NatureIndices>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<storage> nature_array: array<NatureParams>;
#else   // BINDLESS
@group(#{MATERIAL_BIND_GROUP}) @binding(50) var<uniform> nature_data: NatureParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(51) var leaf_atlas: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(52) var leaf_sampler: sampler;
#endif  // BINDLESS

// The atlas's size in texels (the leaf atlas is 768 x 256; a scanned bush's own texture is square: flora.rs).
fn atlas_size(slot: u32) -> vec2<f32> {
#ifdef BINDLESS
    return vec2<f32>(textureDimensions(bindless_textures_2d[nature_indices[slot].atlas]));
#else   // BINDLESS
    return vec2<f32>(textureDimensions(leaf_atlas));
#endif  // BINDLESS
}

fn atlas_at(uv: vec2<f32>, slot: u32) -> vec4<f32> {
#ifdef BINDLESS
    return textureSample(
        bindless_textures_2d[nature_indices[slot].atlas],
        bindless_samplers_filtering[nature_indices[slot].atlas_sampler],
        uv,
    );
#else   // BINDLESS
    return textureSample(leaf_atlas, leaf_sampler, uv);
#endif  // BINDLESS
}

fn atlas_grad(uv: vec2<f32>, ddx: vec2<f32>, ddy: vec2<f32>, slot: u32) -> vec4<f32> {
#ifdef BINDLESS
    return textureSampleGrad(
        bindless_textures_2d[nature_indices[slot].atlas],
        bindless_samplers_filtering[nature_indices[slot].atlas_sampler],
        uv,
        ddx,
        ddy,
    );
#else   // BINDLESS
    return textureSampleGrad(leaf_atlas, leaf_sampler, uv, ddx, ddy);
#endif  // BINDLESS
}

// ---- the card trees (trees.rs; a native addition). KEEP IN STEP with nature_prepass.wgsl: `toward_eye`,
// `card_corner`, `far_card_fade`, `cut_threshold`.
// The direction from a point towards the eye: a perspective view's eye is its place; an orthographic view (a sun's
// shadow cascade) looks along its own axis.
fn toward_eye(p: vec3<f32>) -> vec3<f32> {
    if view.clip_from_view[3][3] == 1.0 {
        return normalize(view.world_from_view[2].xyz);
    }
    return normalize(view.world_position - p);
}

// A card that turns to the eye (colour.a 2): `off` (colour.g, .b) is its corner's offset from its pivot at rest, in
// the model's x-y plane; the corner is put at that offset in the plane facing the eye, upright as the view is.
fn card_corner(world_from_local: mat4x4<f32>, position: vec3<f32>, off: vec2<f32>, grow: f32) -> vec3<f32> {
    let pivot = (world_from_local * vec4<f32>(position - vec3<f32>(off, 0.0), 1.0)).xyz;
    let t = toward_eye(pivot);
    let r = normalize(cross(view.world_from_view[1].xyz, t));
    let u = cross(t, r);
    return pivot + (r * off.x + u * off.y) * (length(world_from_local[0].xyz) * grow);
}

// The far level's upright card (colour.a 3): the whole tree from the side, turning about the upright to the eye
// (`off` its corner's offset from its centre at rest, in the x-y plane).
fn far_corner(world_from_local: mat4x4<f32>, position: vec3<f32>, off: vec2<f32>) -> vec3<f32> {
    let centre = (world_from_local * vec4<f32>(position - vec3<f32>(off, 0.0), 1.0)).xyz;
    let t = toward_eye(centre);
    var r = vec3<f32>(1.0, 0.0, 0.0);
    if length(t.xz) > 1e-4 {
        r = normalize(vec3<f32>(t.z, 0.0, -t.x));
    }
    return centre + (r * off.x + vec3<f32>(0.0, off.y, 0.0)) * length(world_from_local[0].xyz);
}

// How squarely a far card faces the eye: the upright one (3) as the eye's horizontal share, the flat one (4) as its
// vertical share. The fragment stages thin a far card out as it turns away, so none is seen as a blade, and the eye
// rising above a tree trades the one for the other.
fn far_card_fade(card: f32, wp: vec3<f32>) -> f32 {
    let t = toward_eye(wp);
    if card > 3.5 {
        return abs(t.y);
    }
    return length(t.xz);
}

// The cut-out's threshold: half-way, raised to nothing left as a far card turns away (`fade` its colour.g).
fn cut_threshold(card: f32, fade: f32) -> f32 {
    if card > 3.5 {
        return mix(1.02, 0.5, smoothstep(0.62, 0.85, fade));
    }
    if card > 2.5 {
        return mix(1.02, 0.5, smoothstep(0.35, 0.6, fade));
    }
    return 0.5;
}

// The far upright card shows the tree from one side (tile 12) or the other (tile 13), by the instance's seed.
fn far_uv(uv: vec2<f32>, card: f32, tag: u32) -> vec2<f32> {
    if card > 2.5 && card < 3.5 && fract(f32(tag >> 24u) / 255.0 * 3.7) > 0.5 {
        return uv + vec2<f32>(0.125, 0.0);
    }
    return uv;
}

// The bark of a card tree: the atlas's tile 15 (column 3, row 3 of the colour half), wrapped every BARK_M metres
// (uv: metres round and along a limb). `dx`, `dy` the uv's derivatives.
const BARK_M: f32 = 0.5;
// The far cards' colour factor (`fragment`).
const FAR_GAIN: f32 = 1.25;
fn bark_at(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, slot: u32) -> vec3<f32> {
    let size = atlas_size(slot);
    let ts = vec2<f32>(256.0) / size;
    let e = vec2<f32>(0.5) / size;
    let f = fract(uv / BARK_M);
    return atlas_grad(vec2<f32>(3.0) * ts + e + f * (ts - 2.0 * e), dx / BARK_M * ts, dy / BARK_M * ts, slot).rgb;
}

// renderkit/nature.js patchVertex, the wind (ngc_models_world::natureshader::nat_wind): the offset in x and z of a
// vertex `h` metres above the root (aSway times the tree's scale): a slow sway of the whole crown growing with
// h^2 / (1 + 0.04 h^2), a cross sway, and a quick flutter of the foliage (`a_leaf`); `ph` the tree's own phase,
// `t` the clock.
fn nat_wind(position: vec3<f32>, h: f32, ph: f32, a_leaf: f32, t: f32, g: f32) -> vec2<f32> {
    // (`g`: the gust at the plant, `gust`: native)
    let sw = (sin(t * 1.13 + ph) * 0.6 + sin(t * 2.31 + ph * 1.7) * 0.25 + sin(t * 0.37 + ph * 0.3) * 0.4) * g;
    let bend = h * h / (1.0 + 0.04 * h * h);
    let k = sw * 0.012 * bend;
    let q = sin(t * 0.97 + ph * 1.3);
    var wd = vec2<f32>(0.8 * k + 0.6 * q * 0.004 * bend, 0.6 * k - 0.8 * q * 0.004 * bend);
    let f0 = sin(t * 5.1 + dot(position, vec3<f32>(3.1, 2.3, 1.7)) + ph);
    let f1 = cos(t * 4.3 + dot(position, vec3<f32>(1.9, 2.9, 3.7)) + ph);
    let hm = min(h, 3.0);
    wd += vec2<f32>(a_leaf * 0.035 * f0 * hm, a_leaf * 0.035 * f1 * hm) * (0.6 + 0.4 * g);
    return wd;
}

// The gusts (app-flora3; a native departure: the JS sways each tree on its own phase). One field over the whole
// island that every plant reads, grass, bushes and crowns alike: patches of stronger wind some 60 m across, carried
// downwind (the sway's own direction, x 0.8 z 0.6) at 7 m/s, so that a gust is seen to cross a field and go on into
// the trees. 0.35 in a lull to 1.65 in a gust; the sway's mean is the JS's. KEEP IN STEP: nature.wgsl /
// nature_prepass.wgsl `gust`.
fn gust_hash(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
fn gust(xz: vec2<f32>, t: f32) -> f32 {
    let q = (xz - vec2<f32>(0.8, 0.6) * 7.0 * t) / 60.0;
    let i = floor(q);
    let f = fract(q);
    let u = f * f * (3.0 - 2.0 * f);
    let n = mix(
        mix(gust_hash(i), gust_hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(gust_hash(i + vec2<f32>(0.0, 1.0)), gust_hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
    return 0.35 + 1.3 * smoothstep(0.15, 0.85, n);
}


// renderkit/nature.js patchVertex, the clutter's shrink into the ground (natureshader::clutter_shrink): each
// instance at its own distance by its rank (the rarer survive farther), within the clutter's radius `r`.
fn clutter_shrink(root: vec3<f32>, seed: f32, r: f32, eye: vec3<f32>) -> f32 {
    let rk = fract(seed * 7.31);
    let ri = r * (0.38 + 0.62 * (1.0 - rk));
    return 1.0 - smoothstep(ri * 0.72, ri, distance(root, eye));
}

// The eye the clutter's shrink is measured from: the camera's place in every pass. The engine gives every view
// its LOD origin (`lod_view_world_position`: a camera's own place; for a directional light's shadow cascades the
// place of the camera they are drawn for), so the shadow passes shrink the clutter as the picture does without any
// material being written. (Until 2026-11-14 the camera's place was written into the clutter's materials, flora.rs
// `eye`: a written material has every entity that wears it prepared again, 3.7 ms a frame in flight; then every
// 6 m, a longer frame several times a second at speed.)
fn clutter_eye() -> vec3<f32> {
    return view.lod_view_world_position;
}

// The wind's offset of one vertex of one tree at time `t`: the tree's place and size from its matrix (times
// `shrink`, the clutter's), its seed from the top byte of its tag, aSway and aLeaf from the second UV set.
fn tree_wind(world_from_local: mat4x4<f32>, tag: u32, position: vec3<f32>, sway_leaf: vec2<f32>, t: f32, shrink: f32) -> vec2<f32> {
    let size = length(world_from_local[0].xyz) * shrink;
    let root = world_from_local[3].xyz;
    let seed = f32(tag >> 24u) / 255.0;
    let ph = root.x * 0.131 + root.z * 0.173 + seed * 6.283;
    return nat_wind(position, sway_leaf.x * size, ph, sway_leaf.y, t, gust(root.xz, t));
}

// The vertex stage: the engine's own (bevy_pbr 0.19.1 render/mesh.wgsl, without skinning and morphing, which trees
// do not have) with the wind added to the world position. The clock is the engine's (`globals.time`: seconds
// since the start, wrapping each hour); the JS's stops in the pause menu, which the program does not have yet.
@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
#endif
#ifdef VERTEX_TANGENTS
    // (the scanned rocks' normal maps: flora.rs)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(world_from_local, vertex.tangent, vertex.instance_index);
#endif
    var wp = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    // (where the wind measures a vertex's flutter from: a turning card's pivot, so that it moves as one)
    var sway_at = vertex.position;
#ifdef VISIBILITY_RANGE_DITHER
    let presence = lod_presence(vertex.instance_index, world_from_local[3].xyz);
#else
    let presence = 1.0;
#endif
#ifdef VERTEX_COLORS
    if vertex.color.a > 1.5 && vertex.color.a < 2.5 {
        let grow = card_grow(presence, vertex.position - vec3<f32>(vertex.color.gb, 0.0));
        wp = vec4<f32>(card_corner(world_from_local, vertex.position, vertex.color.gb, grow), 1.0);
        sway_at = vertex.position - vec3<f32>(vertex.color.gb, 0.0);
    }
    if vertex.color.a > 2.5 && vertex.color.a < 3.5 {
        wp = vec4<f32>(far_corner(world_from_local, vertex.position, vertex.color.gb), 1.0);
        sway_at = vertex.position - vec3<f32>(vertex.color.gb, 0.0);
    }
#endif
    let tag = mesh[vertex.instance_index].tag;
#ifdef BINDLESS
    let vslot = mesh[vertex.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let vp0 = nature_array[nature_indices[vslot].params].p0;
    let vp1 = nature_array[nature_indices[vslot].params].p1;
#else   // BINDLESS
    let vp0 = nature_data.p0;
    let vp1 = nature_data.p1;
#endif  // BINDLESS
    // the clutter shrinks into the ground about its root
    var shrink = 1.0;
    if vp0.y > 0.5 {
        let root = world_from_local[3].xyz;
        shrink = clutter_shrink(root, f32(tag >> 24u) / 255.0, vp0.z, clutter_eye());
        wp = vec4<f32>(root + (wp.xyz - root) * shrink, wp.w);
    }
#ifdef VERTEX_UVS_B
    let wd = tree_wind(world_from_local, tag, sway_at, vertex.uv_b, globals.time, shrink);
    wp = vec4<f32>(wp.x + wd.x, wp.y, wp.z + wd.y, wp.w);
#endif
    out.world_position = wp;
    out.position = position_world_to_clip(wp.xyz);
#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif
#ifdef VERTEX_UVS_B
    out.uv_b = vertex.uv_b;
#endif
#ifdef VERTEX_COLORS
    out.color = vertex.color;
    if vertex.color.a > 2.5 {
        out.color.g = far_card_fade(vertex.color.a, wp.xyz);
    }
    // a grass tuft on the splatted ground (step 9) takes the ground's own colour at its root: worked out here, once a
    // vertex (once a pixel cost 0.5 ms a frame on 19,000 tufts, measured)
    if vp0.w > 0.5 && vp1.w > 0.5 {
        let root = world_from_local[3].xyz;
        out.color = vec4<f32>(vertex.color.rgb * ground_grass_mean(root.xz, root.y), vertex.color.a);
    }
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    // (the presence, in 4096ths, where the engine keeps its dither level: `lod_presence`)
    out.visibility_range_dither = i32(round(presence * 4096.0));
#endif
    return out;
}

// Occlusion shallower than this is taken as none (unit.wgsl says why).
const AO_CEILING: f32 = 0.88;
const PI: f32 = 3.14159265;

// ---- the ground's grass at a point, as terrain.wgsl's step 9 colours it before the scans' detail (renderkit/
// terrainmat.js rtGrassMean, with terrain.wgsl's own colours and its field / patch variation). KEEP IN STEP with
// terrain.wgsl: `hash2`, `rk_n2`, `rt_grass_w`, `rt_macro`, `gnoise`, `fbm3`, `spread`, L_BASE's first three, and
// the "native, not the JS's" variation in `ground_splat`.
fn g_hash2(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
fn g_n2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(g_hash2(i), g_hash2(i + vec2<f32>(1.0, 0.0)), f.x),
        mix(g_hash2(i + vec2<f32>(0.0, 1.0)), g_hash2(i + vec2<f32>(1.0, 1.0)), f.x),
        f.y,
    );
}
fn g_gnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a0 = g_hash2(i) * 6.2831853;
    let a1 = g_hash2(i + vec2<f32>(1.0, 0.0)) * 6.2831853;
    let a2 = g_hash2(i + vec2<f32>(0.0, 1.0)) * 6.2831853;
    let a3 = g_hash2(i + vec2<f32>(1.0, 1.0)) * 6.2831853;
    let a = dot(vec2<f32>(cos(a0), sin(a0)), f);
    let b = dot(vec2<f32>(cos(a1), sin(a1)), f - vec2<f32>(1.0, 0.0));
    let c = dot(vec2<f32>(cos(a2), sin(a2)), f - vec2<f32>(0.0, 1.0));
    let d = dot(vec2<f32>(cos(a3), sin(a3)), f - vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y) * 0.7071 + 0.5;
}
fn g_fbm3(p: vec2<f32>) -> f32 {
    let r = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    let q1 = r * p * 2.03 + vec2<f32>(17.3, 9.1);
    let q2 = r * q1 * 2.03 + vec2<f32>(5.7, 31.9);
    return (g_gnoise(p) * 0.5 + g_gnoise(q1) * 0.25 + g_gnoise(q2) * 0.125) / 0.875;
}
fn g_spread(v: f32) -> f32 {
    return clamp((v - 0.5) * 2.6 + 0.5, 0.0, 1.0);
}
fn ground_grass_mean(xz: vec2<f32>, y: f32) -> vec3<f32> {
    var dry = smoothstep(0.58, 0.9, g_n2(xz * 0.045 + 11.0) * 0.8 + g_n2(xz * 0.31 + 2.0) * 0.2) * 0.65
        + smoothstep(140.0, 320.0, y) * 0.35;
    var mead = smoothstep(0.5, 0.78, g_n2(xz * 0.023 + 5.3)) * (1.0 - smoothstep(60.0, 160.0, y));
    dry = clamp(dry, 0.0, 1.0);
    mead *= 1.0 - dry;
    var lush = max(0.0, 1.0 - dry - mead);
    // (the splat is not the weighted mean of its layers: the height blend lets the strongest show. Squared weights
    // come near it; with the plain mean the tufts stood olive on green ground)
    let w2 = vec3<f32>(lush * lush, dry * dry, mead * mead) / max(lush * lush + dry * dry + mead * mead, 1e-4);
    lush = w2.x;
    dry = w2.y;
    mead = w2.z;
    let m = g_n2(xz * 0.011) * 0.55 + g_n2(xz * 0.047 + 3.1) * 0.3 + g_n2(xz * 0.19 + 7.7) * 0.15;
    var c = vec3<f32>(0.095, 0.165, 0.05) * lush + vec3<f32>(0.20, 0.185, 0.075) * dry + vec3<f32>(0.11, 0.18, 0.055) * mead;
    c *= (0.86 + 0.28 * m) * mix(vec3<f32>(1.0), vec3<f32>(1.06, 1.03, 0.9), smoothstep(0.55, 0.9, m));
    let field = g_spread(g_fbm3(xz * 0.0035));
    let patches = g_spread(g_fbm3(xz * 0.021 + vec2<f32>(31.0, 7.0)));
    let vary = mix(0.78, 1.14, patches) * mix(0.9, 1.08, field);
    let olive = mix(vec3<f32>(1.0), vec3<f32>(1.16, 1.0, 0.78), smoothstep(0.35, 0.8, field * 0.6 + patches * 0.4) * 0.6);
    return c * vary * olive;
}

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_output;


#ifdef BINDLESS
    let slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let params = nature_array[nature_indices[slot].params];
#else   // BINDLESS
    let slot = 0u;
    let params = nature_data;
#endif  // BINDLESS
    let gain = params.p0.x;

    let card = in.color.a;
    let leaf = in.uv_b.y;
    let leaf_uv = far_uv(in.uv, in.color.a, mesh[in.instance_index].tag);
    // a card tree (trees.rs): its cards turn to the eye or are its far level, its bark is a photograph
    let tree = params.p1.w > 2.5;

    // the atlas mask, held up in the smaller mips (a mipped mask thins a crown out with distance; a card tree's mips
    // keep their coverage themselves) and sharpened to a one-pixel edge; fetched and differentiated before any branch
    let lt = atlas_at(leaf_uv, slot);
    let duv_x = dpdx(leaf_uv);
    let duv_y = dpdy(leaf_uv);
    let ts = fwidth(leaf_uv) * atlas_size(slot);
    var held = min(1.0, lt.a * (1.0 + 0.3 * max(0.0, log2(max(ts.x, ts.y)))));
    if tree {
        held = lt.a;
    }
    let aw = max(fwidth(held), 0.03);
    let la = clamp((held - cut_threshold(card, in.color.g)) / aw + 0.5, 0.0, 1.0);

    // double-sided for the cards only: trunks and hulls skip their back faces
    if card < 0.5 && !is_front {
        discard;
    }
    if card > 0.5 && la < 0.3 {
        discard;
    }
#ifdef VISIBILITY_RANGE_DITHER
    // the levels' hand-over: a turning card has grown or shrunk already; the rest dissolves (`lod_presence`)
    let presence = f32(in.visibility_range_dither) / 4096.0;
    if presence <= 0.0 || (!(tree && card > 1.5 && card < 2.5) && lod_noise(in.position.xy) >= presence) {
        discard;
    }
#endif
    if tree {
        // (a card tree's vertex colour is its shade, in .r)
        in.color = vec4<f32>(vec3<f32>(in.color.r), in.color.a);
    }

    // color_vertex: the vertex colour times the instance's colour (the tag's low three bytes, 0..1.5) times the gain
    let tag = mesh[in.instance_index].tag;
    let ac = vec3<f32>(f32(tag & 0xffu), f32((tag >> 8u) & 0xffu), f32((tag >> 16u) & 0xffu)) * (1.5 / 255.0);
    var tint = ac * gain;
    if params.p0.w > 0.5 {
        // grass: the ground's own grass colour (from step 9 the colour it has at this very place), and each tuft a
        // little lighter or darker by its seed
        var ground_c = params.p1.rgb;
        if params.p1.w > 0.5 {
            // (the vertex stage has already put it into the vertex colour)
            ground_c = vec3<f32>(1.0);
        }
        tint = ground_c * ac * gain * (0.78 + 0.44 * fract(f32(tag >> 24u) / 255.0 * 13.7));
    }
    in.color = vec4<f32>(in.color.rgb * tint, 1.0);

    // both faces light by the bent normals: the normal is not turned over for a back face
    var pbr_input = pbr_input_from_standard_material(in, true);
    var col = pbr_input.material.base_color.rgb;
    if card > 0.5 {
        // the leaf-to-leaf shade
        col *= lt.rgb * 1.35;
    }
    if tree && card > 2.5 {
        // the far level brought to the mid level's brightness where they hand over (app-flora3, the `levels`
        // camera: a far crown came out 0.75 of the mid level's in linear light: fuller, without the gaps that show
        // the lit ground through the mid level's cards, and darker in its lower half)
        col *= FAR_GAIN;
    }
    if tree && card < 0.5 {
        // the bark: the tile's photograph under the instance's tint, in the bark's own colour (not the leaves')
        col = in.color.rgb * bark_at(leaf_uv, duv_x, duv_y, slot) * params.p1.rgb;
    }
    if tree && card > 1.5 {
        // the card's own normals (the atlas's right half: x, y in the tile's frame, z towards the eye), in the frame
        // the card faces: the eye's for a turning card, its own for a far one (turned to the eye: both faces show)
        let nt = atlas_grad(leaf_uv + vec2<f32>(0.5, 0.0), duv_x, duv_y, slot);
        let nx = nt.r * 2.0 - 1.0;
        let ny = nt.g * 2.0 - 1.0;
        let nz = sqrt(max(0.0, 1.0 - nx * nx - ny * ny));
        let te = normalize(view.world_position - in.world_position.xyz);
        var fr = normalize(cross(view.world_from_view[1].xyz, te));
        var fu = cross(te, fr);
        var fn_ = te;
        if card > 2.5 {
            // the upright far card: turned about the upright to the eye
            fn_ = normalize(vec3<f32>(te.x, 0.0, te.z) + vec3<f32>(1e-5, 0.0, 0.0));
            fr = vec3<f32>(fn_.z, 0.0, -fn_.x);
            fu = vec3<f32>(0.0, 1.0, 0.0);
        }
        if card > 3.5 {
            // the flat far card: the tree's own frame from above (its tile was drawn with x right, -z up)
            let wfl = mesh_functions::get_world_from_local(in.instance_index);
            let nf = normalize(in.world_normal);
            fr = normalize(wfl[0].xyz);
            fu = cross(nf, fr);
            fn_ = select(-nf, nf, dot(nf, te) >= 0.0);
        }
        let leaf_n = normalize(fr * nx + fu * ny + fn_ * nz);
        // a turning card: half its leaves' own, half the crown's round
        pbr_input.N = select(leaf_n, normalize(normalize(in.world_normal) + leaf_n), card < 2.5);
        if card > 2.5 {
            // a far card the same (app-flora3: with its leaves' normals alone a far crown came out darker and flatter
            // than the mid level it takes over from, its sunlit top lost; measured with the `levels` camera): the
            // crown's round normal from the fragment's place in its tile (tiles 12 .. 14 of the atlas's bottom row;
            // the crown a little above the middle of a side view, in the middle of the view from above)
            let col_t = floor(leaf_uv.x / 0.125);
            let tu = (leaf_uv.x - (col_t + 0.5) * 0.125) / 0.0625;
            let tv = (3.5 * 0.25 - leaf_uv.y) / 0.125;
            var q = vec2<f32>(tu, tv - 0.2) / 0.8;
            if card > 3.5 {
                q = vec2<f32>(tu, tv) / 0.9;
            }
            q = q / max(1.0, length(q));
            let round_n = normalize(fr * q.x + fu * q.y + fn_ * sqrt(max(0.0, 1.0 - dot(q, q))));
            pbr_input.N = normalize(round_n + leaf_n);
        }
    }
    let wp = in.world_position.xyz;
    if leaf > 0.5 {
        // leaf mottling: clusters of lit and shaded foliage, fixed in the world
        let q = wp * 1.9;
        let mm = sin(q.x + sin(q.y * 1.3 + q.z * 0.7) * 1.7) * sin(q.z * 1.1 + sin(q.x * 0.9 - q.y) * 1.5) * 0.5 + 0.5;
        col *= mix(0.8 + 0.4 * mm, 0.9 + 0.2 * mm, min(card, 1.0));
    }
    pbr_input.material.base_color = vec4<f32>(col, 1.0);

    pbr_input.diffuse_occlusion = saturate(pbr_input.diffuse_occlusion / AO_CEILING);
    pbr_input.specular_occlusion = saturate(pbr_input.specular_occlusion / AO_CEILING);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);

    if leaf > 0.5 && lights.n_directional_lights > 0u {
        // light through the leaves: the sun behind the canopy, a little wrap on the shaded side, and the cards' thin
        // leaves glowing yellow-green against the sun. The JS adds `diffuse * sun colour * k` to three's output; the
        // same share of the sun's light here is the diffuse colour over pi times the sun's illuminance, exposed.
        let sun = lights.directional_lights[0].direction_to_light;
        let sun_col = lights.directional_lights[0].color.rgb;
        let v = normalize(wp - view.world_position);
        let sv = max(dot(v, sun), 0.0);
        let back = pow(sv, 5.0);
        let wrap = max(0.0, -dot(normalize(in.world_normal), sun)) * 0.12;
        // (a card tree's cards are kinds 2 and 3 of card: as much a card as the JS's)
        let ck = min(card, 1.0);
        let cb = ck * (pow(sv, 3.0) * 0.55 + pow(sv, 12.0) * 0.5);
        let through = col * sun_col * (back * 0.45 * (1.0 - ck) + wrap + cb * vec3<f32>(1.05, 1.2, 0.55));
        out.color = vec4<f32>(out.color.rgb + through * (view.exposure / PI), out.color.a);
    }

    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
