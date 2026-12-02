//! wheeledcraft.js's local civilian `figure('civ')`. Uniformed drivers use rotary figures::buildMarine.
use ngc_core::three::{Color, Quaternion, Vector3};
use ngc_geo::{
    Material, MaterialKind, Model,
    primitives::{SphereParams, box_geometry, sphere_geometry_with},
};
/// Native seat attachment is already in world space and uses the vehicle's explicitly authored
/// figure datum. The original source seated figure/offset route remains available above/below.
pub fn place_native_seated(
    figure: &mut crate::figures::Figure,
    seat: &crate::seats::SeatAttachment,
    figures: &mut crate::humanfig::HumanFigures,
    random: &mut dyn FnMut() -> f64,
) {
    let root = figure.model.root;
    figure.model.graph[root].position = seat.pose.position;
    figure.model.graph[root].set_quaternion(seat.pose.rotation);
    figure.model.graph[root].visible = true;
    figure.pose_counted("seated", 0.0, figures, random);
}
/// wheeledcraft's uniformed driver / passenger factory. The vehicle host retains the returned figure,
/// places its root in the vehicle frame and calls pose_counted("seated", ...) with the same stream.
pub fn uniformed_driver(
    library: &mut crate::figures::FigureLibrary,
    figures: &mut crate::humanfig::HumanFigures,
    random: &mut dyn FnMut() -> f64,
) -> crate::figures::Figure {
    library.build_counted(true, Some(0), Some(1.0), figures, random)
}
/// Source placeFig transform. The vehicle owns the position/quaternion and seat offset (including its -0.47m).
pub fn place_uniformed(
    figure: &mut crate::figures::Figure,
    body: (Vector3, Quaternion),
    local: Vector3,
    yaw: f64,
    pose: &str,
    figures: &mut crate::humanfig::HumanFigures,
    random: &mut dyn FnMut() -> f64,
) {
    let offset = local.apply_quaternion(body.1);
    let root = figure.model.root;
    figure.model.graph[root].position = body.0.add(offset);
    figure.model.graph[root].set_quaternion(body.1.multiply(Quaternion::from_axis_angle(Vector3::Y, yaw)));
    figure.model.graph[root].visible = true;
    figure.pose_counted(pose, 0.0, figures, random);
}
/// Source global stream, including UUID draws: root4, shirt1, materials8, torso8, head8, hair12.
/// IDs aren't Model data, but their random draws advance the same stream and must remain observable.
pub fn civil_driver(rng: &mut dyn FnMut() -> f64) -> Model {
    for _ in 0..4 {
        rng();
    }
    let shirt = [0xc84a3a, 0x3a5a9a, 0xe8d06a, 0x6a9a5a, 0xf0f0ea, 0x8a4a8a][(rng() * 6.0).floor() as usize];
    let mut m = Model::new();
    for _ in 0..8 {
        rng();
    }
    let shirt = m.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(shirt as f64),
        flat_shading: true,
        ..Default::default()
    });
    let skin = m.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(0xc89a78 as f64),
        flat_shading: true,
        ..Default::default()
    });
    let hair = m.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(0x3a2a1e as f64),
        ..Default::default()
    });
    for _ in 0..8 {
        rng();
    }
    let torso = m.add_mesh(m.root, "", box_geometry(0.4, 0.55, 0.24), &shirt);
    m.graph[torso].position.y = 0.33;
    for _ in 0..8 {
        rng();
    }
    let head = m.add_mesh(
        m.root,
        "",
        sphere_geometry_with(SphereParams {
            radius: 0.11,
            width_segments: 8.0,
            height_segments: 6.0,
            ..Default::default()
        }),
        &skin,
    );
    m.graph[head].position.y = 0.72;
    for _ in 0..12 {
        rng();
    }
    let h = m.add_mesh(
        m.root,
        "",
        sphere_geometry_with(SphereParams {
            radius: 0.115,
            width_segments: 8.0,
            height_segments: 4.0,
            phi_start: 0.0,
            phi_length: std::f64::consts::TAU,
            theta_start: 0.0,
            theta_length: 1.4,
        }),
        &hair,
    );
    m.graph[h].position.y = 0.74;
    m
}
