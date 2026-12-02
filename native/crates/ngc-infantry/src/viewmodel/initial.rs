use super::*;
use crate::{handposes::hand_socket, rifleman::Rifleman, weaponmodels::WeaponParts};
use ngc_core::three::{Euler, Order};
use ngc_geo::Model;

/// The fresh FIG viewmodel's fitted arm/weapon assembly at dt=0, before any action,
/// swap or presentation event. Retains real surfaces and morph targets as Model data.
/// PlacementState and ActionState can step this live rig. Retained weapon/effect hosting is separate.
pub struct InitialView {
    pub model: Model,
    pub arms: [Arm; 2],
    pub hands: [FittedHand; 2],
    pub weapon: WeaponParts,
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
impl InitialView {
    pub fn new(r: &Rifleman, surfaces: &mut HandSurfaces) -> Self {
        let carrier = r.carrier().expect("fresh view requires a carrier");
        let w = r.cur().unwrap();
        assert!(w.state["act"].is_null() && r.state["swap"].is_null());
        assert!(r.state["events"].as_array().is_none_or(Vec::is_empty));
        let s = &r.soldier.state;
        let gl = r.state["glMode"] == true && carrier.gl.is_some();
        let cls = if gl { "gl" } else { carrier.def()["cls"].as_str().unwrap() };
        let key = carrier.state["key"].as_str().unwrap();
        let mut model = Model::new();
        let root = model.root;
        let mut hs = Vec::new();
        let mut arms = Vec::new();
        for side in ["L", "R"] {
            let (upper, _) = add_segment(&mut model, root, 0.31, 0.052, 0.045, side, false, false);
            let (forearm, _) = add_segment(&mut model, root, 0.28, 0.045, 0.036, side, side == "L", true);
            let hand = FittedHand::add(&mut model, root, side, surfaces);
            arms.push(Arm {
                upper,
                forearm,
                hand: hand.group,
                shoulder: if side == "L" { Vector3::new(-0.19, -0.25, 0.14) } else { Vector3::new(0.19, -0.24, 0.16) },
                pole: if side == "L" { Vector3::new(-0.35, -1.0, 0.1) } else { Vector3::new(0.7, -1.0, 0.3) },
                side: side.into(),
            });
            hs.push(hand);
        }
        let mut weapon = crate::weaponmodels::add_weapon_model(
            &mut model,
            root,
            if key == "M16A1" && carrier.gl.is_some() { "M16A1/M203" } else { key },
            &serde_json::json!({"detail":"high"}),
        );
        let hip = match cls {
            "gl" => [0.09, -0.085, -0.27, 0.04, 0.08, -0.1],
            "mg" => [0.14, -0.16, -0.22, 0.05, 0.06, 0.0],
            "pistol" => [0.06, -0.15, -0.36, 0.0, 0.035, 0.0],
            "law" => [0.11, -0.03, -0.03, 0.0, 0.03, 0.0],
            _ => [0.115, -0.13, -0.2, 0.02, 0.06, 0.0],
        };
        let prone_hip = match cls {
            "gl" | "rifle" => [0.07, -0.085, -0.15, 0.0, 0.04, 0.0],
            "mg" => [0.08, -0.12, -0.16, 0.0, 0.03, 0.0],
            "pistol" => [0.05, -0.12, -0.36, 0.0, 0.03, 0.0],
            "law" => [0.1, -0.03, -0.03, 0.0, 0.03, 0.0],
            _ => [0.07, -0.085, -0.15, 0.0, 0.04, 0.0],
        };
        let sprint = match cls {
            "mg" => [0.1, -0.32, -0.2, 0.3, 1.0, -0.5],
            "pistol" => [0.12, -0.3, -0.22, -1.0, 0.1, 0.0],
            "law" => [0.16, -0.12, 0.02, 0.15, 0.1, 0.05],
            _ => [0.03, -0.24, -0.26, 0.45, 0.95, -0.55],
        };
        let ads = n(s, "ads");
        let ads_e = ads * ads * (3.0 - 2.0 * ads);
        let prone = lerp(
            if s["stanceFrom"] == "prone" { 1.0 } else { 0.0 },
            if s["stanceTo"] == "prone" { 1.0 } else { 0.0 },
            crate::animation::ease_pose(n(s, "stanceT")),
        );
        let low = crate::animation::ease_pose(n(s, "lower"));
        let er = n(&weapon.sight, "eyeRelief");
        let mut ap = [0.0, 0.0, -er, 0.0, 0.0, 0.0];
        if gl && !weapon.sight["quad"].is_null() {
            ap = [
                -n_index(&weapon.sight["quad"]["rear"], 0),
                -n_index(&weapon.sight["quad"]["rear"], 1),
                -er - 0.02,
                w.sight_elevation(None),
                0.0,
                0.0,
            ];
        }
        let mut p = [0.0; 6];
        for i in 0..6 {
            p[i] = lerp(lerp(lerp(hip[i], prone_hip[i], prone), ap[i], ads_e), sprint[i], low);
        }
        p[1] += ngc_core::jsmath::sin(n(s, "breathPhase")) * 0.0012 * (1.0 - ads_e) * (0.5 + n(s, "breathDepth"));
        let a = n(s, "aimYaw") - n(s, "camYaw");
        let tau = std::f64::consts::TAU;
        p[4] += ((a + std::f64::consts::PI) % tau + tau) % tau - std::f64::consts::PI;
        p[3] += n(s, "aimPitch") - n(s, "camPitch");
        p[5] += n(s, "lean") * 0.05 * (1.0 - ads_e);
        let pos = Vector3::new(p[0], p[1], p[2]);
        let q = Quaternion::from_euler(Euler::new(p[3], p[4], p[5], Order::YXZ))
            .multiply(Quaternion::from_euler(Euler::new(0.0, 0.0, 0.0, Order::YXZ)));
        model.graph[weapon.group].position = pos;
        model.graph[weapon.group].set_quaternion(q);
        let locked = w.state["bolt"] == "locked" || w.state["bolt"] == "back";
        let cs = &carrier.state;
        let ws = serde_json::json!({"charge":0,"bolt":if locked {1} else {0},"locked":w.state["bolt"]=="locked","dustCover":n(&w.state,"roundsFired")>0.0||locked,
            "fa":0,"selector":cs["mode"],"trigger":if r.state["_trig"]==true {1} else {0},"mag":if cs["mag"].is_null(){"none"}else{"in"},"magOffset":null,
            "glOpen":if carrier.gl.as_ref().is_some_and(|g|g.state["bolt"]=="open"){1}else{0},"quad":carrier.gl.as_ref().map_or(0.0,|g|g.sight_elevation(None)),"quadUp":gl||ads<0.5,
            "cover":0,"leaf":if key=="M60"&&n(cs,"sight")>0.0{1}else{0},"leafSlide":if key=="M60"{ngc_core::jsmath::max(0.0,n(cs,"sight")-1.0)*0.0035}else{0.0},
            "bipod":if s["bipod"]==true{1}else{0},"handle":if ads>0.3{0}else{1},"heat":cs["barrel"]["temp"].as_f64().unwrap_or(20.0),"barrelOff":null,"barrelVisible":true,
            "beltRounds":if key=="M60"{ngc_core::jsmath::min(12.0,n(&cs["mag"],"rounds"))}else{0.0},"time":0,"beltSwing":0.3+n(s,"speed")*0.3,
            "law":if cs["law"]=="closed"{0}else{1},"lawSights":if cs["law"]=="closed"{0}else{1},"armed":cs["law"]=="armed",
            "slide":if cs["bolt"]=="locked"{1}else{0},"hammer":if cs["chamber"].is_null(){0}else{1}});
        weapon.set_state(&mut model, &ws);
        model.update_matrix_world();
        let def_l = if gl {
            "magGrip"
        } else if cls == "mg" && (s["bipod"] == true || s["stance"] == "prone") {
            "stockTop"
        } else {
            "fore"
        };
        let def_r = if gl { "glTrigger" } else { "grip" };
        for i in 0..2 {
            let side = if i == 0 { "L" } else { "R" };
            let anchor = if i == 0 { def_l } else { def_r };
            let socket = hand_socket(&weapon.key, side, anchor, weapon.part("glBarrel").is_some());
            hs[i].fit(
                &mut model,
                surfaces,
                socket.map_or(if i == 0 { 0.024 } else { 0.017 }, |s| s.grip_r),
                socket.map_or(i == 1, |s| s.trigger),
                socket.map_or("wrap", |s| s.thumb),
            );
            hs[i].set_rail(&mut model, 0.0);
            let mut hp = weapon.anchor(anchor);
            if let Some(socket) = socket {
                hp = hp.add(Vector3::new(socket.offset[0], socket.offset[1], socket.offset[2]));
            }
            hp = hp.apply_quaternion(q).add(pos);
            let rotation = socket.map_or_else(
                || {
                    let x = match anchor {
                        "fore" if cls == "pistol" => -0.3,
                        "fore" | "stockTop" => std::f64::consts::FRAC_PI_2,
                        "glTrigger" => -0.2,
                        "grip" => -0.3,
                        _ => 0.0,
                    };
                    Quaternion::from_euler(Euler::xyz(
                        x,
                        0.0,
                        if anchor == "stockTop" { std::f64::consts::PI * if i == 0 { -1.0 } else { 1.0 } } else { 0.0 },
                    ))
                },
                |s| s.rotation,
            );
            let mut hq = q.multiply(rotation);
            hp = hp.lerp(hp, 0.0);
            hq = hq.slerp(hq, 0.0).multiply(Quaternion::from_euler(Euler::xyz(0.0, 0.0, 0.0)));
            model.graph[hs[i].group].position = hp;
            model.graph[hs[i].group].set_quaternion(hq);
            hs[i].set_pose(&mut model, 0.04, if i == 1 { 0.82 } else { 0.04 });
            model.graph[hs[i].group].update_matrix();
            let wrist = hs[i].pose.wrist.apply_matrix4(&model.graph[hs[i].group].matrix);
            solve_arm(&mut model, &arms[i], wrist, false);
        }
        model.update_matrix_world();
        Self { model, arms: arms.try_into().unwrap(), hands: hs.try_into().ok().unwrap(), weapon }
    }
}
fn n_index(v: &Value, i: usize) -> f64 {
    v[i].as_f64().unwrap_or(0.0)
}
