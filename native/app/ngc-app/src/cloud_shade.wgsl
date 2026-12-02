// The clouds' shadows (clouds.rs): what lies under a cloud is darkened.
//
// The rule is a port of game/js/renderkit/atmosphere.js `rkCloudShade`: the point is carried along the sun to the
// lower part of the slab, and the column's strength there (`rkCov`, the same field the clouds are drawn from)
// takes the light away.
//
// **How it is applied is not the JS's.** There every surface shader calls `rkCloudShade` and scales its sun term.
// Here it is one pass for the whole picture: this material, on the clouds' shell, multiplies what is already
// drawn. It reads the depth the opaque scene left, works the world position of each pixel back out of it, and
// darkens it. So the sun's light and the sky's are taken together (the JS takes only the sun's: a surface already
// in a tree's shadow gets darker here and would not there), and the strength is set lower than the JS's 0.38 to
// come out the same on sunlit ground. It is drawn last, on a small box round the eye: the dust in front of shaded
// ground is darkened with it; the clouds themselves stand over the sky, where nothing was drawn, and are left alone.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, lights, globals},
}
#ifdef DEPTH_PREPASS
#import bevy_pbr::prepass_utils::prepass_depth
#endif

struct CloudParams {
    // coverage, grey, the shadow's strength, unused
    p0: vec4<f32>,
    // the slab's base (m), its thickness (m), the noise's tile (m), unused
    p1: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> cloud: CloudParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var cloud_t: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var cloud_s: sampler;

// atmosphere.js ATMO.wind (m/s): keep in step with cloud.wgsl
const WIND: vec2<f32> = vec2<f32>(5.5, 2.2);

// rkCov: 0..1 column strength (cloud.wgsl's `cov_at`)
fn cov_at(xz: vec2<f32>) -> f32 {
    let n = textureSampleLevel(cloud_t, cloud_s, (xz + WIND * globals.time) / cloud.p1.z, 0.0).r;
    return smoothstep(1.0 - cloud.p0.x, 1.0 - cloud.p0.x + 0.3, n);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
#ifdef DEPTH_PREPASS
    let depth = prepass_depth(in.position, 0u);
    // (the sky: nothing was drawn there)
    if depth <= 0.0 {
        discard;
    }
    // the world position of what the opaque scene drew at this pixel
    let uv = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let w = view.world_from_clip * ndc;
    let wp = w.xyz / w.w;
    // rkCloudShade: carried along the sun to the lower slab
    let sun = normalize(lights.directional_lights[0].direction_to_light);
    let q = wp.xz + sun.xz * (cloud.p1.x + cloud.p1.y * 0.25 - wp.y) / max(sun.y, 0.2);
    let shade = 1.0 - cloud.p0.z * smoothstep(0.05, 0.55, cov_at(q));
    // multiplied into what is there
    return vec4<f32>(vec3<f32>(shade), 1.0);
#else
    discard;
#endif
}
