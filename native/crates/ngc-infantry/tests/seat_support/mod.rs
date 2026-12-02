#![allow(dead_code)]
use ngc_core::three::{Quaternion, Vector3};
use ngc_infantry::seats::*;
use std::collections::BTreeMap;
pub struct Vehicle {
    pub id: u64,
    pub seats: Vec<SeatDefinition>,
    pub people: BTreeMap<SeatId, SoldierId>,
    pub frame: VehicleFrame,
    pub alive: bool,
    pub locked: bool,
    pub reject_commit: bool,
    pub local_velocity: Vector3,
}
impl Default for Vehicle {
    fn default() -> Self {
        Self {
            id: 7,
            seats: (0..3)
                .map(|id| SeatDefinition {
                    id,
                    label: format!("Seat {id}"),
                    attach: SeatPose {
                        position: Vector3::new(id as f64 * 0.2, 0.5, 0.0),
                        rotation: Quaternion::IDENTITY,
                    },
                    eye: Vector3::new(0.0, 1.0, 0.0),
                    entry: Vector3::new(id as f64 * 0.2, 1.0, 0.5),
                    exits: vec![
                        SeatPose { position: Vector3::new(2.0, 0.0, 0.5), rotation: Quaternion::IDENTITY },
                        SeatPose { position: Vector3::new(-2.0, 0.0, 0.5), rotation: Quaternion::IDENTITY },
                    ],
                    connections: (0..3).filter(|to| *to != id).collect(),
                    capabilities: SeatCapabilities {
                        drive: id == 0,
                        gun: id == 1,
                        ride: true,
                        personal_weapon: id == 2,
                    },
                    personal_arc: Some(AimArc { yaw_min: -0.8, yaw_max: 0.8, pitch_min: -0.3, pitch_max: 0.4 }),
                    entry_relative_speed_m_s: 2.5,
                })
                .collect(),
            people: BTreeMap::new(),
            frame: VehicleFrame {
                pose: SeatPose::default(),
                linear_velocity: Vector3::ZERO,
                angular_velocity: Vector3::ZERO,
            },
            alive: true,
            locked: false,
            reject_commit: false,
            local_velocity: Vector3::ZERO,
        }
    }
}
impl VehicleSeats for Vehicle {
    fn point_velocity(&self, _: SeatId, point: Vector3) -> Vector3 {
        self.frame.velocity_at(point).add(self.local_velocity.apply_quaternion(self.frame.pose.rotation))
    }
    fn vehicle_id(&self) -> u64 {
        self.id
    }
    fn available(&self) -> bool {
        self.alive
    }
    fn frame(&self) -> VehicleFrame {
        self.frame
    }
    fn seats(&self) -> &[SeatDefinition] {
        &self.seats
    }
    fn occupant(&self, seat: SeatId) -> Option<SoldierId> {
        self.people.get(&seat).copied()
    }
    fn can_take(&self, _: SoldierId, _: SeatId) -> bool {
        !self.locked
    }
    fn move_occupant(&mut self, actor: SoldierId, from: Option<SeatId>, to: Option<SeatId>) -> Result<(), SeatError> {
        if self.reject_commit {
            return Err(SeatError::Conflict);
        }
        if from.map(|s| self.occupant(s)) != from.map(|_| Some(actor))
            || from.is_none() && self.people.values().any(|a| *a == actor)
        {
            return Err(SeatError::Conflict);
        }
        if let Some(s) = to {
            if self.occupant(s).is_some() {
                return Err(SeatError::Occupied);
            }
        }
        if let Some(s) = from {
            self.people.remove(&s);
        }
        if let Some(s) = to {
            self.people.insert(s, actor);
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct World {
    pub entry_blocked: bool,
    pub exit_blocked: bool,
    pub first_exit_blocked: bool,
    pub rays: usize,
    pub exits: usize,
}
impl SeatWorld for World {
    fn entry_clear(&mut self, _: SoldierId, _: Vector3, _: Vector3, _: Vector3) -> bool {
        self.rays += 1;
        !self.entry_blocked
    }
    fn safe_exit(&mut self, _: SoldierId, _: VehicleId, p: SeatPose) -> Option<SeatPose> {
        self.exits += 1;
        if self.exit_blocked || self.first_exit_blocked && p.position.x > 0.0 { None } else { Some(p) }
    }
}
pub fn query() -> SeatQuery {
    SeatQuery {
        position: Vector3::new(0.0, 0.0, 2.0),
        eye: Vector3::new(0.0, 1.6, 2.0),
        forward: Vector3::new(0.0, -0.2, -1.0),
        velocity: Vector3::ZERO,
        able: true,
        range_m: 3.0,
    }
}
