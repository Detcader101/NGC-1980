//! Original native class/loadout and specialist rules. Source constructors and field-care loop are unchanged.
//! All ItemIds below belong to the caller's one existing Inventory arena. No new asset/catalogue is implied.
use crate::{
    invbridge::InvBridge,
    inventory::{Inventory, ItemId},
    medical::Medical,
    rifleman::Rifleman,
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClassProfile {
    #[default]
    Source,
    NativeCombinedArms,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpecialistProfile {
    #[default]
    Source,
    NativeSpecialists,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    One,
    Two,
}
impl Side {
    pub fn id(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Rifleman,
    Gunner,
    Sniper,
    Medic,
    Engineer,
}
impl Class {
    pub const ALL: [Self; 5] = [Self::Rifleman, Self::Gunner, Self::Sniper, Self::Medic, Self::Engineer];
    pub fn name(self) -> &'static str {
        match self {
            Self::Rifleman => "rifleman",
            Self::Gunner => "gunner",
            Self::Sniper => "sniper",
            Self::Medic => "medic",
            Self::Engineer => "engineer",
        }
    }
    pub fn care_skill(self) -> &'static str {
        if self == Self::Medic { "corpsman" } else { "rifleman" }
    }
    /// Host role for the existing FieldCare loop; it already gives 'doc' the advanced treatment skill.
    pub fn field_role(self) -> &'static str {
        match self {
            Self::Medic => "doc",
            Self::Gunner => "mg",
            _ => "aar",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObservationOptic {
    pub magnification: f64,
    pub eye_relief_m: f64,
}
impl ObservationOptic {
    /// Original native observation-view requirement, in radians. The program owns an actual optic
    /// sight picture/attachment before exposing this view; this is not new scope art or a weapon zero.
    pub fn vertical_fov(self, base_radians: f64) -> Option<f64> {
        if !(base_radians > 0.0
            && base_radians < std::f64::consts::PI
            && self.magnification >= 1.0
            && self.magnification.is_finite())
        {
            return None;
        }
        Some(2.0 * ngc_core::jsmath::atan(ngc_core::jsmath::tan(base_radians * 0.5) / self.magnification))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ClassSpec {
    pub class: Class,
    pub source_kit: &'static str,
    pub primary_item: &'static str,
    pub optic: Option<ObservationOptic>,
    pub specialist: bool,
}
pub fn specification(class: Class) -> ClassSpec {
    let (source_kit, primary_item, optic) = match class {
        Class::Rifleman => ("rifleman", "m16a1", None),
        Class::Gunner => ("mg", "m60", None),
        Class::Sniper => {
            ("native_precision", "m16a1", Some(ObservationOptic { magnification: 4.0, eye_relief_m: 0.08 }))
        }
        Class::Medic => ("corpsman", "m16a1", None),
        Class::Engineer => ("native_engineer", "m16a1", None),
    };
    ClassSpec { class, source_kit, primary_item, optic, specialist: matches!(class, Class::Medic | Class::Engineer) }
}
#[derive(Clone, Debug)]
pub struct ClassKit {
    pub side: Side,
    pub class: Class,
    pub root: ItemId,
    pub optic: Option<ObservationOptic>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassError {
    Disabled,
    NoRoom,
}
/// Materialize an original role recipe using real inventory slots, magazines, masses and supplies.
/// Both sides receive the same mechanically supported arsenal; the program owns faction visuals.
/// Sniper uses the qualified M16 plus an explicit observation-optic requirement, not an invented
/// scoped-rifle model or a hidden accuracy bonus. Additional weapon families need their own profile.
pub fn build_kit(profile: ClassProfile, side: Side, class: Class, inv: &mut Inventory) -> Result<ClassKit, ClassError> {
    if profile != ClassProfile::NativeCombinedArms {
        return Err(ClassError::Disabled);
    }
    // This recipe only owns newly appended items. Roll its tail back on failure instead of copying
    // an entire battle's shared inventory arena for every spawn.
    let before_len = inv.items.len();
    let before_allocation = inv.allocation;
    let spec = specification(class);
    let root = inv.loadout(spec.source_kit);
    let add_slot =
        |inv: &mut Inventory, parent: ItemId, slot: &str, id: &str, options: Value| -> Result<ItemId, ClassError> {
            let it = inv.new_item(id, &options);
            if !inv.slot_in(parent, slot, it).is_empty() {
                return Err(ClassError::NoRoom);
            }
            Ok(it)
        };
    let result = (|| {
        if class == Class::Sniper {
            // Lighter precision/observation kit: retain four spare magazines, no fragmentation grenades.
            let mut spare = 0;
            for it in inv.walk(root) {
                let id = inv.items[it].data["id"].as_str().unwrap_or("");
                let remove = if id == "m67" {
                    true
                } else if id == "mag_m16_20"
                    && inv.items[it].parent.as_ref().is_some_and(|p| p.container != inv.slot(root, "primary").unwrap())
                {
                    spare += 1;
                    spare > 4
                } else {
                    false
                };
                if remove {
                    inv.detach(it);
                    inv.set(it, "_gone", true);
                }
            }
            let pistol = add_slot(inv, root, "holster", "m1911a1", json!({}))?;
            add_slot(inv, pistol, "mag", "mag_45", json!({"fill":"M1911","rounds":7}))?;
        }
        if class == Class::Engineer {
            add_slot(inv, root, "secondary", "m72a2", json!({}))?;
            // A demolition/field-work kit distinct from the rifleman's extra ammunition load.
            for _ in 0..2 {
                let it = inv.new_item("m67", &json!({}));
                if inv.auto_store(root, it, None).is_none() {
                    return Err(ClassError::NoRoom);
                }
            }
        }
        inv.set(root, "nativeClass", class.name());
        inv.set(root, "nativeSide", side.id());
        Ok(ClassKit { side, class, root, optic: spec.optic })
    })();
    if result.is_err() {
        inv.items.truncate(before_len);
        inv.allocation = before_allocation;
    }
    result
}
impl ClassKit {
    /// Keep native class identity separate from the Source role vocabulary used by Marine/AI/care.
    pub fn apply_unit_tags(&self, unit: &mut Value, inv: &Inventory) {
        // A class and a squad duty are different axes. Do not turn an existing squad/team leader
        // or M16 automatic rifleman into an assistant merely by binding the rifleman class.
        let role = if self.class == Class::Rifleman && matches!(unit["role"].as_str(), Some("sl" | "tl" | "ar" | "aar"))
        {
            unit["role"].clone()
        } else {
            json!(self.class.field_role())
        };
        unit["role"] = role;
        unit["side"] = json!(self.side.id());
        unit["nativeClass"] = json!(self.class.name());
        if !unit["body"].is_object() {
            unit["body"] = json!({});
        }
        unit["body"]["laws"] =
            json!(if inv.slot(self.root, "secondary").is_some_and(|it| inv.items[it].data["id"] == "m72a2") {
                1
            } else {
                0
            });
    }
    /// Alternative to attach(): construct the actual RichMarine around this same inventory root,
    /// preserving its shared Medical/RNG/pose/FieldCare ownership rather than making a parallel actor.
    pub fn attach_rich(
        &self,
        unit: &Value,
        inv: &mut Inventory,
        alloc: &mut ItemAllocator,
    ) -> crate::richmarine::RichMarine {
        let mut u = unit.clone();
        if !u.is_object() {
            u = json!({});
        }
        self.apply_unit_tags(&mut u, inv);
        let mut rich = crate::richmarine::RichMarine::new(&u, inv, Some(self.root), alloc);
        rich.rifleman.state["side"] = json!(self.side.id());
        rich
    }
    /// Actual inventory-backed weapons/ammunition. No duplicate SimpleInventory or class-specific damage.
    pub fn attach(&self, options: &Value, inv: &mut Inventory, alloc: &mut ItemAllocator) -> (Rifleman, InvBridge) {
        let mut o = options.clone();
        if !o.is_object() {
            o = json!({});
        }
        o["side"] = json!(self.side.id());
        o["kitKg"] = json!(0);
        let mut r = Rifleman::new(&o, &InvBridge::loadout(), alloc, &mut crate::weapons::SimpleInventory::default());
        let mut bridge = InvBridge::new(self.root);
        bridge.attach(&mut r, inv, alloc);
        (r, bridge)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct CareContext {
    pub actor_able: bool,
    pub actor_id: u64,
    pub patient_id: u64,
    pub patient_side: Side,
    pub distance_m: f64,
    pub patient_root: Option<ItemId>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum CareError {
    Disabled,
    Unable,
    OutOfReach,
    OtherSide,
    MedicOnly,
    MissingSupply,
    NotRevivable,
    Rejected(String),
}
fn context(kit: &ClassKit, c: CareContext) -> Result<(), CareError> {
    if !c.actor_able {
        return Err(CareError::Unable);
    }
    if !c.distance_m.is_finite() || c.distance_m < 0.0 || c.distance_m > crate::medical::BUDDY_TREAT_RANGE_M {
        return Err(CareError::OutOfReach);
    }
    if kit.side != c.patient_side {
        return Err(CareError::OtherSide);
    }
    Ok(())
}
/// The existing Medical action clock, RNG and inventory consumption remain authoritative. Call its
/// normal update_with_inventory each simulation step and cancel when reach/ability is lost.
pub fn start_treatment(
    profile: SpecialistProfile,
    kit: &ClassKit,
    patient: &mut Medical,
    inv: &Inventory,
    item: ItemId,
    region: Option<&str>,
    c: CareContext,
) -> Result<Value, CareError> {
    if profile != SpecialistProfile::NativeSpecialists {
        return Err(CareError::Disabled);
    }
    context(kit, c)?;
    if item >= inv.items.len()
        || kit.root >= inv.items.len()
        || (!inv.is_within(item, kit.root)
            && !c.patient_root.is_some_and(|r| r < inv.items.len() && inv.is_within(item, r)))
    {
        return Err(CareError::MissingSupply);
    }
    let d = inv.def(item);
    if (d["med"]["who"] == "corpsman" || d["med"]["kind"] == "inhalant") && kit.class != Class::Medic {
        return Err(CareError::MedicOnly);
    }
    if d["med"]["kind"] == "inhalant" && !revivable(patient) {
        return Err(CareError::NotRevivable);
    }
    let result=patient.start_treatment(&json!({"item":inv.snapshot(item),"region":region,"by":{"skill":kit.class.care_skill(),"self":c.actor_id==c.patient_id,"id":c.actor_id}}));
    if result["ok"] == true {
        Ok(result)
    } else {
        Err(CareError::Rejected(result["reason"].as_str().unwrap_or("REJECTED").into()))
    }
}
/// Game revive means rousing a living, stable knocked-out casualty through the existing treatment;
/// it never restores a dead patient, replaces blood or clears untreated shock/hypoxia/wounds.
pub fn start_revive(
    profile: SpecialistProfile,
    kit: &ClassKit,
    patient: &mut Medical,
    inv: &Inventory,
    c: CareContext,
) -> Result<Value, CareError> {
    if profile != SpecialistProfile::NativeSpecialists {
        return Err(CareError::Disabled);
    }
    context(kit, c)?;
    if kit.class != Class::Medic {
        return Err(CareError::MedicOnly);
    }
    if !revivable(patient) {
        return Err(CareError::NotRevivable);
    }
    if kit.root >= inv.items.len() {
        return Err(CareError::MissingSupply);
    }
    let it = inv
        .find(kit.root, |_, it, _| {
            it.data["id"] == "ammonia" && it.data["_gone"] != true && it.data["uses"].as_f64().unwrap_or(1.0) > 0.0
        })
        .ok_or(CareError::MissingSupply)?;
    start_treatment(profile, kit, patient, inv, it, None, c)
}
fn revivable(patient: &Medical) -> bool {
    let ko = patient.state["ko"].as_f64().unwrap_or(f64::NAN);
    let loss = patient.loss_frac();
    let bleed = patient.bleed_rate();
    let spo2 = patient.state["spo2"].as_f64().unwrap_or(f64::NAN);
    patient.state["dead"] != true
        && patient.state["unconscious"] == true
        && ko.is_finite()
        && ko > 0.0
        && loss.is_finite()
        && loss <= 0.35
        && bleed.is_finite()
        && bleed <= 20.0
        && spo2.is_finite()
        && spo2 >= 90.0
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaterTask {
    Repair,
    Mortar,
    Designator,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskPlan {
    pub qualified_class: Class,
    pub implemented: bool,
}
/// Reserved role ownership only; no repair/mortar/designator effect is implemented or silently enabled.
pub fn later_task(task: LaterTask) -> TaskPlan {
    TaskPlan {
        qualified_class: match task {
            LaterTask::Repair | LaterTask::Mortar => Class::Engineer,
            LaterTask::Designator => Class::Sniper,
        },
        implemented: false,
    }
}
