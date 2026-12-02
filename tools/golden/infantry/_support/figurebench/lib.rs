//! Read-only model integration: the actual Huey crew placeholders gain source meshes without an extra object.
#[cfg(test)]
mod tests {
    use ngc_infantry::{crewfig::attach_helo_pilot, humanfig::HumanFigures};
    use ngc_models_air::{
        hueyhifi::build_huey_hifi,
        hueymodel::{HUEY, build_huey_classic},
    };
    #[test]
    fn actual_hifi_startup_pilots() {
        let mut h = build_huey_hifi(&HUEY);
        let mut figures = HumanFigures::new();
        let before = h.model.graph.subtree(h.model.root);
        let slots = h
            .parts
            .crew
            .iter()
            .filter(|s| h.model.graph[s.obj].name == "pilot")
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(slots.len(), 2);
        for slot in slots {
            let old = h.model.graph[slot.obj].clone();
            assert!(!h.model.scene.meshes.contains_key(&slot.obj));
            attach_helo_pilot(&mut h.model, slot.obj, slot.seed, &mut figures);
            let now = &h.model.graph[slot.obj];
            assert_eq!(now.name, old.name);
            assert_eq!(now.position, old.position);
            assert_eq!(now.rotation(), old.rotation());
            assert_eq!(now.parent(), old.parent());
            let mesh = &h.model.scene.meshes[&slot.obj];
            assert!(mesh.geometry.index.as_ref().unwrap().count() > 0);
            assert!(mesh.geometry.has_attribute("aFig") && mesh.geometry.has_attribute("aRM"));
            assert!(!mesh.geometry.has_attribute("skinWeight"));
        }
        assert_eq!(h.model.graph.subtree(h.model.root), before);
        let material = h
            .model
            .materials
            .iter()
            .filter(|m| m.name == "RKfig/person")
            .count();
        assert_eq!(material, 1);
        println!(
            "actual HueyParts::crew: two pilots populated; original object count/order/transforms and shared material retained"
        );
    }
    #[test]
    fn actual_classic_startup_pilots() {
        let mut h = build_huey_classic();
        let mut figures = HumanFigures::new();
        let before = h.model.graph.subtree(h.model.root);
        let slots = h
            .parts
            .crew
            .iter()
            .filter(|s| h.model.graph[s.obj].name == "pilot")
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(slots.len(), 2);
        for s in slots {
            attach_helo_pilot(&mut h.model, s.obj, s.seed, &mut figures);
        }
        assert_eq!(h.model.graph.subtree(h.model.root), before);
        println!("actual classic crew slots: two source pilots populated in place");
    }

    #[test]
    fn actual_huey_cockpit_figure_parts() {
        use ngc_infantry::crewfig::{attach_huey_glove, attach_huey_sleeve};
        let mut cockpit = ngc_models_air::hueycockpit::build_huey_cockpit();
        let before = cockpit.model.graph.subtree(cockpit.model.root);
        let slots = cockpit.figure_parts.clone();
        let mut sleeves = 0;
        let mut gloves = 0;
        let mut glove_material = None;
        for part in slots {
            let old = cockpit.model.graph[part.obj].clone();
            assert!(!cockpit.model.scene.meshes.contains_key(&part.obj));
            match part.kind {
                "sleeve" => {
                    attach_huey_sleeve(
                        &mut cockpit.model,
                        part.obj,
                        part.material.as_ref().unwrap(),
                    );
                    sleeves += 1;
                }
                "glove" => {
                    attach_huey_glove(
                        &mut cockpit.model,
                        part.obj,
                        part.side,
                        part.grip_r,
                        part.trigger,
                    );
                    gloves += 1;
                }
                other => panic!("unported figure part {other}"),
            }
            let now = &cockpit.model.graph[part.obj];
            assert_eq!(now.position, old.position);
            assert_eq!(now.rotation(), old.rotation());
            assert_eq!(now.scale, old.scale);
            assert_eq!(now.parent(), old.parent());
            let mesh = &cockpit.model.scene.meshes[&part.obj];
            if part.kind == "glove" {
                if let Some(old) = &glove_material {
                    assert_eq!(&mesh.material, old);
                } else {
                    glove_material = Some(mesh.material.clone());
                }
                assert!(mesh.geometry.has_attribute("aFig") && mesh.geometry.has_attribute("aRM"));
            }
        }
        assert_eq!(sleeves, 6);
        assert_eq!(gloves, 2);
        assert_eq!(cockpit.model.graph.subtree(cockpit.model.root), before);
        println!(
            "actual HueyCockpit::figure_parts: six sleeves and two gloves populated in place; transforms/material sharing retained"
        );
    }

    #[test]
    fn actual_albatross_deck_crew() {
        use ngc_infantry::deckcrew::{CrewHost,DeckCrew};
        use serde_json::{Value,json};
        let mut a=ngc_models_naval::albatross::build_albatross(0,Default::default());
        let group=a.parts.crew.unwrap();
        let old=a.model.graph.subtree(a.model.root).iter().map(|id|(*id,a.model.graph[*id].clone())).collect::<Vec<_>>();
        let members=a.crew.iter().map(|p|{let mut v=json!({"x":p.x,"y":p.y,"z":p.z,"jersey":p.jersey});
            if let Some(yaw)=p.yaw {v["yaw"]=json!(yaw);}
            if let Some(mode)=p.mode {v["mode"]=json!(mode);}
            if p.hands {v["hands"]=json!(true);}
            if let Some(path)=&p.path {v["path"]=json!(path);}
            if let Some(speed)=p.speed {v["speed"]=json!(speed);}
            if let Some(director)=p.director {v["director"]=json!(director);}
            v}).collect::<Vec<Value>>();
        struct Host([f64;4]); impl CrewHost for Host {fn seat(&mut self,_i:usize)->[f64;4]{self.0}}
        let mut host=Host(a.tug.seat);
        let mut figures=HumanFigures::new();
        let mut crew=DeckCrew::attach(&mut a.model,group,members,a.crew_seed,&mut figures,&mut host);
        for (id,was) in old {let now=&a.model.graph[id];assert_eq!(now.name,was.name);assert_eq!(now.parent(),was.parent());assert_eq!(now.position,was.position);assert_eq!(now.rotation(),was.rotation());assert_eq!(now.scale,was.scale);if id!=group{assert_eq!(now.children(),was.children());}}
        assert_eq!(a.model.graph[group].children(),[crew.people,crew.people_far]);
        assert_eq!(crew.members.len(),a.crew.len());
        assert_eq!(a.model.instance_counts.iter().filter(|(id,_)|*id==crew.people||*id==crew.people_far).map(|(_,n)|*n).sum::<usize>(),a.crew.len());
        for id in [crew.people,crew.people_far] {let g=&a.model.scene.meshes[&id].geometry;for attr in ["aLimb","aFig","aRM","aPaint","aArm","aLeg","aSkin"]{assert!(g.has_attribute(attr));}assert!(!g.has_attribute("skinWeight"));}
        a.tug.step(&mut a.model.graph,1.0);host.0=a.tug.seat;crew.capture_camera(&mut a.model,[0.0,0.0,0.0]);crew.update(&mut a.model,1.0,1.0,&mut host);
        let seated=crew.members.iter().find(|p|p["mode"]=="seated").unwrap();assert_eq!(seated["x"].as_f64().unwrap(),a.tug.seat[0]);assert_eq!(seated["ySeat"].as_f64().unwrap(),a.tug.seat[1]);assert_eq!(seated["z"].as_f64().unwrap(),a.tug.seat[2]);
        println!("actual Albatross::crew: {} people on the existing group, two instanced source tiers and live tug driver",crew.members.len());
    }
}
#[cfg(test)]
mod ground_driver {
    use ngc_core::{rng::Mulberry32,three::{Vector3,Quaternion}};
    use ngc_infantry::{figures::FigureLibrary,humanfig::HumanFigures,vehiclefig};
    #[test]
    fn actual_m151_driver_and_m35_passenger_figures() {
        let m=ngc_models_ground::m151model::build_m151_mesh(|_|{});
        let before=m.model.graph.subtree(m.model.root);
        let mut figures=HumanFigures::new();let mut lib=FigureLibrary::default();let mut rng=Mulberry32::new(19801110);
        let mut random=||rng.next_f64();
        for spec in [ngc_ground::wheeled::spec::m151(),ngc_ground::wheeled::spec::m35()] {
            let seats=spec.seats.iter().filter(|s|s.role=="driver"||s.role=="troop").collect::<Vec<_>>();
            assert!(!seats.is_empty());
            for seat in seats {
                let mut f=vehiclefig::uniformed_driver(&mut lib,&mut figures,&mut random);
                let local=Vector3::new(seat.at[0],seat.at[1]-0.47,seat.at[2]);
                let yaw=-seat.face.unwrap_or(0.0)*std::f64::consts::PI/2.0;
                vehiclefig::place_uniformed(&mut f,(Vector3::ZERO,Quaternion::IDENTITY),local,yaw,"seated",&mut figures,&mut random);
                f.model.update_matrix_world();
                assert_eq!(f.model.graph[f.model.root].position,local);
                let rig=f.seated.unwrap();assert!(f.model.graph[rig].visible);assert!(!f.model.graph[f.body].visible);
                assert_eq!(f.model.skins.len(),2);assert!(f.model.graph.subtree(rig).iter().any(|id|f.model.graph[*id].name=="M16A1"));
                let nodes=f.model.graph.subtree(f.model.root);
                f.pose_counted("stand",0.0,&mut figures,&mut random);f.pose_counted("seated",0.0,&mut figures,&mut random);
                assert_eq!(f.model.graph.subtree(f.model.root),nodes);
            }
        }
        assert_eq!(m.model.graph.subtree(m.model.root),before);
        println!("Actual native M151 driver and M35 driver/16 troop seat records feed the source figure factory; source exterior stays intact.");
    }
}
