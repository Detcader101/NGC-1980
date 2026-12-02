// The effects' decals (fxdecal.rs): fx.js's 2 x 2 atlas (scorch, ring, foam, oil) on the ground and the sea.
//
// A port of game/js/fx.js `DFS` (the texture's colour and alpha times the decal's opacity). **Departures:** the JS
// draws the colour unlit over whatever is below; here
// - mode 0, the scorch layer, darkens what it lies on (the engine's multiply blend: the result is the ground times
//   `rgb` plus the ground times one minus alpha), by the ratio of the scorch's albedo to an average ground's (0.12):
//   the ground keeps its own sun and shadow, and the decal is not lit a second time;
// - mode 1, the water layer (rings, foam, oil, the shock ring on land), is a matt surface of the texture's colour
//   lit by the engine's sun and the sky (the JS's sky tint at the share puff.wgsl gives it), alpha blended.
// The JS's fog fade (125 to 250 m) is not here: the native world is drawn to the horizon.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, lights},
}

struct DecalParams {
    // x: 0 = scorch (multiplied), 1 = water (lit, blended); y: 1 = the JS's look (unlit, blended: NGC_FX_JS=1)
    p0: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> decal: DecalParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var map_s: sampler;

const PI: f32 = 3.14159265;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(map, map_s, in.uv);
    let a = c.a * in.color.a;
    if a < 0.004 {
        discard;
    }
    // the atlas holds display values; the vertex colour tints it (a dust ring on land)
    let albedo = pow(max(c.rgb * in.color.rgb, vec3<f32>(0.0)), vec3<f32>(2.2));
    let sun_light = lights.directional_lights[0].color.rgb * view.exposure / PI;
    let sun_lum = dot(sun_light, vec3<f32>(0.2126, 0.7152, 0.0722));
    if decal.p0.y > 0.5 {
        // the JS's DFS: the colour as it is (a display value, here as bright as a white surface in the sun), over
        return vec4<f32>(albedo * sun_lum, a);
    }
    if decal.p0.x < 0.5 {
        // the multiply blend: ground * (k * a) + ground * (1 - a) = ground * mix(1, k, a)
        // (burnt earth keeps a fifth of its light: soot and ash, not a hole)
        let k = clamp(max(albedo / 0.12, vec3<f32>(0.2)), vec3<f32>(0.0), vec3<f32>(1.0));
        return vec4<f32>(k * a, a);
    }
    let n = normalize(in.world_normal);
    let ndl = max(dot(n, lights.directional_lights[0].direction_to_light), 0.0);
    let col = albedo * 0.85 * (sun_light * ndl + sun_lum * vec3<f32>(0.5, 0.58, 0.72) * 0.3);
    return vec4<f32>(col, a);
}
