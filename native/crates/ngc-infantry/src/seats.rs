//! Native on-foot / vehicle-seat rules. Vehicles, collision, camera rendering and controls stay host-owned.
use crate::foot::{FootActor, FootCraft};
use ngc_core::three::{Quaternion, Vector3};
use serde_json::json;
pub type VehicleId = u64;
pub type SoldierId = u64;
pub type SeatId = u16;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeatProfile {
    #[default]
    Source,
    NativeSeatAccess,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeatPose {
    pub position: Vector3,
    pub rotation: Quaternion,
}
impl Default for SeatPose {
    fn default() -> Self {
        Self { position: Vector3::ZERO, rotation: Quaternion::IDENTITY }
    }
}
fn finite(v: Vector3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}
fn valid(p: SeatPose) -> bool {
    let q = p.rotation;
    finite(p.position)
        && q.x.is_finite()
        && q.y.is_finite()
        && q.z.is_finite()
        && q.w.is_finite()
        && ((q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w) - 1.0).abs() < 1e-6
}
impl SeatPose {
    pub fn compose(self, local: SeatPose) -> SeatPose {
        SeatPose {
            position: self.position.add(local.position.apply_quaternion(self.rotation)),
            rotation: self.rotation.multiply(local.rotation),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeatCapabilities {
    pub drive: bool,
    pub gun: bool,
    pub ride: bool,
    pub personal_weapon: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimArc {
    pub yaw_min: f64,
    pub yaw_max: f64,
    pub pitch_min: f64,
    pub pitch_max: f64,
}
impl AimArc {
    pub fn contains(self, yaw: f64, pitch: f64) -> bool {
        yaw.is_finite()
            && pitch.is_finite()
            && yaw >= self.yaw_min
            && yaw <= self.yaw_max
            && pitch >= self.pitch_min
            && pitch <= self.pitch_max
    }
}
#[derive(Clone, Debug)]
pub struct SeatDefinition {
    pub id: SeatId,
    pub label: String,
    /// Actor/figure root datum, explicitly authored by the vehicle; no generic seat-height correction.
    pub attach: SeatPose,
    pub eye: Vector3,
    pub entry: Vector3,
    pub exits: Vec<SeatPose>,
    pub connections: Vec<SeatId>,
    pub capabilities: SeatCapabilities,
    pub personal_arc: Option<AimArc>,
    pub entry_relative_speed_m_s: f64,
}
impl SeatDefinition {
    pub fn personal_fire(&self, yaw: f64, pitch: f64) -> bool {
        self.capabilities.personal_weapon && self.personal_arc.is_some_and(|a| a.contains(yaw, pitch))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct VehicleFrame {
    pub pose: SeatPose,
    pub linear_velocity: Vector3,
    pub angular_velocity: Vector3,
}
impl VehicleFrame {
    pub fn velocity_at(self, point: Vector3) -> Vector3 {
        self.linear_velocity.add(self.angular_velocity.cross(point.sub(self.pose.position)))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatError {
    Disabled,
    Unable,
    AlreadySeated,
    NotSeated,
    WrongVehicle,
    Unavailable,
    UnknownSeat,
    Occupied,
    OutOfReach,
    Blocked,
    NotConnected,
    Conflict,
    InvalidFrame,
}
/// Implement this on a vehicle adapter in the program/ngc-ground. IDs remain stable for its lifetime.
/// move_occupant is an atomic compare-and-move: verify the expected old seat (or absent actor), a free
/// new seat and actor uniqueness; on ANY error change neither seat. Do not emit controls here.
pub trait VehicleSeats {
    fn vehicle_id(&self) -> VehicleId;
    fn available(&self) -> bool;
    fn frame(&self) -> VehicleFrame;
    fn seats(&self) -> &[SeatDefinition];
    fn occupant(&self, seat: SeatId) -> Option<SoldierId>;
    fn can_take(&self, actor: SoldierId, seat: SeatId) -> bool;
    /// Override for motion relative to the hull, such as an articulated turret seat or hatch.
    fn point_velocity(&self, _seat: SeatId, world_point: Vector3) -> Vector3 {
        self.frame().velocity_at(world_point)
    }
    fn move_occupant(&mut self, actor: SoldierId, from: Option<SeatId>, to: Option<SeatId>) -> Result<(), SeatError>;
}
pub trait SeatWorld {
    /// True only when the actual entry/door can be seen/reached (not through a hull or wall).
    fn entry_clear(&mut self, actor: SoldierId, foot: Vector3, eye: Vector3, entry: Vector3) -> bool;
    /// Resolve actual walkable floor/capsule clearance. None leaves both seat and foot actor untouched.
    fn safe_exit(&mut self, actor: SoldierId, vehicle: VehicleId, candidate: SeatPose) -> Option<SeatPose>;
}
#[derive(Clone, Copy, Debug)]
pub struct SeatQuery {
    pub position: Vector3,
    pub eye: Vector3,
    pub forward: Vector3,
    pub velocity: Vector3,
    pub able: bool,
    pub range_m: f64,
}
#[derive(Clone, Debug)]
pub struct SeatOffer {
    pub vehicle: VehicleId,
    pub seat: SeatId,
    pub entry: Vector3,
    pub distance_m: f64,
    pub capabilities: SeatCapabilities,
}
#[derive(Clone, Copy, Debug)]
pub struct SeatAttachment {
    pub vehicle: VehicleId,
    pub seat: SeatId,
    pub pose: SeatPose,
    pub eye: Vector3,
    pub velocity: Vector3,
    pub capabilities: SeatCapabilities,
}
#[derive(Clone, Copy, Debug)]
pub struct ExitAttachment {
    pub pose: SeatPose,
    pub velocity: Vector3,
}
#[derive(Clone, Debug)]
pub struct SeatController {
    pub actor: SoldierId,
    pub profile: SeatProfile,
    attached: Option<(VehicleId, SeatId)>,
}
impl SeatController {
    pub fn new(actor: SoldierId, profile: SeatProfile) -> Self {
        Self { actor, profile, attached: None }
    }
    pub fn occupied(&self) -> Option<(VehicleId, SeatId)> {
        self.attached
    }
    fn enabled(&self) -> Result<(), SeatError> {
        if self.profile == SeatProfile::NativeSeatAccess { Ok(()) } else { Err(SeatError::Disabled) }
    }
    /// Per-frame UI query. Retain out's capacity; the warm call allocates nothing for a stable seat count.
    pub fn query_offers(
        &self,
        v: &dyn VehicleSeats,
        q: SeatQuery,
        world: &mut dyn SeatWorld,
        out: &mut Vec<SeatOffer>,
    ) {
        out.clear();
        if self.enabled().is_err() || self.attached.is_some() || !q.able || !v.available() {
            return;
        }
        let frame = v.frame();
        if !valid(frame.pose)
            || !finite(frame.linear_velocity)
            || !finite(frame.angular_velocity)
            || !finite(q.eye)
            || !finite(q.position)
            || !finite(q.forward)
            || !finite(q.velocity)
            || !q.range_m.is_finite()
            || q.range_m <= 0.0
        {
            return;
        }
        let direction = q.forward.normalize();
        if direction.length_sq() < 0.5 {
            return;
        }
        for seat in v.seats() {
            if !valid(seat.attach)
                || !finite(seat.entry)
                || !seat.capabilities.ride
                || v.occupant(seat.id).is_some()
                || !v.can_take(self.actor, seat.id)
            {
                continue;
            }
            let entry = frame.pose.position.add(seat.entry.apply_quaternion(frame.pose.rotation));
            let distance = entry.sub(q.position).length();
            let sight = entry.sub(q.eye);
            let dot = if sight.length_sq() < 1e-12 { 1.0 } else { sight.normalize().dot(direction) };
            let entry_velocity = v.point_velocity(seat.id, entry);
            if !finite(entry_velocity)
                || distance > q.range_m.min(3.0)
                || dot < 0.25
                || !seat.entry_relative_speed_m_s.is_finite()
                || seat.entry_relative_speed_m_s < 0.0
                || entry_velocity.sub(q.velocity).length() > seat.entry_relative_speed_m_s
            {
                continue;
            }
            if world.entry_clear(self.actor, q.position, q.eye, entry) {
                out.push(SeatOffer {
                    vehicle: v.vehicle_id(),
                    seat: seat.id,
                    entry,
                    distance_m: distance,
                    capabilities: seat.capabilities,
                });
            }
        }
        out.sort_unstable_by(|a, b| a.distance_m.total_cmp(&b.distance_m).then(a.seat.cmp(&b.seat)));
    }
    pub fn board(
        &mut self,
        v: &mut dyn VehicleSeats,
        seat: SeatId,
        q: SeatQuery,
        world: &mut dyn SeatWorld,
    ) -> Result<(), SeatError> {
        self.enabled()?;
        if self.attached.is_some() {
            return Err(SeatError::AlreadySeated);
        }
        if !q.able {
            return Err(SeatError::Unable);
        }
        if !v.available() {
            return Err(SeatError::Unavailable);
        }
        if !v.seats().iter().any(|s| s.id == seat) {
            return Err(SeatError::UnknownSeat);
        }
        if v.occupant(seat).is_some() {
            return Err(SeatError::Occupied);
        }
        let mut offers = vec![];
        self.query_offers(v, q, world, &mut offers);
        if !offers.iter().any(|o| o.seat == seat) {
            return Err(SeatError::OutOfReach);
        }
        v.move_occupant(self.actor, None, Some(seat))?;
        self.attached = Some((v.vehicle_id(), seat));
        Ok(())
    }
    pub fn change_seat(&mut self, v: &mut dyn VehicleSeats, to: SeatId, able: bool) -> Result<(), SeatError> {
        self.enabled()?;
        if !able {
            return Err(SeatError::Unable);
        }
        let (vehicle, from) = self.attached.ok_or(SeatError::NotSeated)?;
        if vehicle != v.vehicle_id() {
            return Err(SeatError::WrongVehicle);
        }
        if !v.available() {
            return Err(SeatError::Unavailable);
        }
        if from == to {
            return if v.occupant(from) == Some(self.actor) { Ok(()) } else { Err(SeatError::Conflict) };
        };
        let old = v.seats().iter().find(|s| s.id == from).ok_or(SeatError::UnknownSeat)?;
        if !old.connections.contains(&to) {
            return Err(SeatError::NotConnected);
        }
        if !v.seats().iter().any(|s| s.id == to) {
            return Err(SeatError::UnknownSeat);
        }
        if !v.can_take(self.actor, to) {
            return Err(SeatError::Unavailable);
        }
        v.move_occupant(self.actor, Some(from), Some(to))?;
        self.attached = Some((vehicle, to));
        Ok(())
    }
    /// Read current capabilities/attach points each frame, including a turret/seat that moves.
    pub fn attachment(&self, v: &dyn VehicleSeats) -> Result<SeatAttachment, SeatError> {
        self.enabled()?;
        let (vehicle, seat) = self.attached.ok_or(SeatError::NotSeated)?;
        if vehicle != v.vehicle_id() {
            return Err(SeatError::WrongVehicle);
        }
        if v.occupant(seat) != Some(self.actor) {
            return Err(SeatError::Conflict);
        }
        let s = v.seats().iter().find(|s| s.id == seat).ok_or(SeatError::UnknownSeat)?;
        let frame = v.frame();
        if !valid(frame.pose)
            || !valid(s.attach)
            || !finite(s.eye)
            || !finite(frame.linear_velocity)
            || !finite(frame.angular_velocity)
        {
            return Err(SeatError::InvalidFrame);
        }
        let pose = frame.pose.compose(s.attach);
        let eye = pose.position.add(s.eye.apply_quaternion(pose.rotation));
        let velocity = v.point_velocity(seat, pose.position);
        if !finite(velocity) {
            return Err(SeatError::InvalidFrame);
        }
        Ok(SeatAttachment { vehicle, seat, pose, eye, velocity, capabilities: s.capabilities })
    }
    pub fn leave(
        &mut self,
        v: &mut dyn VehicleSeats,
        world: &mut dyn SeatWorld,
        able: bool,
    ) -> Result<ExitAttachment, SeatError> {
        self.enabled()?;
        if !able {
            return Err(SeatError::Unable);
        }
        let a = self.attachment(v)?;
        let seat = v.seats().iter().find(|s| s.id == a.seat).unwrap();
        let frame = v.frame();
        let candidate = seat
            .exits
            .iter()
            .filter_map(|p| {
                let p = frame.pose.compose(*p);
                if valid(p) { world.safe_exit(self.actor, v.vehicle_id(), p).filter(|p| valid(*p)) } else { None }
            })
            .next()
            .ok_or(SeatError::Blocked)?;
        let velocity = v.point_velocity(a.seat, candidate.position);
        if !finite(velocity) {
            return Err(SeatError::InvalidFrame);
        }
        v.move_occupant(self.actor, Some(a.seat), None)?;
        self.attached = None;
        Ok(ExitAttachment { pose: candidate, velocity })
    }
    /// Commit occupancy before stopping the foot craft; a failed entry leaves foot state untouched.
    pub fn board_foot(
        &mut self,
        v: &mut dyn VehicleSeats,
        seat: SeatId,
        q: SeatQuery,
        world: &mut dyn SeatWorld,
        foot: &mut FootCraft,
        actor: &mut FootActor<'_>,
    ) -> Result<(), SeatError> {
        if !foot.present() || !foot.player_alive() {
            return Err(SeatError::Unable);
        }
        // Entry must use the current foot body even when a UI offer/camera query was retained.
        let w = &actor.walker().state;
        let q = SeatQuery {
            position: Vector3::new(
                w["x"].as_f64().unwrap_or(f64::NAN),
                w["y"].as_f64().unwrap_or(f64::NAN),
                w["z"].as_f64().unwrap_or(f64::NAN),
            ),
            ..q
        };
        self.board(v, seat, q, world)?;
        foot.exit(actor);
        Ok(())
    }
    /// A validated exit and successful occupancy release precede foot resumption. Inventory/health
    /// are retained. The host continues ordinary foot physics with the inherited point velocity.
    pub fn leave_foot(
        &mut self,
        v: &mut dyn VehicleSeats,
        world: &mut dyn SeatWorld,
        able: bool,
        foot: &mut FootCraft,
        actor: &mut FootActor<'_>,
    ) -> Result<ExitAttachment, SeatError> {
        let exit = self.leave(v, world, able)?;
        let forward = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(exit.pose.rotation);
        let yaw = ngc_core::jsmath::atan2(-forward.x, -forward.z);
        match actor {
            FootActor::Slots(s) => {
                s.walker_mut().place(exit.pose.position.x, exit.pose.position.y, exit.pose.position.z, yaw)
            }
            FootActor::Marine(m) => {
                m.place(exit.pose.position.x, exit.pose.position.y, exit.pose.position.z, yaw);
                m.spawned(false);
            }
        }
        let w = &mut actor.walker_mut().state;
        w["stance"] = json!("stand");
        w["eye"] = crate::footsim::soldier_parameters()["EYE"]["stand"].clone();
        w["tall"] = crate::footsim::soldier_parameters()["TALL"]["stand"].clone();
        w["pitch"] = json!(0);
        w["vx"] = json!(exit.velocity.x);
        w["vy"] = json!(exit.velocity.y);
        w["vz"] = json!(exit.velocity.z);
        foot.state["exists"] = json!(true);
        foot.state["alive"] = json!(true);
        foot.state["deadT"] = json!(0);
        foot.state["stance"] = json!("stand");
        Ok(exit)
    }
}
