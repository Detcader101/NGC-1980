mod seat_support;
use ngc_core::three::{Quaternion, Vector3};
use ngc_infantry::{
    foot::{FootActor, FootCraft, FootSlots},
    footsim::Walker,
    seats::*,
};
use seat_support::*;
use serde_json::json;
#[test]
fn source_disabled_and_offers_require_visible_close_reachable_empty_seats() {
    let mut v = Vehicle::default();
    let mut w = World::default();
    let mut offers = vec![];
    let mut disabled = SeatController::new(1, SeatProfile::default());
    disabled.query_offers(&v, query(), &mut w, &mut offers);
    assert!(offers.is_empty());
    assert_eq!(disabled.board(&mut v, 0, query(), &mut w), Err(SeatError::Disabled));
    let c = SeatController::new(1, SeatProfile::NativeSeatAccess);
    c.query_offers(&v, query(), &mut w, &mut offers);
    assert_eq!(offers.len(), 3);
    assert_eq!(offers[0].seat, 0);
    for q in [
        SeatQuery { able: false, ..query() },
        SeatQuery { position: Vector3::new(0.0, 0.0, 10.0), ..query() },
        SeatQuery { forward: Vector3::Z, ..query() },
        SeatQuery { position: Vector3::new(f64::NAN, 0.0, 0.0), ..query() },
    ] {
        c.query_offers(&v, q, &mut w, &mut offers);
        assert!(offers.is_empty());
    }
    w.entry_blocked = true;
    c.query_offers(&v, query(), &mut w, &mut offers);
    assert!(offers.is_empty());
    w.entry_blocked = false;
    v.locked = true;
    c.query_offers(&v, query(), &mut w, &mut offers);
    assert!(offers.is_empty());
    v.locked = false;
    v.frame.linear_velocity = Vector3::new(10.0, 0.0, 0.0);
    c.query_offers(&v, query(), &mut w, &mut offers);
    assert!(offers.is_empty());
    c.query_offers(&v, SeatQuery { velocity: v.frame.linear_velocity, ..query() }, &mut w, &mut offers);
    assert_eq!(offers.len(), 3);
}
#[test]
fn occupancy_commit_conflicts_never_drop_old_seat_or_duplicate_a_soldier() {
    let mut v = Vehicle::default();
    let mut w = World::default();
    let mut a = SeatController::new(1, SeatProfile::NativeSeatAccess);
    let mut b = SeatController::new(2, SeatProfile::NativeSeatAccess);
    a.board(&mut v, 0, query(), &mut w).unwrap();
    assert_eq!(b.board(&mut v, 0, query(), &mut w), Err(SeatError::Occupied));
    b.board(&mut v, 1, query(), &mut w).unwrap();
    assert_eq!(a.change_seat(&mut v, 1, true), Err(SeatError::Occupied));
    assert_eq!(a.occupied(), Some((7, 0)));
    assert_eq!(v.people.len(), 2);
    v.reject_commit = true;
    assert_eq!(a.change_seat(&mut v, 2, true), Err(SeatError::Conflict));
    assert_eq!(v.people.get(&0), Some(&1));
    assert_eq!(a.occupied(), Some((7, 0)));
    v.reject_commit = false;
    a.change_seat(&mut v, 2, true).unwrap();
    assert!(!v.people.contains_key(&0));
    assert_eq!(v.people.get(&2), Some(&1));
    assert!(a.attachment(&v).unwrap().capabilities.personal_weapon);
    assert!(!a.attachment(&v).unwrap().capabilities.drive);
    assert!(v.seats[2].personal_fire(0.3, 0.2));
    assert!(!v.seats[2].personal_fire(2.0, 0.2));
    assert!(!v.seats[0].personal_fire(0.0, 0.0));
    v.seats[2].connections.clear();
    assert_eq!(a.change_seat(&mut v, 0, true), Err(SeatError::NotConnected));
}
#[test]
fn moving_attachment_uses_live_seat_frame_and_point_velocity_at_all_frame_rates() {
    let mut v = Vehicle::default();
    let mut w = World::default();
    let mut c = SeatController::new(1, SeatProfile::NativeSeatAccess);
    c.board(&mut v, 1, query(), &mut w).unwrap();
    for fps in [60, 150, 360] {
        for i in 0..fps {
            let t = i as f64 / fps as f64;
            v.frame.pose = SeatPose {
                position: Vector3::new(17.0 + t, 3.0, -25.0),
                rotation: Quaternion::from_axis_angle(Vector3::Y, t),
            };
            v.frame.linear_velocity = Vector3::X;
            v.frame.angular_velocity = Vector3::Y;
            v.seats[1].attach.position.z = t;
            v.local_velocity = Vector3::Z;
            let a = c.attachment(&v).unwrap();
            let expected = v.frame.pose.compose(v.seats[1].attach);
            assert!(a.pose.position.sub(expected.position).length() < 1e-12);
            assert_eq!(a.pose.rotation, expected.rotation);
            assert!(
                a.velocity
                    .sub(
                        Vector3::X
                            .add(Vector3::Y.cross(expected.position.sub(v.frame.pose.position)))
                            .add(Vector3::Z.apply_quaternion(v.frame.pose.rotation))
                    )
                    .length()
                    < 1e-12
            );
            assert!(a.capabilities.gun && !a.capabilities.drive);
        }
    }
    let before = c.occupied();
    w.exit_blocked = true;
    assert_eq!(c.leave(&mut v, &mut w, true).unwrap_err(), SeatError::Blocked);
    assert_eq!(c.occupied(), before);
    assert_eq!(v.people.get(&1), Some(&1));
    v.frame.pose = SeatPose::default();
    w.exit_blocked = false;
    w.first_exit_blocked = true;
    let exit = c.leave(&mut v, &mut w, true).unwrap();
    assert_eq!(exit.pose.position.x, -2.0);
    assert_eq!(exit.velocity, v.point_velocity(1, exit.pose.position));
    assert!(c.occupied().is_none() && v.people.is_empty());
}
struct Slots {
    walker: Walker,
    exited: usize,
    reset: usize,
}
impl FootSlots for Slots {
    fn walker(&self) -> &Walker {
        &self.walker
    }
    fn walker_mut(&mut self) -> &mut Walker {
        &mut self.walker
    }
    fn exit(&mut self) {
        self.exited += 1;
    }
    fn inventory_reset(&mut self) {
        self.reset += 1;
    }
}
#[test]
fn foot_handoff_commits_in_order_retains_inventory_and_resumes_with_vehicle_velocity() {
    let mut v = Vehicle::default();
    let mut w = World::default();
    let mut c = SeatController::new(1, SeatProfile::NativeSeatAccess);
    let mut foot = FootCraft::default();
    foot.state["exists"] = json!(true);
    let mut slots = Slots { walker: Walker::new(&json!({})), exited: 0, reset: 0 };
    slots.walker.place(0.0, 0.0, 50.0, 0.0);
    assert_eq!(
        c.board_foot(&mut v, 0, query(), &mut w, &mut foot, &mut FootActor::Slots(&mut slots)),
        Err(SeatError::OutOfReach),
        "stale near-seat UI position cannot move a distant foot actor"
    );
    assert!(foot.present() && v.people.is_empty());
    slots.walker.place(0.0, 0.0, 2.0, 0.0);
    v.reject_commit = true;
    assert_eq!(
        c.board_foot(&mut v, 0, query(), &mut w, &mut foot, &mut FootActor::Slots(&mut slots)),
        Err(SeatError::Conflict)
    );
    assert!(foot.present());
    assert_eq!(slots.exited, 0);
    v.reject_commit = false;
    c.board_foot(&mut v, 0, query(), &mut w, &mut foot, &mut FootActor::Slots(&mut slots)).unwrap();
    assert!(!foot.present());
    assert_eq!(slots.exited, 1);
    w.exit_blocked = true;
    assert_eq!(
        c.leave_foot(&mut v, &mut w, true, &mut foot, &mut FootActor::Slots(&mut slots)).unwrap_err(),
        SeatError::Blocked
    );
    assert!(!foot.present());
    w.exit_blocked = false;
    v.frame.linear_velocity = Vector3::new(2.0, 0.0, 0.0);
    let exit = c.leave_foot(&mut v, &mut w, true, &mut foot, &mut FootActor::Slots(&mut slots)).unwrap();
    assert!(foot.present());
    assert_eq!(slots.reset, 0);
    assert_eq!(slots.walker.state["x"], exit.pose.position.x);
    assert_eq!(slots.walker.state["vx"], 2.0);
}

#[test]
fn vehicle_figure_uses_the_explicit_attachment_datum_and_reuses_the_prepared_seat() {
    use ngc_infantry::{figures::FigureLibrary, humanfig::HumanFigures, vehiclefig};
    let mut v = Vehicle::default();
    let mut world = World::default();
    let mut c = SeatController::new(1, SeatProfile::NativeSeatAccess);
    c.board(&mut v, 0, query(), &mut world).unwrap();
    v.frame.pose.position = Vector3::new(17.0, 8.0, -25.0);
    v.frame.pose.rotation = Quaternion::from_axis_angle(Vector3::Y, 1.3);
    let attach = c.attachment(&v).unwrap();
    let mut lib = FigureLibrary::default();
    let mut figures = HumanFigures::default();
    let mut f = lib.build_marine(0, 1.0, &mut figures);
    vehiclefig::place_native_seated(&mut f, &attach, &mut figures, &mut || 0.5);
    assert_eq!(f.model.graph[f.model.root].position, attach.pose.position);
    assert_eq!(f.model.graph[f.model.root].quaternion(), attach.pose.rotation);
    let generation = f.model.graph.topology_generation();
    vehiclefig::place_native_seated(&mut f, &attach, &mut figures, &mut || 0.5);
    assert_eq!(f.model.graph.topology_generation(), generation);
    assert!(f.model.graph[f.seated.unwrap()].visible);
}
