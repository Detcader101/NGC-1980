// The carrier's deck crew in the picture (crew.rs): one person's mesh in its rest pose, drawn once a crew member,
// with the limbs swung here.
//
// The swing is game/js/units/infantry/figinst.js `LIMB_GLSL` (`lpRotXZ`, `lpLimbs`) as deckcrew.js's material patch
// `lp-deckcrew-v1` uses it (`patchLimbs(sh, 'pose')`), and the colour is that patch's own line: the vertex colour
// times the member's jersey where the vertex is paintable, times the member's skin tone where it is skin. The
// fragment stage is the people's surface (person.wgsl, people.rs): a departure from the JS, whose deck crew wears
// the plain standard material (roughness 0.82) with these colours.
//
// Where the JS has per-vertex attributes of its own and per-instance buffers, the engine's standard slots carry
// them (crew.rs `mesh_of`): `aLimb` (how much of each limb a vertex belongs to: left arm, right arm, left leg, right
// leg) is the two UV sets, which every pass has; the person's channels (`aFig`, `aRM`, `aPaint`) are packed in the
// tangent (person_io.wgsl), which only the picture needs. What the JS sets per instance (`aArm`, `aLeg`, `aSkin`,
// the instance colour) is four rows of the material's table, found by the entity's mesh tag.
//
// KEEP IN STEP with crew_prepass.wgsl: the depth and shadow passes must swing the limbs the same way.

#import bevy_pbr::{
    forward_io::Vertex,
    mesh_bindings::mesh,
    mesh_functions,
    view_transformations::position_world_to_clip,
}
#import ngc1980::person::{PersonVertexOutput, channels}

struct CrewRows {
    // x, y: the shoulder's pivot; z, w: the hip's (figinst.js PIVOT; the left side's x is the negative)
    pivots: vec4<f32>,
    // four rows a person: the arms (left swing, right swing, left spread, right spread), the legs (left, right),
    // the skin tone, the jersey
    rows: array<vec4<f32>, 512>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> crew: CrewRows;

// Euler XYZ with y = 0: Rx(a) * Rz(c)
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

// lpLimbs: each limb turns about its joint, blended by the vertex's share in it; the rest stays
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

// The vertex stage: the engine's own (bevy_pbr 0.19.1 render/mesh.wgsl, without skinning and morphing) with the
// limbs swung before the mesh's transform, and the member's colours; it hands the people's surface (person.wgsl,
// the fragment stage) what person_io.wgsl says.
@vertex
fn vertex(vertex: Vertex) -> PersonVertexOutput {
    var out: PersonVertexOutput;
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
#ifdef VERTEX_NORMALS
    let posed = lp_limbs(vertex.position, vertex.normal, limb, crew.rows[row], crew.rows[row + 1u].xy);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(posed.n, vertex.instance_index);
#else
    let posed = lp_limbs(vertex.position, vec3<f32>(0.0, 1.0, 0.0), limb, crew.rows[row], crew.rows[row + 1u].xy);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
#endif
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(posed.p, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    var paint = 0.0;
    var skin = 0.0;
    out.fig = vec4<f32>(0.0);
    out.rm = vec2<f32>(0.82, 0.0);
#ifdef VERTEX_TANGENTS
    let ch = channels(vertex.tangent);
    out.fig = ch.fig;
    out.rm = ch.rm;
    paint = ch.paint;
    skin = ch.fig.z;
#endif
    out.color = vec4<f32>(1.0);
#ifdef VERTEX_COLORS
    let jersey = crew.rows[row + 3u].rgb;
    let tone = crew.rows[row + 2u].rgb;
    out.color = vec4<f32>(
        vertex.color.rgb * mix(vec3<f32>(1.0), jersey, paint) * mix(vec3<f32>(1.0), tone, skin),
        1.0,
    );
#endif
    // the rest pose's own position: the people's surface glues its patterns to it
    out.cp = vertex.position;
    out.instance_index = vertex.instance_index;
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither =
        mesh_functions::get_visibility_range_dither_level(vertex.instance_index, world_from_local[3]);
#endif
    return out;
}
