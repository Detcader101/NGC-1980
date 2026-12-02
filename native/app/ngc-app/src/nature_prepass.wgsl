// Trees in the depth, normal, motion and shadow passes (native/app/ngc-app/src/nature.rs): the engine's standard
// prepass fragment stage (bevy_pbr 0.19.1 render/pbr_prepass.wgsl, without its normal map and meshlet branches,
// which trees do not use) with the leaf cards cut out exactly as nature.wgsl cuts them, so that the depth the
// picture is drawn against has the same holes. (renderkit/nature.js `depthMaterial` cuts at half the atlas alpha;
// one rule for both passes is what the engine's depth-equal drawing needs.)

#import bevy_pbr::{
    pbr_prepass_functions,
    pbr_bindings,
    pbr_types,
    pbr_functions,
    prepass_io,
    mesh_bindings::mesh,
    mesh_functions,
    mesh_view_bindings::{view, visibility_ranges, VISIBILITY_RANGE_UNIFORM_BUFFER_SIZE},
    view_transformations::position_world_to_clip,
}
#import bevy_render::globals::Globals

// the clock, where these passes' view bind group has it
@group(0) @binding(1) var<uniform> globals: Globals;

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

// The wind's offset of one vertex of one tree at time `t`: the tree's place and size from its matrix, its seed
// from the top byte of its tag, aSway and aLeaf from the second UV set.
fn tree_wind(world_from_local: mat4x4<f32>, tag: u32, position: vec3<f32>, sway_leaf: vec2<f32>, t: f32, shrink: f32) -> vec2<f32> {
    let size = length(world_from_local[0].xyz) * shrink;
    let root = world_from_local[3].xyz;
    let seed = f32(tag >> 24u) / 255.0;
    let ph = root.x * 0.131 + root.z * 0.173 + seed * 6.283;
    return nat_wind(position, sway_leaf.x * size, ph, sway_leaf.y, t, gust(root.xz, t));
}


// The share of a grass tuft's height kept in the depth prepass (see `vertex`).
const GRASS_DEPTH_H: f32 = 0.0;

// renderkit/nature.js patchVertex, the clutter's shrink into the ground (natureshader::clutter_shrink): each
// instance at its own distance by its rank (the rarer survive farther), within the clutter's radius `r`.
fn clutter_shrink(root: vec3<f32>, seed: f32, r: f32, eye: vec3<f32>) -> f32 {
    let rk = fract(seed * 7.31);
    let ri = r * (0.38 + 0.62 * (1.0 - rk));
    return 1.0 - smoothstep(ri * 0.72, ri, distance(root, eye));
}

// ---- the levels' hand-over: as nature.wgsl (KEEP IN STEP: `lod_presence`, `card_grow`, `lod_noise`).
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

fn card_grow(presence: f32, pivot: vec3<f32>) -> f32 {
    let h = fract(sin(dot(pivot, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453);
    let g = clamp((presence - 0.6 * h) / 0.4, 0.0, 1.0);
    return g * g * (3.0 - 2.0 * g);
}

fn lod_noise(frag: vec2<f32>) -> f32 {
    let p = frag + 5.588238 * f32(globals.frame_count % 64u);
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// ---- the card trees: as nature.wgsl (KEEP IN STEP: `toward_eye`, `card_corner`, `far_card_fade`, `cut_threshold`).
fn toward_eye(p: vec3<f32>) -> vec3<f32> {
    if view.clip_from_view[3][3] == 1.0 {
        return normalize(view.world_from_view[2].xyz);
    }
    return normalize(view.world_position - p);
}

fn card_corner(world_from_local: mat4x4<f32>, position: vec3<f32>, off: vec2<f32>, grow: f32) -> vec3<f32> {
    let pivot = (world_from_local * vec4<f32>(position - vec3<f32>(off, 0.0), 1.0)).xyz;
    let t = toward_eye(pivot);
    let r = normalize(cross(view.world_from_view[1].xyz, t));
    let u = cross(t, r);
    return pivot + (r * off.x + u * off.y) * (length(world_from_local[0].xyz) * grow);
}

fn far_corner(world_from_local: mat4x4<f32>, position: vec3<f32>, off: vec2<f32>) -> vec3<f32> {
    let centre = (world_from_local * vec4<f32>(position - vec3<f32>(off, 0.0), 1.0)).xyz;
    let t = toward_eye(centre);
    var r = vec3<f32>(1.0, 0.0, 0.0);
    if length(t.xz) > 1e-4 {
        r = normalize(vec3<f32>(t.z, 0.0, -t.x));
    }
    return centre + (r * off.x + vec3<f32>(0.0, off.y, 0.0)) * length(world_from_local[0].xyz);
}

fn far_card_fade(card: f32, wp: vec3<f32>) -> f32 {
    let t = toward_eye(wp);
    if card > 3.5 {
        return abs(t.y);
    }
    return length(t.xz);
}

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

// The vertex stage: the engine's own (bevy_pbr 0.19.1 prepass/prepass.wgsl, without skinning and morphing) with the
// wind added, now and a frame ago (the motion vectors the temporal anti-aliasing reads must know the leaves moved).
@vertex
fn vertex(vertex: prepass_io::Vertex) -> prepass_io::VertexOutput {
    var out: prepass_io::VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let tag = mesh[vertex.instance_index].tag;
    var wp = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    // a card tree's turning card (nature.wgsl)
    var sway_at = vertex.position;
#ifdef VISIBILITY_RANGE_DITHER
    let presence = lod_presence(vertex.instance_index, world_from_local[3].xyz);
#else
    let presence = 1.0;
#endif
    var grow = 1.0;
#ifdef VERTEX_COLORS
    if vertex.color.a > 1.5 && vertex.color.a < 2.5 {
        grow = card_grow(presence, vertex.position - vec3<f32>(vertex.color.gb, 0.0));
        wp = vec4<f32>(card_corner(world_from_local, vertex.position, vertex.color.gb, grow), 1.0);
        sway_at = vertex.position - vec3<f32>(vertex.color.gb, 0.0);
    }
    if vertex.color.a > 2.5 && vertex.color.a < 3.5 {
        wp = vec4<f32>(far_corner(world_from_local, vertex.position, vertex.color.gb), 1.0);
        sway_at = vertex.position - vec3<f32>(vertex.color.gb, 0.0);
    }
#endif
#ifdef BINDLESS
    let vslot = mesh[vertex.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let vp0 = nature_array[nature_indices[vslot].params].p0;
#else   // BINDLESS
    let vp0 = nature_data.p0;
#endif  // BINDLESS
    // the clutter shrinks into the ground about its root, measured from the camera's place (in a shadow pass the
    // view is the sun's; its LOD origin is the camera's place: nature.wgsl `clutter_eye`)
    var shrink = 1.0;
    let root = world_from_local[3].xyz;
    if vp0.y > 0.5 {
        shrink = clutter_shrink(root, f32(tag >> 24u) / 255.0, vp0.z, view.lod_view_world_position);
        wp = vec4<f32>(root + (wp.xyz - root) * shrink, wp.w);
    }
    // grass (p0.w 1): laid flat at its root in the depth prepass (app-flora3). The ground's contact shadows march the
    // prepass's depth towards the sun, and a tuft of cards stood in it as a solid wedge: from 13 m up each tuft threw
    // a dark wedge on the ground (findings, second pass). The picture still draws the tufts standing: it tests
    // greater-or-equal against this depth, and a tuft is nearer than the ground under it. (Grass casts no shadow-map
    // shadow, so this pass is only the camera's.)
    let grass_flat = vp0.w > 0.5;
    if grass_flat {
        wp = vec4<f32>(wp.x, root.y + (wp.y - root.y) * GRASS_DEPTH_H, wp.z, wp.w);
    }
#ifdef VERTEX_UVS_B
    let wd = tree_wind(world_from_local, tag, sway_at, vertex.uv_b, globals.time, shrink);
    wp = vec4<f32>(wp.x + wd.x, wp.y, wp.z + wd.y, wp.w);
#endif
    out.world_position = wp;
    out.position = position_world_to_clip(wp.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
#endif
#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif
#ifdef VERTEX_UVS_B
    out.uv_b = vertex.uv_b;
#endif
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
#endif
#endif
#ifdef VERTEX_COLORS
    out.color = vertex.color;
    if vertex.color.a > 2.5 {
        out.color.g = far_card_fade(vertex.color.a, wp.xyz);
    }
#endif
#ifdef MOTION_VECTOR_PREPASS
    let prev_model = mesh_functions::get_previous_world_from_local(vertex.instance_index);
    var pp = mesh_functions::mesh_position_local_to_world(prev_model, vec4<f32>(vertex.position, 1.0));
    pp = vec4<f32>(root + (pp.xyz - root) * shrink, pp.w);
#ifdef VERTEX_COLORS
    if vertex.color.a > 1.5 && vertex.color.a < 2.5 {
        // (turned to this frame's eye: the turn itself is not a motion the anti-aliasing needs)
        pp = vec4<f32>(card_corner(prev_model, vertex.position, vertex.color.gb, grow), 1.0);
    }
#endif
#ifdef VERTEX_UVS_B
    let pd = tree_wind(prev_model, tag, sway_at, vertex.uv_b, globals.time - globals.delta_time, shrink);
    pp = vec4<f32>(pp.x + pd.x, pp.y, pp.z + pd.y, pp.w);
#endif
    if grass_flat {
        pp = vec4<f32>(pp.x, root.y + (pp.y - root.y) * GRASS_DEPTH_H, pp.z, pp.w);
    }
    out.previous_world_position = pp;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    // (the presence, in 4096ths: nature.wgsl)
    out.visibility_range_dither = i32(round(presence * 4096.0));
#endif
    return out;
}

// nature.wgsl's parameters (x of p0 the gain; y 1 for the clutter; z the clutter's radius)
struct NatureParams {
    p0: vec4<f32>,
    p1: vec4<f32>,
}

#ifdef BINDLESS
#import bevy_pbr::pbr_bindings::material_indices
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

// The cards' cut-out and the back faces of trunks and hulls, as nature.wgsl.
fn cut(in: prepass_io::VertexOutput, is_front: bool) {
#ifdef VERTEX_COLORS
#ifdef VERTEX_UVS_A
    let card = in.color.a;
#ifdef BINDLESS
    let uv = far_uv(in.uv, card, mesh[in.instance_index].tag);
    let slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let lt = textureSample(
        bindless_textures_2d[nature_indices[slot].atlas],
        bindless_samplers_filtering[nature_indices[slot].atlas_sampler],
        uv,
    );
#else   // BINDLESS
    let uv = in.uv;
    let lt = textureSample(leaf_atlas, leaf_sampler, uv);
#endif  // BINDLESS
    // (the atlas's size, as nature.wgsl `atlas_size`)
#ifdef BINDLESS
    let size = vec2<f32>(textureDimensions(bindless_textures_2d[nature_indices[slot].atlas]));
#else   // BINDLESS
    let size = vec2<f32>(textureDimensions(leaf_atlas));
#endif  // BINDLESS
    let ts = fwidth(uv) * size;
    var held = min(1.0, lt.a * (1.0 + 0.3 * max(0.0, log2(max(ts.x, ts.y)))));
    // (a card tree's mips keep their coverage themselves: nature.wgsl)
#ifdef BINDLESS
    let tree = nature_array[nature_indices[slot].params].p1.w > 2.5;
#else   // BINDLESS
    let tree = nature_data.p1.w > 2.5;
#endif  // BINDLESS
    if tree {
        held = lt.a;
    }
    let aw = max(fwidth(held), 0.03);
    let la = clamp((held - cut_threshold(card, in.color.g)) / aw + 0.5, 0.0, 1.0);
    if card < 0.5 && !is_front {
        discard;
    }
    if card > 0.5 && la < 0.3 {
        discard;
    }
#ifdef VISIBILITY_RANGE_DITHER
    // the levels' hand-over, as nature.wgsl: the same pixels on the same frame
    let presence = f32(in.visibility_range_dither) / 4096.0;
    if presence <= 0.0 || (!(tree && card > 1.5 && card < 2.5) && lod_noise(in.position.xy) >= presence) {
        discard;
    }
#endif
#endif
#endif
}

#ifdef PREPASS_FRAGMENT
@fragment
fn fragment(
    in: prepass_io::VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> prepass_io::FragmentOutput {

    cut(in, is_front);

    var out: prepass_io::FragmentOutput;

#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif // UNCLIPPED_DEPTH_ORTHO_EMULATION

#ifdef NORMAL_PREPASS
    // both faces of a card light by the bent normal: it is not turned over for a back face
    out.normal = vec4(normalize(in.world_normal) * 0.5 + vec3(0.5), 1.0);
#endif // NORMAL_PREPASS

#ifdef MOTION_VECTOR_PREPASS
    out.motion_vector = pbr_prepass_functions::calculate_motion_vector(in.world_position, in.previous_world_position);
#endif

    return out;
}
#else
@fragment
fn fragment(in: prepass_io::VertexOutput, @builtin(front_facing) is_front: bool) {
    // a shadow's depth: both faces cast
    cut(in, true);
}
#endif // PREPASS_FRAGMENT
