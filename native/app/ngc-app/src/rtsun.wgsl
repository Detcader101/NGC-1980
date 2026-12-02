// The sun's shadow by rays, as a material receives it (rt.rs; findings/native-app-gfx.md "Ray-traced sun shadows").
//
// The engine works the sun's shadow out inside `apply_pbr_lighting` (the cascades, then contact shadows) and gives a
// material no way in: naga_oil overrides only `virtual` functions and bevy_pbr 0.19.1 declares none. So a material
// that takes the rays' result does this round the engine's call:
//   1. `rt_begin` reads the rays' texel, and where it counts (this frame's, within the rays' range) fetches the
//      cascade itself, takes `min(cascade, ray)` (a shadow only the cascade knows, from a tree or a hill left out of
//      the ray scene, stays; a shadow the cascade misses, at a contact or from a thin caster, appears), and clears
//      the shadow-receiver flag so that the engine lights the pixel with the sun unshadowed;
//   2. the engine's `apply_pbr_lighting` as before;
//   3. `rt_end` takes `(1 - visibility)` of the sun's own direct term off the result. The term is the engine's own
//      (`lighting::directional_light` on the inputs `apply_pbr_lighting` builds, without clearcoat, anisotropy or
//      transmission: none of this program's materials has them), so a fully lit pixel comes out bit for bit as it
//      would have, and a shadowed one loses exactly the sun.
// The same mechanism carries any other darkening of the sun alone (the relief's own shadow: relief in unit.wgsl).

#define_import_path ngc1980::rtsun

#import bevy_pbr::{
    pbr_types::PbrInput,
    pbr_functions::{calculate_diffuse_color, calculate_F0_dielectric},
    lighting,
    mesh_view_bindings as view_bindings,
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    shadows,
    ssao_utils::ssao_multibounce,
}
#ifdef CONTACT_SHADOWS
#ifdef DEPTH_PREPASS
#import bevy_pbr::pbr_functions::calculate_contact_shadow
#import bevy_pbr::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_CONTACT_SHADOWS_ENABLED_BIT
#endif
#endif

// the rays' reach from the eye (m): rt.rs `RANGE`; the cascades take over across the last quarter
const RT_RANGE: f32 = 150.0;

// the occlusion rays' reach from the eye (m): rt.rs `AO_REACH`
const RT_AO_RANGE: f32 = 40.0;

// The rays' texel is this frame's: the rays' pass stamps every texel with the frame's number (alpha: frame % 255
// + 1, over 255), and a texel of another frame (the pass did not run, the texture is new) is not taken.
fn rt_valid(mask: vec4<f32>) -> bool {
    let stamp = f32(view_bindings::globals.frame_count % 255u + 1u) / 255.0;
    return abs(mask.a - stamp) < 0.5 / 255.0;
}

// How much the rays' shadow counts at this pixel: 0 = not at all (another frame's texel, out of range), 1 = fully.
fn rt_weight(mask: vec4<f32>, world_position: vec3<f32>) -> f32 {
    if !rt_valid(mask) {
        return 0.0;
    }
    let d = distance(view_bindings::view.world_position, world_position);
    return 1.0 - smoothstep(RT_RANGE * 0.73, RT_RANGE, d);
}

// Step 1. `ray` is the rays' visibility (1 lit), `w` its weight, `extra` any other factor on the sun alone (1 none).
// Returns the sun's visibility to hand to `rt_end`, or -1 when nothing changes (the engine's own shadow stands).
fn rt_begin(pbr: ptr<function, PbrInput>, ray: f32, w: f32, extra: f32) -> f32 {
    if (w <= 0.0 && extra >= 1.0) || view_bindings::lights.n_directional_lights == 0u {
        return -1.0;
    }
    var cascade = 1.0;
    let receiver = ((*pbr).flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;
    if receiver && (view_bindings::lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        let wp = (*pbr).world_position;
        let view_z = dot(vec4<f32>(
            view_bindings::view.view_from_world[0].z,
            view_bindings::view.view_from_world[1].z,
            view_bindings::view.view_from_world[2].z,
            view_bindings::view.view_from_world[3].z
        ), wp);
        cascade = shadows::fetch_directional_shadow(0u, wp, (*pbr).world_normal, view_z, (*pbr).frag_coord.xy);
#ifdef CONTACT_SHADOWS
#ifdef DEPTH_PREPASS
        // the engine's screen-space contact shadows stay with the cascade: they are what darkens the ground at the
        // foot of a grass tuft, a bush or a tree, none of which is in the rays' scene
        let steps = view_bindings::contact_shadows_settings.linear_steps;
        if steps > 0u && cascade > 0.0
            && (view_bindings::lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_CONTACT_SHADOWS_ENABLED_BIT) != 0u {
            let l = view_bindings::lights.directional_lights[0].direction_to_light;
            cascade *= calculate_contact_shadow(wp.xyz, (*pbr).frag_coord.xy, l, steps);
        }
#endif
#endif
    }
    var vis = cascade;
    if receiver {
        vis = mix(cascade, min(cascade, ray), w);
    }
    // the engine now lights this pixel with the sun unshadowed (and skips its contact shadows: the rays have them)
    (*pbr).flags = (*pbr).flags & ~MESH_FLAGS_SHADOW_RECEIVER_BIT;
    return clamp(vis * extra, 0.0, 1.0);
}

// The sun's direct light on this surface, unshadowed, as `apply_pbr_lighting` computes it (pbr_functions.wgsl).
fn sun_direct(pbr: PbrInput) -> vec3<f32> {
    let base = pbr.material.base_color;
    let metallic = pbr.material.metallic;
    let perceptual_roughness = pbr.material.perceptual_roughness;
    let NdotV = max(dot(pbr.N, pbr.V), 0.0001);
    var li: lighting::LightingInput;
    li.layers[lighting::LAYER_BASE].NdotV = NdotV;
    li.layers[lighting::LAYER_BASE].N = pbr.N;
    li.layers[lighting::LAYER_BASE].R = reflect(-pbr.V, pbr.N);
    li.layers[lighting::LAYER_BASE].perceptual_roughness = perceptual_roughness;
    li.layers[lighting::LAYER_BASE].roughness = lighting::perceptualRoughnessToRoughness(perceptual_roughness);
    li.P = pbr.world_position.xyz;
    li.V = pbr.V;
    li.diffuse_color = calculate_diffuse_color(
        base.rgb,
        metallic,
        pbr.material.specular_transmission,
        pbr.material.diffuse_transmission
    );
    li.metallic = metallic;
    li.F0_dielectric = calculate_F0_dielectric(pbr.material.reflectance);
    li.F0_metallic = base.rgb;
    li.F_ab = lighting::F_AB(perceptual_roughness, NdotV);
    return lighting::directional_light(0u, &li, true);
}

// The occlusion by rays (`--rt ao`): what the short rays found round the surface (mask.g, 1 = open; mask.b = 1
// where they were traced) is taken where it is deeper than the screen-space term already in `pbr` (the screen
// misses what is off it or behind a nearer surface; the rays miss the ground, which is not in their scene), with the
// engine's own multi-bounce colour and a share of it on the specular.
fn rt_ao(pbr: ptr<function, PbrInput>, mask: vec4<f32>) {
    if !rt_valid(mask) || mask.b < 0.5 {
        return;
    }
    let d = distance(view_bindings::view.world_position, (*pbr).world_position.xyz);
    let ao = mix(1.0, mask.g, 1.0 - smoothstep(RT_AO_RANGE * 0.75, RT_AO_RANGE, d));
    (*pbr).diffuse_occlusion = min((*pbr).diffuse_occlusion, ssao_multibounce(ao, (*pbr).material.base_color.rgb));
    (*pbr).specular_occlusion = min((*pbr).specular_occlusion, mix(1.0, ao, 0.6));
}

// Step 3: the lit colour (as `apply_pbr_lighting` returned it) with `(1 - vis)` of the sun taken off.
// (`--rt show`: the pass marks every texel with b = 0.6, and the rays' own shadow is tinted red)
fn rt_end(color: vec4<f32>, pbr: PbrInput, vis: f32, mask: vec4<f32>) -> vec4<f32> {
    if vis < 0.0 {
        return color;
    }
    let sun = sun_direct(pbr) * view_bindings::view.exposure;
    var c = max(color.rgb - sun * (1.0 - vis), vec3<f32>(0.0));
    if rt_valid(mask) && abs(mask.b - 0.6) < 0.05 && mask.r < 0.5 {
        c = mix(c, vec3<f32>(0.8, 0.0, 0.0), 0.6);
    }
    return vec4<f32>(c, color.a);
}
