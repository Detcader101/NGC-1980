# Native infantry roles and seat contract

Own game data/rules in `ngc-infantry`, beside the exact Source port. No external game's assets or code. Select `ClassProfile::NativeCombinedArms`, `SeatProfile::NativeSeatAccess` and `SpecialistProfile::NativeSpecialists` explicitly; all defaults are `Source`. No program/vehicle integration or rendered feature is implied by crate qualification. The program and `ngc-ground` own vehicles, input routing, UI, optics presentation, terrain and collision.

## Classes and real inventory

```rust
use ngc_infantry::classes::{self, Class, ClassProfile, Side};
let kit = classes::build_kit(
    ClassProfile::NativeCombinedArms, Side::One, Class::Medic, &mut inventory,
)?;
let (rifleman, bridge) = kit.attach(&options, &mut inventory, &mut item_allocator);
```

All five classes exist for both `Side::One` (1) and `Side::Two` (2). Both use the currently qualified arsenal; the program owns faction visuals. `ClassKit::root` is a real soldier container in the existing shared `Inventory` arena, with real slot parents, stable ItemIds/UIDs, magazines, cartridges and supplies. Keep this same arena/bridge with the actor. Attach once while constructing the actor. A live chamber takes one round out of the real magazine; conservation counts include that chamber. The bridge supplies inventory mass, so this route sets `kitKg=0` rather than adding the entire inventory a second time. Other Source mass rules are retained, not requalified as a new movement-weight profile.

For the existing AI/FieldCare actor, use `kit.attach_rich(&unit, &mut inventory, &mut allocator)` instead of `attach`. This constructs the actual RichMarine around the same root and its one Medical/RNG/pose ownership. `apply_unit_tags(&mut unit, &inventory)` installs canonical Source role (`doc`, `mg`, otherwise `aar`), native class tag and side, preserving issued LAW equipment through the Source constructor. Keep the corresponding war unit's tags in sync. Source `Marine::new` ignores a side option and expects its own role vocabulary, so do not pass a native class label as that constructor's role. Tests exercise all10 real RichMarine combinations and the actual weapon pose source. For a gunner, select its actual M60 full rig; the earlier `NativeFixedM16` crowd profile is eligible only for bare-M16 actors.

A rifleman class binding preserves an existing `sl`, `tl`, `ar` or `aar` squad duty. Class and tactical duty are distinct: binding a class must not erase command roles, and an M16 automatic rifleman is distinct from the M60 gunner. Other specialist classes use their canonical role mapping. A launcher duty still needs an actual M203 loadout; the plain rifleman kit is not certified as a grenadier kit.

|Class|Native kit rule|Role capability|
|---|---|---|
|Rifleman|Existing M16, ammunition, field kit and LAW recipe|Basic first aid|
|Gunner|Existing M60, loaded/spare belts and sidearm recipe|Basic first aid|
|Sniper|M16 plus loaded sidearm; four spare rifle magazines, no fragmentation grenades; observation optic requirement|Observation view data; designator reserved for later|
|Medic|Existing rifle/sidearm and medical-bag recipe with actual supplies|Advanced treatments and stable-casualty rouse|
|Engineer|Rifle and LAW with two additional fragmentation grenades, existing field tool|Repair/mortar role ownership reserved for later|

`specification(class)` returns the authored kit data. Sniper's `ObservationOptic { magnification:4.0, eye_relief_m:0.08 }` is a native design requirement. Its `vertical_fov(base_radians)` uses `2*atan(tan(base/2)/magnification)`. It is not a new scoped-rifle mesh, historical dimension, ballistic zero or hidden accuracy bonus. The host must implement an actual optic/observation presentation before exposing that view. New weapon families and scope attachments need their own geometry/mechanics work. No placeholder optic is drawn by these crates.

Recipes append only their own new items. Additional placement failure rolls back that tail/allocation counter; spawning a man does not clone a battle's whole inventory arena. Source inventory/catalogue/weapon constructors and loadouts are unchanged.

## Specialist actions on the actual Medical instance

`Class::field_role()` returns `doc` only for Medic, for the existing Source FieldCare loop; `care_skill()` returns `corpsman` only for Medic. That loop remains Source unless the host explicitly selects the new native action entry. Native player/action entry points:

```rust
classes::start_treatment(
    SpecialistProfile::NativeSpecialists,
    &kit, &mut patient_medical, &inventory, item_id, region, context,
)?;
classes::start_revive(
    SpecialistProfile::NativeSpecialists,
    &kit, &mut patient_medical, &inventory, context,
)?;
```

`CareContext` supplies actual actor ability/ID, patient ID/side, distance in metres and optional casualty-kit root. Native checks the existing buddy-treatment range, side and supply ownership before touching the action. All classes retain basic first aid; advanced items and the native inhalant/rouse entry require Medic. A disabled profile or failed admission leaves Medical unchanged.

Revive here means rousing a living stable knocked-out casualty using the actual existing Medical inhalant action. It requires positive KO time, blood loss at most35%, bleeding at most20ml/min and oxygen saturation at least90 in the game model. It never resurrects a dead patient, replaces blood, repairs HP or erases untreated shock/hypoxia. Successful completion consumes one actual ampoule from the real stack. These are game admission rules, not a new physiology model.

Keep the existing FieldCare job ownership, one-action-per-actor scheduling, reach/ability cancellation and shared RNG protocol. Use the actual `CareRich`/Medical instance; do not copy a casualty into a second simulation. Continue the ordinary once-per-simulation-step Medical update and inventory synchronization. These start functions do not add another medical tick or replace the Source care scheduler.

`later_task(LaterTask::{Repair,Mortar,Designator})` returns an explicit `TaskPlan { qualified_class, implemented:false }`. Engineer owns repair/mortar and Sniper the designator plan. No repair, mortar or designator effect is silently usable in this batch.

## Vehicle and world adapters

Public types are in `ngc_infantry::seats`; vectors/quaternions are `ngc_core::three`. Units are metres, seconds and radians; angular velocity is world radians/second. IDs must stay unique and stable while referenced. Keep one `SeatController` per actual soldier.

```rust
type VehicleId = u64;
type SoldierId = u64;
type SeatId = u16;

trait VehicleSeats {
    fn vehicle_id(&self) -> VehicleId;
    fn available(&self) -> bool;
    fn frame(&self) -> VehicleFrame;
    fn seats(&self) -> &[SeatDefinition];
    fn occupant(&self, seat: SeatId) -> Option<SoldierId>;
    fn can_take(&self, actor: SoldierId, seat: SeatId) -> bool;
    // Rigid-body default supplied; override for motion relative to the hull:
    fn point_velocity(&self, seat: SeatId, world_point: Vector3) -> Vector3;
    fn move_occupant(
        &mut self, actor: SoldierId, from: Option<SeatId>, to: Option<SeatId>,
    ) -> Result<(), SeatError>;
}
trait SeatWorld {
    fn entry_clear(
        &mut self, actor: SoldierId, foot: Vector3, eye: Vector3, entry: Vector3,
    ) -> bool;
    fn safe_exit(
        &mut self, actor: SoldierId, vehicle: VehicleId, candidate: SeatPose,
    ) -> Option<SeatPose>;
}
```

`move_occupant` is an atomic compare-and-move. Verify the expected old seat/absent actor, empty destination and unique occupancy before mutating either seat; retain both seats on every error. The host owns occupancy and controller-to-vehicle lookup. This call must not also fire a gun or operate a vehicle control.

`point_velocity` has a rigid-body default of linear plus omega-cross-radius. An articulated seat/door adapter overrides it to include motion relative to the hull. The returned velocity drives entry-speed admission, seated attachment and exit inheritance; nonfinite output is rejected before an occupancy change. The frame-rate tests include a seat sliding relative to a rotating/moving hull.

`SeatDefinition` contains id/label, local attachment pose, eye offset from that pose, entry point, ordered exit candidates, connected seats, drive/gun/ride/personal-weapon capabilities, personal aim arc and relative entry-speed cap. Author the actual figure-root datum. There is no generic 88mm seated correction. `VehicleFrame` contains world pose plus linear/angular velocity. Update moving turret/seat attachments in the descriptor. `SeatAttachment` gives current world body pose/eye, seat ID, capabilities and point velocity `linear + omega cross radius`.

```rust
let mut seats = SeatController::new(soldier_id, SeatProfile::NativeSeatAccess);
// Reuse offers' capacity in the nearby-vehicle UI query:
seats.query_offers(&vehicle, query, &mut world, &mut offers);
seats.board_foot(&mut vehicle, chosen, query, &mut world, &mut foot, &mut actor)?;
// Each frame while seated; route controls only through these current capabilities:
let attachment = seats.attachment(&vehicle)?;
seats.change_seat(&mut vehicle, destination, actor_able)?;
let exit = seats.leave_foot(&mut vehicle, &mut world, actor_able, &mut foot, &mut actor)?;
```

Offers require an able man, an available unlocked/allowed free seat, a finite frame, entry within the caller's range (capped at3m), a visible forward cone, permitted relative speed and actual host LOS/path clearance. `board_foot` rechecks the actor's current foot position rather than trusting a retained UI location. A race is resolved by the atomic occupancy operation. Seat changes require a connection and successful atomic transfer. Failed transfer or blocked exit retains the old seat/foot state. Exit tries host-validated floor/capsule candidates in order and resumes foot physics only after occupancy release, preserving health/inventory and inheriting point velocity.

`SeatDefinition::personal_fire(yaw,pitch)` enforces its personal weapon flag and relative aim arc. The host separately routes driving, vehicle-gun, riding and own-weapon inputs, updates the actual weapon when allowed, draws offers and uses the appropriate camera. The crate implements no vehicle physics, firing turret or camera renderer.

`vehiclefig::place_native_seated(figure, &attachment, figures, random)` sets the actual figure root and invokes the existing reusable Source seated rig. Prepare it before display/import. No source driver/passenger placement API changes.

## Evidence and remaining work

Tests use actual inventory/weapon/medical/FootCraft/figure code and an explicit small vehicle/world adapter. They cover10 role/side kits, actual chamber/ammunition accounting and supply consumption, class permissions/failed admission, all basic first aid, viewport/range/speed/lock admission, occupancy conflicts, connection changes, blocked/alternate exits, FootCraft commit order/stale query handling, dynamic attachment/point velocity at60/150/360fps, and seated figure reuse. Actual program vehicle collision, controls, UI, optics and rendered gameplay need host integration; they are not claimed by this engine-free qualification.

Qualification, full workspace/frozen-fixture audit and release API costs are in `tools/golden/infantry/evidence/rs4-native-features/qualification.json`. State/restart and queue remain in `native-infantry.md`. Third-person weld remains unqualified; coordinated shot/sway, movement weight, camera/body/sight coherence, remaining voice/radio and canvas are still queued.

Improvements: original native role kits and specialist gates, explicit seat attach/occupancy/capability rules, and a concrete program/vehicle adapter API, all beside Source and off by default.
