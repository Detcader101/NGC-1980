//! Complete source marineGeometry assembly and the cached absolute eyelid target.
use super::*;
fn text(v: &Value) -> &str {
    v.as_str().filter(|s| !s.is_empty()).unwrap_or("")
}
pub(super) fn geometry_key(o: &Value) -> String {
    let left = o["gripProfiles"]["L"].as_str().filter(|s| !s.is_empty());
    let right = o["gripProfiles"]["R"].as_str().filter(|s| !s.is_empty());
    crate::handkit::tp_grip_frame(left);
    crate::handkit::tp_grip_frame(right);
    let build = m::round(m::max(0.0, m::min(1.0, o["build"].as_f64().unwrap_or(0.5))) * 2.0) / 2.0;
    let mut parts = vec![
        json!("marine"),
        o["lod"].clone(),
        json!(o["face"].as_u64().unwrap_or(0) % 5),
        o["sleeves"].clone(),
        json!(o["vest"] == true),
        json!(o["helmet"] != false),
        json!(o["pack"] == true),
        json!(o["frags"] != 0),
        json!(o["camo"] == "og107"),
        json!(if text(&o["hands"]).is_empty() { "grip" } else { text(&o["hands"]) }),
        json!(build),
    ];
    if o["hands"] != "open" && (left.is_some() || right.is_some()) {
        parts.extend([json!(left), json!(right)]);
    }
    serde_json::to_string(&parts).unwrap()
}
impl HumanFigures {
    pub(super) fn surface_cached(
        &mut self,
        key: String,
        make: impl FnOnce() -> SdfKit,
        h: f64,
        opts: sdfmesh::MeshOptions,
        target: Option<usize>,
    ) -> Surface {
        if let Some(s) = self.surfaces.get(&key) {
            return s.clone();
        }
        let mut s = make().mesh(h, &opts).unwrap();
        if let Some(target) = target {
            s = simplify_surface(&s, target, None);
        }
        self.surfaces.insert(key, s.clone());
        s
    }
    /// Source marineGeometry(o), including all default gear, hand profiles, source LOD budgets and skin arrays.
    pub fn marine_geometry(&mut self, o: &Value) -> BufferGeometry {
        let key = geometry_key(o);
        if let Some(g) = self.geometries.get(&key) {
            return g.clone();
        }
        let lod = if text(&o["lod"]).is_empty() { "near" } else { text(&o["lod"]) };
        let l = &data()["LODS"][lod];
        let hq = l["hq"] == true;
        let helmet = o["helmet"] != false;
        let vest = o["vest"] == true;
        let build = m::round(m::max(0.0, m::min(1.0, o["build"].as_f64().unwrap_or(0.5))) * 2.0) / 2.0;
        let mut b = FigBuilder::new();
        let target = match lod {
            "hero" => Some(11000),
            "near" => Some(3500),
            "crew" => Some(2800),
            _ => None,
        };
        let body_key = format!(
            "body|{lod}|{}|{vest}|{}|{}",
            o["sleeves"].as_str().unwrap_or("undefined"),
            o["camo"] == "og107",
            ngc_core::jsutil::js_num_str(build)
        );
        let body = self.surface_cached(
            body_key,
            || body_sdf(&json!({"sleeves":o["sleeves"],"vest":vest,"camo":o["camo"],"build":build})),
            n(l, "body"),
            Default::default(),
            target,
        );
        b.add_surface(Some(&body));
        if vest {
            let s = self.surface_cached(
                format!("vest|{lod}"),
                vest_sdf,
                n(l, "vest"),
                Default::default(),
                match lod {
                    "hero" => Some(3000),
                    "near" | "crew" => Some(1000),
                    _ => None,
                },
            );
            b.add_surface(Some(&s));
        }
        gear::clothing(&mut b, "utility", vest, lod);
        let face = o["face"].as_u64().unwrap_or(0) as usize;
        b.add_surface(Some(&self.head_surface_for(face, lod, if helmet { Some(0.165) } else { None })));
        if helmet {
            let cy = at("head", [0.0, 0.119, 0.0])[1];
            let s = self.surface_cached(
                format!("helmet|{lod}"),
                helmet_sdf,
                n(l, "helmet"),
                sdfmesh::MeshOptions {
                    clip_fn: Some(Rc::new(move |_, y, _| cy - y)),
                    paint: Some(gear::helmet_paint()),
                    ..Default::default()
                },
                match lod {
                    "hero" => Some(1800),
                    "near" => Some(900),
                    "crew" => Some(700),
                    _ => None,
                },
            );
            b.add_surface(Some(&s));
        }
        let hands = if text(&o["hands"]).is_empty() { "grip" } else { text(&o["hands"]) };
        for sd in ["L", "R"] {
            let profile = if hands == "open" { None } else { o["gripProfiles"][sd].as_str().filter(|s| !s.is_empty()) };
            b.add_surface(Some(&self.hand_surface(sd, hands, n(l, "hand"), None, profile)));
        }
        if hq {
            add_eyes(&mut b, face, lod == "hero");
        }
        for part in gear::gear_kits(o, hq) {
            b.add_kit(
                &part.kit,
                part.channels,
                &part.skin,
                Some(&Matrix4::make_translation(part.offset[0], part.offset[1], part.offset[2])),
            );
        }
        if helmet {
            b.add_kit(
                &gear::helmet_kit(hq),
                Channels { rough: 0.7, ..Default::default() },
                &"head".into(),
                Some(&bind("head")),
            );
        }
        if o["sleeves"] == "rolled" && hq {
            b.add_kit(
                &gear::watch_kit(),
                Channels { rough: 0.5, ..Default::default() },
                &"forearmL".into(),
                Some(&bind("forearmL")),
            );
        }
        self.source_uuid_draws += b.source_geometry_draws();
        let g = b.geometry();
        if hq {
            let p = g.position();
            let mut closed = p.clone();
            let h = at("head", [0.0; 3]);
            for i in 0..p.count() {
                let x = p.get_x(i) - h[0];
                let y = p.get_y(i) - h[1];
                let z = p.get_z(i) - h[2];
                let u = (x.abs() - 0.0324).abs() / 0.019;
                let v = (y - 0.098).abs() / 0.018;
                if u >= 1.0 || v >= 1.0 || z > -0.075 {
                    continue;
                }
                let t = m::max(0.0, m::min(1.0, (m::max(u, v) - 0.7) / (1.0 - 0.7)));
                let edge = 1.0 - t * t * (3.0 - 2.0 * t);
                closed.set_component(i, 1, p.get_y(i) + (0.096 - y) * 0.95 * edge);
            }
            self.morph_targets.insert(key.clone(), closed);
        }
        self.geometries.insert(key, g.clone());
        g
    }
    pub fn marine_lids(&mut self, o: &Value) -> Option<ngc_geo::BufferAttribute> {
        self.marine_geometry(o);
        self.morph_targets.get(&geometry_key(o)).cloned()
    }
}
