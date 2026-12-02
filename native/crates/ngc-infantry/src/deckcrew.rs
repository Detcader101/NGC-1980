//! naval/deckcrew.js, default FIG people: two instanced LOD meshes and the source crewUpdater.
//! Limb animation is the descriptive `lp-deckcrew-v1` material hook, consumed by the renderer.
use crate::{figinst, humanfig::HumanFigures};
use ngc_core::{
    jsmath as m,
    three::{Color, Euler, Matrix4, ObjId, Quaternion, Vector3},
};
use ngc_geo::{BufferAttribute, Material, Model};
use serde_json::{Value, json};
pub fn jersey(name: &str) -> Option<u32> {
    Some(match name {
        "yellow" => 0xe8c21c,
        "blue" => 0x2a52b8,
        "green" => 0x2f8a3a,
        "red" => 0xc0281e,
        "purple" => 0x6a2c8c,
        "brown" => 0x6b4423,
        "white" => 0xe8e8e2,
        "cyan" => 0x40d8ff,
        _ => return None,
    })
}
fn n(p: &Value, k: &str) -> f64 {
    p[k].as_f64().unwrap_or(0.0)
}
fn set(p: &mut Value, k: &str, v: f64) {
    p[k] = json!(v);
}
pub trait CrewHost {
    fn avoid(&mut self, _x: f64, _z: f64) -> Option<[f64; 2]> {
        None
    }
    fn soft(&self) -> Option<f64> {
        None
    }
    fn has_avoid(&self) -> bool {
        false
    }
    /// The live tug/tractor seat, as `p.at()`: x/y/z/yaw in the ship's frame.
    fn seat(&mut self, _member: usize) -> [f64; 4] {
        [0.0; 4]
    }
}
pub struct NoCrewHost;
impl CrewHost for NoCrewHost {}
#[derive(Clone, Copy, Debug)]
pub struct CrewPose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub lean: f64,
    pub drop: f64,
    pub arm: [f64; 4],
    pub leg: [f64; 2],
}
/// The source's full update closure, independent of geometry. Members stay live for deckops/director writes.
pub fn step_members(members: &mut [Value], dt: f64, host: &mut dyn CrewHost) -> Vec<CrewPose> {
    let mut poses = vec![];
    for (i, p) in members.iter_mut().enumerate() {
        set(p, "ph", n(p, "ph") + dt);
        let ph = n(p, "ph");
        let (mut x, mut z, mut yaw) = (n(p, "x"), n(p, "z"), n(p, "yaw"));
        let (mut lean, mut drop, mut alz, mut arz, mut ll, mut lr) = (0.0, 0.0, 0.06, 0.06, 0.0, 0.0);
        let (mut al, mut ar);
        let mode = p["mode"].as_str().unwrap_or("").to_owned();
        let push = if mode != "seated"
            && p.get("director").is_none()
            && host.has_avoid()
            && host.soft().is_none_or(|s| s == 0.0)
        {
            host.avoid(x, z)
        } else {
            None
        };
        if let Some(push) = push {
            let len = m::hypot2(push[0], push[1]);
            let len = if len != 0.0 { len } else { 1.0 };
            let sp = 2.4 * dt;
            set(p, "x", x + push[0] / len * sp);
            set(p, "z", z + push[1] / len * sp);
            x = n(p, "x");
            z = n(p, "z");
            yaw = m::atan2(-push[0], -push[1]);
            set(p, "yaw", yaw);
            set(p, "fled", 4.0);
            let w = ph * 9.0;
            lean = -0.25;
            ll = m::sin(w) * 0.6 - lean;
            lr = -m::sin(w) * 0.6 - lean;
            al = -ll * 0.5;
            ar = ll * 0.5;
            poses.push(CrewPose { x, y: n(p, "y"), z, yaw, lean, drop: 0.04, arm: [al, ar, alz, arz], leg: [ll, lr] });
            continue;
        }
        if n(p, "fled") > 0.0 {
            set(p, "fled", n(p, "fled") - dt);
            if n(p, "fled") <= 0.0 && mode != "walk" {
                let dx = n(p, "x0") - n(p, "x");
                let dz = n(p, "z0") - n(p, "z");
                let d = m::hypot2(dx, dz);
                if d > 0.3 {
                    set(p, "fled", 0.01);
                    let sp = m::min(d, 1.3 * dt);
                    set(p, "x", n(p, "x") + dx / d * sp);
                    set(p, "z", n(p, "z") + dz / d * sp);
                    set(p, "yaw", m::atan2(-dx, -dz));
                    let w = ph * 6.5;
                    ll = m::sin(w) * 0.5;
                    poses.push(CrewPose {
                        x: n(p, "x"),
                        y: n(p, "y"),
                        z: n(p, "z"),
                        yaw: n(p, "yaw"),
                        lean: 0.0,
                        drop: 0.0,
                        arm: [-ll * 0.6, ll * 0.6, alz, arz],
                        leg: [ll, -ll],
                    });
                    continue;
                } else {
                    set(p, "yaw", n(p, "yaw0"));
                }
            }
        }
        match mode.as_str() {
            "walk" => {
                // Source defect carried: one segment per update; an overshoot keeps this segment's a/b/length.
                let path = p["path"].as_array().unwrap();
                let seg = n(p, "seg") as usize;
                let a = [path[seg][0].as_f64().unwrap(), path[seg][1].as_f64().unwrap()];
                let bb = &path[(seg + 1) % path.len()];
                let dx = bb[0].as_f64().unwrap() - a[0];
                let dz = bb[1].as_f64().unwrap() - a[1];
                let len = m::hypot2(dx, dz);
                let len = if len != 0.0 { len } else { 1.0 };
                let count = path.len();
                set(p, "s", n(p, "s") + n(p, "speed") * dt);
                if n(p, "s") >= len {
                    set(p, "s", n(p, "s") - len);
                    set(p, "seg", ((seg + 1) % count) as f64);
                }
                let k = n(p, "s") / len;
                x = a[0] + dx * k;
                z = a[1] + dz * k;
                set(p, "x", x);
                set(p, "z", z);
                yaw = m::atan2(-dx, -dz);
                let w = ph * n(p, "speed") * 5.2;
                ll = m::sin(w) * 0.5;
                lr = -ll;
                al = -ll * 0.7;
                ar = ll * 0.7;
                drop = -m::cos(w).abs() * 0.03 + 0.03;
            }
            "march" => {
                let w = ph * 6.2;
                ll = m::sin(w) * 0.5;
                lr = -ll;
                al = -ll * 0.7;
                ar = ll * 0.7;
                drop = -m::cos(w).abs() * 0.03 + 0.03;
            }
            "signal" => {
                let w = ph * 2.6;
                al = 2.6 + m::sin(w) * 0.5;
                ar = 2.6 - m::sin(w) * 0.5;
                alz = 0.3;
                arz = 0.3;
                lean = 0.03;
                yaw += m::sin(ph * 0.3) * 0.2;
            }
            "kneel" => {
                drop = 0.3;
                lean = -0.25;
                ll = 0.88 + 0.25;
                lr = -0.88 + 0.25;
                al = 1.1 + m::sin(ph * 3.0) * 0.2;
                ar = 1.2 - m::sin(ph * 3.3) * 0.2;
            }
            "lso" => {
                ar = 1.9 + m::sin(ph * 0.7) * 0.08;
                arz = 0.1;
                al = -0.2;
                yaw += m::sin(ph * 0.4) * 0.15;
            }
            "seated" => {
                let a = host.seat(i);
                x = a[0];
                z = a[2];
                yaw = a[3];
                set(p, "x", x);
                set(p, "z", z);
                set(p, "ySeat", a[1]);
                drop = 0.42;
                ll = 1.45;
                lr = 1.45;
                al = 0.9 + m::sin(ph * 1.3) * 0.05;
                ar = 0.9;
                alz = 0.12;
                arz = 0.12;
            }
            "talk" => {
                ar = 0.6 + m::max(0.0, m::sin(ph * 1.7)) * 0.7;
                arz = 0.25;
                al = m::sin(ph * 0.9) * 0.1;
                yaw += m::sin(ph * 0.5) * 0.25;
            }
            _ => {
                set(p, "lookT", n(p, "lookT") - dt);
                if n(p, "lookT") <= 0.0 {
                    set(p, "lookT", 3.0 + (ph * 7.3 % 6.0));
                    set(p, "look", (ph * 13.7) % 1.6 - 0.8);
                }
                let sh = m::sin(ph * 0.37);
                ll = sh * 0.05;
                lr = -sh * 0.05;
                al = m::sin(ph * 1.1) * 0.03;
                ar = -al;
                lean = m::sin(ph * 1.6) * 0.012;
                set(p, "yawS", n(p, "yawS") + (n(p, "look") - n(p, "yawS")) * m::min(1.0, dt * 1.5));
                yaw += n(p, "yawS");
                if p["hands"] == true {
                    al = -0.2;
                    ar = -0.2;
                    alz = 0.5;
                    arz = 0.5;
                }
            }
        }
        if host.has_avoid() && host.soft().is_some_and(|s| s != 0.0) && mode != "seated" {
            if let Some(s) = host.avoid(x, z) {
                let d = m::hypot2(s[0], s[1]);
                let d = if d != 0.0 { d } else { 0.01 };
                let k = host.soft().unwrap() / d;
                x += s[0] * (k - 1.0);
                z += s[1] * (k - 1.0);
            }
        }
        poses.push(CrewPose {
            x,
            y: n(p, if mode == "seated" { "ySeat" } else { "y" }),
            z,
            yaw,
            lean,
            drop,
            arm: [al, ar, alz, arz],
            leg: [ll, lr],
        });
    }
    poses
}
pub struct DeckCrew {
    pub group: ObjId,
    pub people: ObjId,
    pub people_far: ObjId,
    pub members: Vec<Value>,
    pub camera: [f64; 3],
    pub jerseys: Vec<Color>,
    pub skin: Vec<[f64; 3]>,
}
impl DeckCrew {
    pub fn attach(
        model: &mut Model,
        group: ObjId,
        mut members: Vec<Value>,
        seed: u32,
        figures: &mut HumanFigures,
        host: &mut dyn CrewHost,
    ) -> Self {
        model.graph[group].name = "deckcrew".into();
        let capacity = members.len().max(1);
        let key = "lp-deckcrew-v1";
        if model.material(key).is_none() {
            model.add_material(Material {
                key: key.into(),
                name: "RKfig/deckcrew".into(),
                vertex_colors: true,
                roughness: 0.82,
                metalness: 0.0,
                patches: vec![key.into()],
                extra: vec![(
                    "limbPivots".into(),
                    json!({"shoulder":figinst::SHOULDER,"hip":figinst::HIP}).to_string(),
                )],
                ..Default::default()
            });
        }
        let mut level = |lod, name| {
            let mut g = figinst::rest_deck_person(figures, lod);
            for (n, size) in [("aArm", 4), ("aLeg", 2), ("aSkin", 3)] {
                g.set_attribute(n, BufferAttribute::from_f64(&vec![0.0; capacity * size], size));
            }
            let id = model.add_mesh(group, name, g, key);
            model.instances.push((id, vec![Matrix4::IDENTITY; capacity]));
            model.instance_colors.push((id, vec![Color::rgb(1.0, 1.0, 1.0); capacity]));
            model.instance_counts.push((id, 0));
            model.instance_attributes.push((id, vec!["aArm".into(), "aLeg".into(), "aSkin".into()]));
            id
        };
        let people = level("crowd", "deckcrew-people");
        let people_far = level("far", "deckcrew-people-far");
        let mut state = if seed != 0 { seed } else { 1 };
        let mut r = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as f64 / 4294967296.0
        };
        let mut jerseys = vec![];
        let mut skin = vec![];
        let reference = Color::from_hex(0xc79a77 as f64);
        let tones = [0xc79a77, 0x8a5d40, 0xd2a888, 0x5e3f2c, 0xb5835e];
        for p in &mut members {
            set(p, "ph", r() * 100.0);
            set(p, "look", 0.0);
            set(p, "lookT", r() * 6.0);
            set(p, "seg", 0.0);
            set(p, "s", 0.0);
            if p["speed"].is_null() {
                set(p, "speed", 1.2 + r() * 0.3);
            }
            for k in ["y", "yaw"] {
                if p[k].is_null() {
                    set(p, k, 0.0);
                }
            }
            for (k, src) in [("x0", "x"), ("z0", "z"), ("yaw0", "yaw")] {
                set(p, k, n(p, src));
            }
            let j = p["jersey"]
                .as_str()
                .and_then(jersey)
                .or_else(|| p["jersey"].as_u64().map(|v| v as u32))
                .unwrap_or(0xffffff);
            jerseys.push(Color::from_hex(j as f64));
            let tone = Color::from_hex(tones[(r() * tones.len() as f64) as usize] as f64);
            skin.push([tone.r / reference.r, tone.g / reference.g, tone.b / reference.b]);
        }
        let mut crew = Self { group, people, people_far, members, camera: [1e9, 0.0, 0.0], jerseys, skin };
        crew.update(model, 0.0, 0.0, host);
        crew
    }
    /// The source onBeforeRender hook captures a camera for the *next* update; coordinates are local to crew.group.
    pub fn capture_camera(&mut self, model: &mut Model, world: [f64; 3]) {
        model.graph.update_matrix_world(model.root, true);
        let p =
            Vector3::new(world[0], world[1], world[2]).apply_matrix4(&model.graph[self.group].matrix_world.invert());
        self.camera = [p.x, p.y, p.z];
    }
    pub fn update(&mut self, model: &mut Model, dt: f64, _t: f64, host: &mut dyn CrewHost) {
        let poses = step_members(&mut self.members, dt, host);
        let mut counts = [0, 0];
        for (i, p) in poses.iter().enumerate() {
            let level = if (p.x - self.camera[0]) * (p.x - self.camera[0])
                + (p.z - self.camera[2]) * (p.z - self.camera[2])
                < 25.0 * 25.0
            {
                0
            } else {
                1
            };
            let id = [self.people, self.people_far][level];
            let k = counts[level];
            counts[level] += 1;
            let q = Quaternion::from_euler(Euler::new(p.lean, p.yaw, 0.0, ngc_core::three::Order::YXZ));
            let mut mat = Matrix4::compose(Vector3::new(p.x, p.y - p.drop, p.z), q, Vector3::new(1.0, 1.0, 1.0));
            for v in &mut mat.elements {
                *v = *v as f32 as f64;
            }
            model.instances.iter_mut().find(|(obj, _)| *obj == id).unwrap().1[k] = mat;
            let col = self.jerseys[i];
            model.instance_colors.iter_mut().find(|(obj, _)| *obj == id).unwrap().1[k] =
                Color::rgb(col.r as f32 as f64, col.g as f32 as f64, col.b as f32 as f64);
            let g = &mut model.scene.meshes.get_mut(&id).unwrap().geometry;
            g.attribute_mut("aArm").unwrap().set_xyzw(k, p.arm[0], p.arm[1], p.arm[2], p.arm[3]);
            g.attribute_mut("aLeg").unwrap().set_xy(k, p.leg[0], p.leg[1]);
            g.attribute_mut("aSkin").unwrap().set_xyz(k, self.skin[i][0], self.skin[i][1], self.skin[i][2]);
        }
        for (id, count) in [(self.people, counts[0]), (self.people_far, counts[1])] {
            model.instance_counts.iter_mut().find(|(obj, _)| *obj == id).unwrap().1 = count;
        }
    }
}
