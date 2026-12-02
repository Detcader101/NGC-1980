// The sun's shadow by rays: one ray a pixel from the surface the depth prepass left, towards a point of the sun's
// disc (rt.rs; findings/native-app-gfx.md). Runs between the prepass and the main pass; the materials read the
// result through rtsun.wgsl.
//
// And the occlusion by short rays (`--rt ao`): a few cosine-distributed rays over the surface's hemisphere, each
// either free for its length or not.
//
// Out, per pixel: r = 1 lit by the sun / 0 in a ray's shadow; g = the share of the occlusion rays that got out
// (1 = open), b = 1 where they were traced;
// a = the frame's stamp (frame % 255 + 1, over 255), so that a material never takes a texel of another frame.

enable wgpu_ray_query;

#import bevy_render::view::View
#import bevy_render::globals::Globals

struct RtParams {
    // xyz: the direction to the sun (world), w: the sun's angular radius (rad)
    sun: vec4<f32>,
    // x: the longest ray (m), y: the rays' reach from the eye (m), z: 1 = shadows on, w: 1 = show (b = 0.6: the
    // materials tint the rays' shadow red)
    p0: vec4<f32>,
    // the occlusion: x the rays' length (m; 0 = off), y their reach from the eye (m), z rays a pixel
    p1: vec4<f32>,
    // xyz: the sun's light (linear rgb times lux), w: the sea's reflection rays' length (m; 0 = off)
    p2: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> globals: Globals;
@group(0) @binding(2) var depth_tex: texture_depth_2d;
@group(0) @binding(3) var normal_tex: texture_2d<f32>;
@group(0) @binding(4) var tlas: acceleration_structure;
@group(0) @binding(5) var out_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(6) var<uniform> rt: RtParams;
// what the sea's reflection rays met: rgb its light (before exposure), a how much of it is seen through the air
@group(0) @binding(7) var refl_tex: texture_storage_2d<rgba16float, write>;

// the instance masks (rt.rs): the units' material; the ground (reflections only)
const MASK_UNITS: u32 = 1u;
const MASK_ALL: u32 = 3u;

// a hash of the pixel and the frame (Jarzynski and Olano's PCG)
fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}
fn rand2(p: vec2<u32>, frame: u32) -> vec2<f32> {
    let a = pcg(p.x + pcg(p.y + pcg(frame)));
    let b = pcg(a);
    return vec2<f32>(f32(a & 0xffffu), f32(b & 0xffffu)) / 65535.0;
}

// the surface at a pixel, relative to the eye (view space first: the world position itself is too coarse 8 km out);
// the depth there is returned in w (0 = the sky)
fn rel_at(p: vec2<i32>) -> vec4<f32> {
    let depth = textureLoad(depth_tex, p, 0);
    let uv = (vec2<f32>(p) + 0.5) / view.viewport.zw;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(depth, 1e-7), 1.0);
    let vp4 = view.view_from_clip * ndc;
    let vp = vp4.xyz / vp4.w;
    return vec4<f32>((view.world_from_view * vec4<f32>(vp, 0.0)).xyz, depth);
}

// The face's own (geometric) normal from the depths round the pixel, the nearer neighbour on each axis (so that an
// edge does not bend it), turned towards the eye.
fn face_normal(p: vec2<i32>, c: vec3<f32>) -> vec3<f32> {
    let size = vec2<i32>(view.viewport.zw) - 1;
    let r = rel_at(min(p + vec2<i32>(1, 0), size)).xyz - c;
    let l = c - rel_at(max(p - vec2<i32>(1, 0), vec2<i32>(0))).xyz;
    let d = rel_at(min(p + vec2<i32>(0, 1), size)).xyz - c;
    let u = c - rel_at(max(p - vec2<i32>(0, 1), vec2<i32>(0))).xyz;
    var dx = r;
    if dot(l, l) < dot(r, r) {
        dx = l;
    }
    var dy = d;
    if dot(u, u) < dot(d, d) {
        dy = u;
    }
    var ng = normalize(cross(dx, dy));
    if dot(ng, c) > 0.0 {
        ng = -ng;
    }
    return ng;
}

@compute @workgroup_size(8, 8, 1)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<u32>(view.viewport.zw);
    if id.x >= size.x || id.y >= size.y {
        return;
    }
    let stamp = f32(globals.frame_count % 255u + 1u) / 255.0;
    var vis = 1.0;
    var ao = 1.0;
    var ao_traced = 0.0;
    var refl = vec4<f32>(0.0);
    let depth = textureLoad(depth_tex, vec2<i32>(id.xy), 0);
    if depth > 0.0 {
        // the surface's place relative to the eye (view space first: the world position itself is too coarse 8 km out)
        let uv = (vec2<f32>(id.xy) + 0.5) / view.viewport.zw;
        let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
        let vp4 = view.view_from_clip * ndc;
        let vp = vp4.xyz / vp4.w;
        let rel = (view.world_from_view * vec4<f32>(vp, 0.0)).xyz;
        let dist = length(rel);
        let n = normalize(textureLoad(normal_tex, vec2<i32>(id.xy), 0).xyz * 2.0 - 1.0);
        // off the surface along its normal: 2 cm, and more with distance (a depth's step grows with it)
        let origin = view.world_position + rel + n * (0.02 + dist * 0.001);
        if dist < rt.p0.y && rt.p0.z > 0.5 {
            // a point of the sun's disc, uniform over it, new each frame (the temporal anti-aliasing averages them)
            let l0 = normalize(rt.sun.xyz);
            var t = cross(l0, vec3<f32>(0.0, 1.0, 0.0));
            if dot(t, t) < 1e-6 {
                t = vec3<f32>(1.0, 0.0, 0.0);
            }
            t = normalize(t);
            let b = cross(l0, t);
            let r = rand2(id.xy, globals.frame_count);
            let rad = sqrt(r.x) * rt.sun.w;
            let ang = r.y * 6.2831853;
            let l = normalize(l0 + (t * cos(ang) + b * sin(ang)) * rad);
            // The shadow terminator: a low-polygon hull shaded with smoothed normals has faces whose shading still
            // faces the sun while the face itself is turned away or grazes it; a ray from such a face meets the hull's
            // own neighbouring faces and draws their facets as dark patches. There the cascade and the lighting's
            // own fall-off are left to it.
            let ng = face_normal(vec2<i32>(id.xy), rel);
            if dot(n, l) > 0.0 && dot(ng, l) > 0.08 {
                var q: ray_query;
                rayQueryInitialize(&q, tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, MASK_UNITS, 0.005, rt.p0.x, origin, l));
                rayQueryProceed(&q);
                let hit = rayQueryGetCommittedIntersection(&q);
                if hit.kind != RAY_QUERY_INTERSECTION_NONE {
                    vis = 0.0;
                }
            }
        }
        if rt.p1.x > 0.0 && dist < rt.p1.y {
            var t2 = cross(n, vec3<f32>(0.0, 1.0, 0.0));
            if dot(t2, t2) < 1e-6 {
                t2 = vec3<f32>(1.0, 0.0, 0.0);
            }
            t2 = normalize(t2);
            let b2 = cross(n, t2);
            let count = u32(rt.p1.z);
            var free = 0.0;
            for (var k = 0u; k < count; k = k + 1u) {
                // cosine-distributed over the hemisphere, new each frame
                let r = rand2(id.xy + vec2<u32>(k * 7919u, k * 104729u), globals.frame_count * 4u + k + 1u);
                let phi = r.x * 6.2831853;
                let st = sqrt(r.y);
                let dir = t2 * (cos(phi) * st) + b2 * (sin(phi) * st) + n * sqrt(max(1.0 - r.y, 0.0));
                var q: ray_query;
                rayQueryInitialize(&q, tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, MASK_UNITS, 0.005, rt.p1.x, origin, dir));
                rayQueryProceed(&q);
                if rayQueryGetCommittedIntersection(&q).kind == RAY_QUERY_INTERSECTION_NONE {
                    free += 1.0;
                }
            }
            ao = free / f32(max(count, 1u));
            ao_traced = 1.0;
        }
        // ---- the sea's reflection: from a point of the sea (level, at height 0), the eye's ray mirrored in the
        // level surface (the waves bend it in sea.wgsl), to the nearest thing it meets: units, ships and the ground.
        // What is met is lit as a matt surface of the part's own colour (the instance's custom data) under the sun
        // and the sky. Its normal is not known (the rays carry no vertex data): a unit's face seen from the water is
        // taken as a hull's side turned to the ray (so a hull with the sun behind it reflects dark, as it is), the
        // ground as level (the colour's lowest blue bit marks it). The air between takes it away with distance.
        let wp = view.world_position + rel;
        if rt.p2.w > 0.0 && abs(wp.y) < 0.3 && n.y > 0.97 {
            let d = normalize(rel);
            let rd = vec3<f32>(d.x, abs(d.y), d.z);
            var q: ray_query;
            rayQueryInitialize(&q, tlas, RayDesc(RAY_FLAG_NONE, MASK_ALL, 0.05, rt.p2.w, vec3<f32>(wp.x, 0.05, wp.z), rd));
            rayQueryProceed(&q);
            let hit = rayQueryGetCommittedIntersection(&q);
            if hit.kind != RAY_QUERY_INTERSECTION_NONE {
                let c = hit.instance_custom_data;
                let srgb = vec3<f32>(f32(c & 0xffu), f32((c >> 8u) & 0xffu), f32((c >> 16u) & 0xffu)) / 255.0;
                let albedo = pow(srgb, vec3<f32>(2.2));
                var nh = normalize(vec3<f32>(-rd.x, 0.0, -rd.z));
                if (c & 0x10000u) != 0u {
                    nh = vec3<f32>(0.0, 1.0, 0.0);
                }
                let e = rt.p2.xyz * (0.15 + max(dot(nh, normalize(rt.sun.xyz)), 0.0));
                let air = exp(-hit.t / 1800.0);
                refl = vec4<f32>(albedo * e / 3.14159265, air);
            }
        }
    }
    if rt.p0.w > 0.5 {
        ao_traced = 0.6;
    }
    textureStore(out_tex, vec2<i32>(id.xy), vec4<f32>(vis, ao, ao_traced, stamp));
    if rt.p2.w > 0.0 {
        textureStore(refl_tex, vec2<i32>(id.xy), refl);
    }
}
