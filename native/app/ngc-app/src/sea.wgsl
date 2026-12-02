// The sea's surface, look step 3 (native/app/ngc-app/src/look.rs).
//
// The sea is one flat sheet. This fragment shader, an extension of the engine's standard material, gives it small
// waves: four scales of moving relief (229 / 61 / 16.7 / 4.4 m, the scales of renderkit/ocean.js), each turned off
// the wind by a different angle and drifting at its own speed, so nothing repeats or slides as one sheet. The
// normal comes from their slopes. A scale smaller than a pixel is not drawn: its slope goes into the roughness
// instead, so far water does not sparkle pixel by pixel but widens the sun's glitter path (the Cox-Munk idea the
// JS uses). The engine then lights it: the sun as a highlight of that width, the sky by Fresnel from the
// atmosphere's environment map.
//
// The slope's size is Cox and Munk's mean-square slope for a wind of 5.4 m/s (sea state 3): 0.003 + 0.00512 U.
// NOT a port of renderkit/ocean.js (a generated wave tile of 190 waves, foam, light through the crests, the cloud
// reflection); the swell the ships ride (seasurface.js, ported in ngc-naval) is not drawn at all yet.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, globals},
}

const WIND: f32 = 5.4;
// the direction the wind blows towards (x, z)
const WIND_DIR: vec2<f32> = vec2<f32>(0.8, 0.6);

// ngc-appgfx: the rays' textures (rt.rs; look.rs SeaSurface)
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var rt_mask_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var rt_mask_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var rt_refl_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var rt_refl_s: sampler;

fn hash2(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// gradient noise, about -0.7..0.7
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
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// One scale of waves: relief of unit size on a tile `tile` metres across, turned by `angle` off the wind, its
// crests lying across the wind (the pattern is stretched along the crest), drifting downwind at `speed` m/s.
fn waves(p: vec2<f32>, tile: f32, angle: f32, speed: f32, t: f32) -> f32 {
    let w = normalize(WIND_DIR);
    let c = cos(angle);
    let s = sin(angle);
    let along = vec2<f32>(w.x * c - w.y * s, w.x * s + w.y * c);
    let across = vec2<f32>(-along.y, along.x);
    let q = vec2<f32>(dot(p, along) - speed * t, dot(p, across) * 0.55) / tile;
    return gnoise(q * 3.0) + 0.5 * gnoise(q * 6.1 + vec2<f32>(3.7, 1.3));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    let wp = in.world_position.xyz;
    let to_eye = view.world_position - wp;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 0.001);
    let t = globals.time;

    // what a pixel covers on the water (m): its angle times the distance, stretched at a grazing view
    let footprint = dist * 0.0011 / max(v.y, 0.06);

    // the four scales: tile (m), angle off the wind, phase speed (deep water: sqrt(g L / 2 pi), L about a third
    // of the tile), share of the slope variance
    var tiles = array<f32, 4>(229.0, 61.3, 16.7, 4.37);
    var angles = array<f32, 4>(0.0, 0.53, -0.41, 0.97);
    var shares = array<f32, 4>(0.26, 0.30, 0.24, 0.12);
    let mss = 0.003 + 0.00512 * WIND;            // mean-square slope of the whole sea surface
    var slope = vec2<f32>(0.0);
    var lost = 0.08 * mss;                       // what is below the finest scale is always roughness
    for (var k = 0; k < 4; k++) {
        let tile = tiles[k];
        let feature = tile / 6.0;                // the smallest wave of this scale
        // drawn while a wave covers a few pixels; fading as it falls under two
        let w = 1.0 - smoothstep(0.35, 1.2, footprint / feature);
        let share = shares[k] * mss;
        lost += (1.0 - w) * share;
        if w > 0.001 {
            let speed = sqrt(9.81 * (tile / 3.0) / 6.2831853);
            let eps = feature * 0.25;
            let h0 = waves(wp.xz, tile, angles[k], speed, t);
            let hx = waves(wp.xz + vec2<f32>(eps, 0.0), tile, angles[k], speed, t);
            let hz = waves(wp.xz + vec2<f32>(0.0, eps), tile, angles[k], speed, t);
            // the relief's own rms slope is about 0.9 / feature (two octaves of gradient noise): scale it to the rms
            // slope this share of the variance stands for
            let unit = vec2<f32>(hx - h0, hz - h0) / eps;
            slope += unit * (feature / 0.9) * sqrt(share) * w;
        }
    }
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    // the water's own colour: deep blue, a little greener and lighter where the eye looks down into it
    let deep = vec3<f32>(0.004, 0.020, 0.042);
    let into = vec3<f32>(0.010, 0.050, 0.060);
    let col = mix(deep, into, pow(clamp(v.y, 0.0, 1.0), 1.5) * 0.6);

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    // the slope a pixel cannot show widens the highlight: a facet roughness of sqrt(lost mean-square slope), and the
    // engine's perceptual roughness is its square root
    pbr_input.material.perceptual_roughness = clamp(sqrt(sqrt(lost)), 0.06, 0.75);
    pbr_input.N = n;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // ---- ngc-appgfx BEGIN: what the reflection rays met (rt.rs, rt_shadow.wgsl), seen in the water by Fresnel.
    // The rays were mirrored in a level sea; the waves bend the reflection: the texels are taken a few pixels off along
    // the wave's slope (more near the eye, less far off), as a wave tilts what it mirrors, and a rougher sea smears it
    // up and down the screen (five texels over a span that grows with the roughness): the long streaks a hull or a
    // headland leaves in rippled water.
    {
        let size = vec2<i32>(textureDimensions(rt_refl_tex));
        let mask = textureLoad(rt_mask_tex, vec2<i32>(in.position.xy), 0);
        let stamp = f32(globals.frame_count % 255u + 1u) / 255.0;
        if abs(mask.a - stamp) < 0.5 / 255.0 && size.x > 1 {
            let rough = pbr_input.material.perceptual_roughness;
            let wob = n.xz * 90.0 / (1.0 + dist / 150.0);
            let spread = 1.0 + rough * 24.0;
            var acc = vec3<f32>(0.0);
            var cov = 0.0;
            for (var k = -2; k <= 2; k++) {
                let p = in.position.xy + vec2<f32>(wob.x, -wob.y + f32(k) * spread);
                let r = textureLoad(rt_refl_tex, clamp(vec2<i32>(p), vec2<i32>(0), size - 1), 0);
                acc += r.rgb * r.a;
                cov += r.a;
            }
            if cov > 0.0 {
                let ndv = clamp(dot(n, v), 0.0, 1.0);
                let fres = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
                let refl = acc / cov;
                // (rougher water: a weaker mirror, never none: the reflection is what places a hull on the water)
                let w = fres * (cov / 5.0) * mix(1.0, 0.6, smoothstep(0.2, 0.7, rough));
                out.color = vec4<f32>(mix(out.color.rgb, refl * view.exposure, w), out.color.a);
            }
        }
    }
    // ---- ngc-appgfx END
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
