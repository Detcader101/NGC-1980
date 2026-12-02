// The people's surface (people.rs): a PORT of game/js/units/infantry/figgeo.js `figMaterial`, the material patch
// `lp-person-v2`, as an extension of the engine's standard material.
//
// What the patch does, all of it here:
// - utility camouflage (ERDL leaf, four colours; OG-107 plain) and the Mitchell helmet cover computed per PIXEL from
//   the bind-pose position (`lpCamo`: warped noise, edges antialiased by their screen derivatives), a per-person
//   pattern offset (`lpSeed`);
// - the person's skin tone as a uniform (`lpSkin`, relative to the modelled 0xc79a77; the gloves of the Huey's
//   crew are "skin" in another tone) with a faint blotchy variation, and on skin the hair (cropped scalp, brows,
//   stubble) as short dark strands that fade out where they get smaller than a pixel;
// - roughness and metalness per vertex (`aRM`: cloth, skin, leather, steel, rubber in one draw);
// - a bump: creases and a fine twill on cloth, pores on skin (heights in metres along the bind-pose surface);
// - skin takes WRAPPED diffuse light, wider in red than in blue (light scattered under the skin softens and warms the
//   terminator). Departure in mechanism: the JS replaces the Lambert term inside three's light loop; the engine's
//   loop cannot be patched from here, so the difference between the wrapped and the plain term is added for the
//   sun (the scene's one directional light) after the engine's lighting, with the sun's shadow, its colour through
//   the atmosphere and the exposure as the engine applies them. Lamps and the sky light skin as they light cloth.
//
// The channels come from the vertex stage (person_io.wgsl). Two vertex stages feed this fragment stage: this file's
// own (a figure skinned on the soldier's bones, morphed (the eyelids) or baked) and crew.wgsl's (the deck crew).
//
// Departures from the JS, each because of the shading language: a pattern whose edges need screen derivatives
// (the camouflage, the cover, the hair) is computed for every pixel and then applied where the channel says, where
// the JS computes it only there (a derivative may not sit in a branch on a per-pixel value); the bump's derivatives
// are taken in world space (the JS: view space; the same normal). The roughness floor is three's (0.0525); three's
// `geometryRoughness` (its specular antialiasing) is not added.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
    mesh_view_types,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_bindings::mesh,
    mesh_functions,
    skinning,
    morph::{morph_position, morph_normal, morph_tangent},
    view_transformations::position_world_to_clip,
    shadows,
    lighting,
    atmosphere::functions::{calculate_visible_sun_ratio, clamp_to_surface},
}
#import ngc1980::person::{PersonVertexOutput, channels}

#ifdef VISIBILITY_RANGE_DITHER
#import bevy_pbr::pbr_functions::visibility_range_dither;
#endif

struct PersonParams {
    // lpCam: the uniform's four colours (linear); lpMit: the Mitchell cover's
    cam: array<vec4<f32>, 4>,
    mit: array<vec4<f32>, 4>,
    // xyz: lpSeed; w: lpPlain (1 = OG-107, no pattern)
    seed: vec4<f32>,
    // rgb: lpSkin; w: an interior's share of the screen-space occlusion given back (look.rs INTERIOR; 0 = none)
    skin: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> person: PersonParams;

// ---- the vertex stage: the engine's own (bevy_pbr 0.19.1 render/mesh.wgsl: morph, skin) with the person's channels

#ifdef MORPH_TARGETS
// (the instance index is passed apart, as the engine does: a wgpu dx12 bug, naga issue 2416)
fn morph_vertex(vertex_in: Vertex, instance_index: u32) -> Vertex {
    var vertex = vertex_in;
    let first_vertex = mesh[instance_index].first_vertex_index;
    let vertex_index = vertex.index - first_vertex;
    let weight_count = bevy_pbr::morph::layer_count(instance_index);
    for (var i: u32 = 0u; i < weight_count; i++) {
        let weight = bevy_pbr::morph::weight_at(i, instance_index);
        if weight == 0.0 {
            continue;
        }
        vertex.position += weight * morph_position(vertex_index, i, instance_index);
#ifdef VERTEX_NORMALS
        vertex.normal += weight * morph_normal(vertex_index, i, instance_index);
#endif
    }
    return vertex;
}
#endif

@vertex
fn vertex(vertex_no_morph: Vertex) -> PersonVertexOutput {
    var out: PersonVertexOutput;
#ifdef MORPH_TARGETS
    var vertex = morph_vertex(vertex_no_morph, vertex_no_morph.instance_index);
#else
    var vertex = vertex_no_morph;
#endif
    let mesh_world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);
#ifdef SKINNED
    var world_from_local =
        skinning::skin_model(vertex.joint_indices, vertex.joint_weights, vertex_no_morph.instance_index);
#else
    var world_from_local = mesh_world_from_local;
#endif
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
#ifdef VERTEX_NORMALS
#ifdef SKINNED
    out.world_normal = skinning::skin_normals(world_from_local, vertex.normal);
#else
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_no_morph.instance_index);
#endif
#endif
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.color = vec4<f32>(1.0);
#ifdef VERTEX_COLORS
    out.color = vertex.color;
#endif
    out.fig = vec4<f32>(0.0);
    out.rm = vec2<f32>(0.9, 0.0);
#ifdef VERTEX_TANGENTS
    let ch = channels(vertex_no_morph.tangent);
    out.fig = ch.fig;
    out.rm = ch.rm;
#endif
    // figgeo.js: vCP = position (the attribute: before the morph and the skin)
    out.cp = vertex_no_morph.position;
    out.instance_index = vertex_no_morph.instance_index;
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither =
        mesh_functions::get_visibility_range_dither_level(vertex_no_morph.instance_index, mesh_world_from_local[3]);
#endif
    return out;
}

// ---- figgeo.js GLSL_NOISE

fn lp_hash(p0: vec3<f32>) -> f32 {
    var p = fract(p0 * 0.3183099 + vec3<f32>(0.1, 0.17, 0.13));
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

fn lp_noise(x: vec3<f32>) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(lp_hash(i), lp_hash(i + vec3<f32>(1.0, 0.0, 0.0)), f.x),
            mix(lp_hash(i + vec3<f32>(0.0, 1.0, 0.0)), lp_hash(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y),
        mix(mix(lp_hash(i + vec3<f32>(0.0, 0.0, 1.0)), lp_hash(i + vec3<f32>(1.0, 0.0, 1.0)), f.x),
            mix(lp_hash(i + vec3<f32>(0.0, 1.0, 1.0)), lp_hash(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y),
        f.z);
}

fn lp_fbm(p: vec3<f32>) -> f32 {
    return 0.62 * lp_noise(p) + 0.28 * lp_noise(p * 2.13 + 7.1) + 0.1 * lp_noise(p * 4.37 + 3.3);
}

// a four-colour camouflage: base c1; c0 where n is low; c2 where n is high; c3 (black / dark) where m is high
fn lp_camo(p: vec3<f32>, c0: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, t0: f32, t2: f32, t3: f32) -> vec3<f32> {
    let w = p + 0.55 * vec3<f32>(lp_noise(p * 0.6 + 3.1), lp_noise(p * 0.6 + 7.7), lp_noise(p * 0.6 + 1.3));
    let n = lp_fbm(w);
    let m = lp_fbm(w * 1.35 + vec3<f32>(40.0, 9.0, 3.0));
    let an = max(fwidth(n), 1e-4) * 0.8;
    let am = max(fwidth(m), 1e-4) * 0.8;
    var c = mix(c0, c1, smoothstep(t0 - an, t0 + an, n));
    c = mix(c, c2, smoothstep(t2 - an, t2 + an, n));
    return mix(c, c3, smoothstep(t3 - am, t3 + am, m));
}

// three's perturbNormalArb as figgeo.js has it (`lpPerturb`); sx, sy: the surface position's screen derivatives.
// (The screen's y runs down here and up in WebGL: turning y over changes the sign of sy, of r1, of det and of
// dHdxy.y together, and the result not at all.)
fn lp_perturb(sx: vec3<f32>, sy: vec3<f32>, n: vec3<f32>, dhdxy: vec2<f32>, face_dir: f32) -> vec3<f32> {
    let r1 = cross(sy, n);
    let r2 = cross(n, sx);
    let det = dot(sx, r1) * face_dir;
    let g = sign(det) * (dhdxy.x * r1 + dhdxy.y * r2);
    return normalize(abs(det) * n - g);
}

// Occlusion shallower than this is taken as none (unit.wgsl AO_CEILING says why). KEEP IN STEP with unit.wgsl.
const AO_CEILING: f32 = 0.88;
const PI: f32 = 3.141592653589793;

@fragment
fn fragment(pin: PersonVertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
#ifdef VISIBILITY_RANGE_DITHER
    visibility_range_dither(pin.position, pin.visibility_range_dither);
#endif
    // the engine's own fragment input, for its standard material
    var in: VertexOutput;
    in.position = pin.position;
    in.world_position = pin.world_position;
    in.world_normal = pin.world_normal;
#ifdef VERTEX_UVS_A
    in.uv = vec2<f32>(0.0);
#endif
#ifdef VERTEX_UVS_B
    in.uv_b = vec2<f32>(0.0);
#endif
#ifdef VERTEX_TANGENTS
    // (not a tangent: the slot carried the channels; nothing here has a normal map)
    in.world_tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
#endif
#ifdef VERTEX_COLORS
    in.color = pin.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    in.instance_index = pin.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    in.visibility_range_dither = pin.visibility_range_dither;
#endif

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
    pbr_input.diffuse_occlusion = saturate(pbr_input.diffuse_occlusion / AO_CEILING);
    pbr_input.specular_occlusion = saturate(pbr_input.specular_occlusion / AO_CEILING);
    if person.skin.w > 0.0 {
        pbr_input.diffuse_occlusion = mix(pbr_input.diffuse_occlusion, vec3<f32>(1.0), person.skin.w);
        pbr_input.specular_occlusion = mix(pbr_input.specular_occlusion, 1.0, person.skin.w);
    }

    let fig = pin.fig;
    let cp = pin.cp;
    let seed = person.seed.xyz;
    var dc = pbr_input.material.base_color.rgb;

    // ---- color_fragment
    // utility camouflage: ERDL leaf blotches ~8-14 cm, a little elongated across the body
    var cam: vec3<f32>;
    if person.seed.w > 0.5 {
        cam = mix(person.cam[0].rgb, person.cam[2].rgb, 0.35 * lp_fbm(cp * 14.0 + seed));
    } else {
        cam = lp_camo(cp * vec3<f32>(8.5, 6.5, 8.5) + seed, person.cam[0].rgb, person.cam[1].rgb, person.cam[2].rgb,
            person.cam[3].rgb, 0.4, 0.6, 0.66);
    }
    if fig.x > 0.01 {
        dc = mix(dc, cam, clamp(fig.x, 0.0, 1.0));
    }
    // the Mitchell cover: smaller leaves
    let mit = lp_camo(cp * 17.0 + seed * 0.7, person.mit[0].rgb, person.mit[1].rgb, person.mit[2].rgb, person.mit[3].rgb,
        0.38, 0.58, 0.68);
    if fig.y > 0.01 {
        dc = mix(dc, mit, clamp(fig.y, 0.0, 1.0));
    }
    // skin: the person's tone, a faint blotchy variation (freckles, redness)
    let skin = clamp(fig.z, 0.0, 1.0);
    dc *= mix(vec3<f32>(1.0), person.skin.rgb * (0.94 + 0.12 * lp_noise(cp * 90.0 + seed)), skin);
    // hair on skin: on skin the fold channel is the hair density: short dark strands / follicles per pixel, faded out
    // where they get smaller than a pixel
    let hp = cp * vec3<f32>(2600.0, 900.0, 2600.0);
    let hfw = max(length(fwidth(hp)), 1e-3);
    let vis = 1.0 - smoothstep(0.6, 2.2, hfw);
    let st = smoothstep(0.55, 0.85, lp_noise(hp)) * vis;
    if fig.z > 0.5 && fig.w > 0.02 {
        dc *= 1.0 - fig.w * (0.45 * st - 0.12 * vis + 0.05);
    }
    pbr_input.material.base_color = vec4<f32>(dc, pbr_input.material.base_color.a);

    // ---- roughnessmap_fragment, metalnessmap_fragment: per vertex (skin a little uneven)
    let rough = pin.rm.x * mix(1.0, 0.9 + 0.2 * lp_noise(cp * 160.0), skin);
    pbr_input.material.perceptual_roughness = clamp(rough, 0.0525, 1.0);
    pbr_input.material.metallic = pin.rm.y;

    // ---- normal_fragment_maps: cloth creases and a fine twill, skin pores
    var hc = 0.0;
    if fig.w > 0.01 && fig.z < 0.5 {
        let q = cp * vec3<f32>(28.0, 70.0, 28.0) + seed;
        let cr = abs(lp_noise(q) - 0.5) + 0.5 * abs(lp_noise(q * 2.1 + 5.0) - 0.5);
        hc += fig.w * 0.0016 * cr;
    }
    if fig.z > 0.01 {
        hc += fig.z * (0.00007 * lp_noise(cp * 900.0) + 0.00004 * lp_noise(cp * 2300.0));
    }
    let sx = dpdx(pin.world_position.xyz);
    let sy = dpdy(pin.world_position.xyz);
    let dh = vec2<f32>(dpdx(hc), dpdy(hc));
    if hc > 0.0 {
        pbr_input.N = lp_perturb(sx, sy, pbr_input.N, dh, select(-1.0, 1.0, is_front));
    }

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }

    // ---- skin's wrapped diffuse light from the sun: what the wrap adds to (or takes from) the engine's term
    if skin > 0.0 && view_bindings::lights.n_directional_lights > 0u {
        let light = &view_bindings::lights.directional_lights[0];
        let L = (*light).direction_to_light.xyz;
        let nl = dot(pbr_input.N, L);
        let w = vec3<f32>(0.42, 0.2, 0.13) * skin;
        let wrap = clamp((vec3<f32>(nl) + w) / (1.0 + w), vec3<f32>(0.0), vec3<f32>(1.0)) / (1.0 + 0.5 * w);
        let lambert = clamp(nl, 0.0, 1.0);
        let delta = skin * (wrap - vec3<f32>(lambert));
        var shadow = 1.0;
        if (pbr_input.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
            && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            let view_z = dot(vec4<f32>(
                view_bindings::view.view_from_world[0].z,
                view_bindings::view.view_from_world[1].z,
                view_bindings::view.view_from_world[2].z,
                view_bindings::view.view_from_world[3].z
            ), pbr_input.world_position);
            shadow = shadows::fetch_directional_shadow(0u, pbr_input.world_position, pbr_input.world_normal, view_z,
                pbr_input.frag_coord.xy);
        }
        var sun = (*light).color.rgb;
#ifdef ATMOSPHERE
        // the sun's light through the air, as the engine's directional_light takes it
        let atmosphere = view_bindings::atmosphere;
        let p_as = (atmosphere.world_to_atmosphere * vec4<f32>(pbr_input.world_position.xyz, 1.0)).xyz;
        let p_clamped = clamp_to_surface(atmosphere, p_as);
        let r = length(p_clamped);
        let mu_light = dot(L, normalize(p_clamped));
        sun *= lighting::sample_transmittance_lut(r, mu_light)
            * calculate_visible_sun_ratio(atmosphere, r, mu_light, (*light).sun_disk_angular_size);
#endif
        let diffuse = dc * (1.0 - pbr_input.material.metallic);
        out.color = vec4<f32>(
            out.color.rgb + delta * diffuse / PI * sun * shadow * view_bindings::view.exposure,
            out.color.a,
        );
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
