// The carrier's deck crew in the depth, normal, motion and shadow passes (crew.rs): the limbs swung exactly as
// crew.wgsl swings them, so that the depth the picture is drawn against, and the shadow on the deck, are the posed
// person's. KEEP IN STEP with crew.wgsl (`CrewRows`, `lp_rot_xz`, `lp_limbs`).
//
// The motion vectors take the pose of this frame for the frame before as well (the table holds one pose): a limb
// in mid-swing leaves no trail for the temporal anti-aliasing to follow, which on a figure a few pixels wide is
// not seen.

#import bevy_pbr::{
    prepass_io,
    mesh_bindings::mesh,
    mesh_functions,
    view_transformations::position_world_to_clip,
}

struct CrewRows {
    pivots: vec4<f32>,
    rows: array<vec4<f32>, 512>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> crew: CrewRows;

fn lp_rot_xz(a: f32, c: f32) -> mat3x3<f32> {
    let ca = cos(a);
    let sa = sin(a);
    let cc = cos(c);
    let sc = sin(c);
    return mat3x3<f32>(vec3<f32>(cc, ca * sc, sa * sc), vec3<f32>(-sc, ca * cc, sa * cc), vec3<f32>(0.0, -sa, ca));
}

struct Posed {
    p: vec3<f32>,
    n: vec3<f32>,
}

fn lp_limbs(p: vec3<f32>, n: vec3<f32>, w: vec4<f32>, arm: vec4<f32>, leg: vec2<f32>) -> Posed {
    let wb = clamp(1.0 - w.x - w.y - w.z - w.w, 0.0, 1.0);
    var pp = p * wb;
    var nn = n * wb;
    var pv = vec3<f32>(-crew.pivots.x, crew.pivots.y, 0.0);
    var r = lp_rot_xz(arm.x, -arm.z);
    pp += w.x * (r * (p - pv) + pv);
    nn += w.x * (r * n);
    pv = vec3<f32>(crew.pivots.x, crew.pivots.y, 0.0);
    r = lp_rot_xz(arm.y, arm.w);
    pp += w.y * (r * (p - pv) + pv);
    nn += w.y * (r * n);
    pv = vec3<f32>(-crew.pivots.z, crew.pivots.w, 0.0);
    r = lp_rot_xz(leg.x, 0.0);
    pp += w.z * (r * (p - pv) + pv);
    nn += w.z * (r * n);
    pv = vec3<f32>(crew.pivots.z, crew.pivots.w, 0.0);
    r = lp_rot_xz(leg.y, 0.0);
    pp += w.w * (r * (p - pv) + pv);
    nn += w.w * (r * n);
    return Posed(pp, normalize(nn));
}

// The vertex stage: the engine's own (bevy_pbr 0.19.1 prepass/prepass.wgsl, without skinning and morphing) with the
// limbs swung before the mesh's transform.
@vertex
fn vertex(vertex: prepass_io::Vertex) -> prepass_io::VertexOutput {
    var out: prepass_io::VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let row = mesh[vertex.instance_index].tag * 4u;
    var limb = vec4<f32>(0.0);
#ifdef VERTEX_UVS_A
    limb.x = vertex.uv.x;
    limb.y = vertex.uv.y;
#endif
#ifdef VERTEX_UVS_B
    limb.z = vertex.uv_b.x;
    limb.w = vertex.uv_b.y;
#endif
    var rest_normal = vec3<f32>(0.0, 1.0, 0.0);
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
#ifdef VERTEX_NORMALS
    rest_normal = vertex.normal;
#endif
#endif
    let posed = lp_limbs(vertex.position, rest_normal, limb, crew.rows[row], crew.rows[row + 1u].xy);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(posed.p, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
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
    out.world_normal = mesh_functions::mesh_normal_local_to_world(posed.n, vertex.instance_index);
#endif
#ifdef VERTEX_TANGENTS
    out.world_tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
#endif
#endif
#ifdef VERTEX_COLORS
    out.color = vertex.color;
#endif
#ifdef MOTION_VECTOR_PREPASS
    let prev_model = mesh_functions::get_previous_world_from_local(vertex.instance_index);
    out.previous_world_position = mesh_functions::mesh_position_local_to_world(prev_model, vec4<f32>(posed.p, 1.0));
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither =
        mesh_functions::get_visibility_range_dither_level(vertex.instance_index, world_from_local[3]);
#endif
    return out;
}
