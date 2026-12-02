//! The rules of `game/js/units/armor/armorstations.js` (`buildStations`): which clickable controls each crew station
//! has (`S.hitsFor(role)`) and what each is called (`S.labelOf(id)`), in the order the JS makes its hit boxes. The
//! boxes' sizes and places, the switch handles, the hover frame, the plates and the seated crew figures are the
//! renderer's (the models pass); armorplay.rs works the controls (`D.click(id)`).

/// One clickable control: the roles whose station has it, its id (`D.click` reads `k:arg`), its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub roles: &'static [&'static str],
    pub id: &'static str,
    pub label: &'static str,
}
const fn c(roles: &'static [&'static str], id: &'static str, label: &'static str) -> Control {
    Control { roles, id, label }
}
const DR: &[&str] = &["driver"];
const GU: &[&str] = &["gunner"];
const LO: &[&str] = &["loader"];
const CO: &[&str] = &["commander"];
const CT: &[&str] = &["commander", "troop"];
const TR: &[&str] = &["troop"];

/// The M60A3's controls (driver's panel and hull, the gunner's room, the computer panel, the TTS knobs, the loader's
/// ready rack, breech, hatch and radio, the commander's cupola).
pub const M60: &[Control] = &[
    c(DR, "master", "MASTER SWITCH"),
    c(DR, "start", "START  -  HOLD UNTIL IT CATCHES"),
    c(DR, "halon", "FIXED FIRE EXTINGUISHER  -  PULL (ENGINE)"),
    c(DR, "park", "PARKING BRAKE"),
    c(DR, "range", "RANGE SELECTOR  -  HIGH / LOW"),
    c(DR, "dhatch", "DRIVER'S HATCH"),
    c(GU, "tpower", "TURRET POWER"),
    c(GU, "stab", "STABILISER  -  STAB / POWER"),
    c(GU, "lase", "RANGE  -  LASE"),
    c(GU, "ammo:M735", "AMMUNITION SELECT  -  SABOT"),
    c(GU, "ammo:M456", "AMMUNITION SELECT  -  HEAT"),
    c(GU, "ammo:M393", "AMMUNITION SELECT  -  HEP"),
    c(GU, "dump", "COMPUTER  -  DUMP (BATTLESIGHT 1200)"),
    c(GU, "tts", "SIGHT  -  DAY / THERMAL"),
    c(GU, "ttsmag", "THERMAL SIGHT  -  FIELD OF VIEW 3X / 8X"),
    c(GU, "ttspol", "THERMAL SIGHT  -  WHITE HOT / BLACK HOT"),
    c(LO, "rack:M735", "READY RACK  -  SABOT (M735)"),
    c(LO, "rack:M735", "READY RACK  -  SABOT (M735)"),
    c(LO, "rack:M456", "READY RACK  -  HEAT (M456)"),
    c(LO, "rack:M456", "READY RACK  -  HEAT (M456)"),
    c(LO, "rack:M393", "READY RACK  -  HEP (M393)"),
    c(LO, "breech", "BREECH  -  RAM THE ROUND"),
    c(LO, "lhatch", "LOADER'S HATCH"),
    c(LO, "radio", "AN/VRC-12  -  REPORT TO THE PLATOON"),
    c(CO, "chatch", "COMMANDER'S HATCH"),
    c(CO, "override", "OVERRIDE  -  LAY THE MAIN GUN ON THE CUPOLA"),
    c(CO, "can50", "M85  -  CHANGE THE AMMUNITION CAN"),
];
/// The M113A2's (the driver's panel, ramp and vane levers, the extinguisher; the commander's and the troops' radio,
/// ramp, ammunition box and hatches).
pub const M113: &[Control] = &[
    c(DR, "master", "MASTER SWITCH"),
    c(DR, "start", "START  -  HOLD UNTIL IT CATCHES"),
    c(DR, "pumps", "BILGE PUMPS"),
    c(DR, "ramp", "RAMP  -  RAISE / LOWER"),
    c(DR, "vane", "TRIM VANE"),
    c(DR, "halon", "FIRE EXTINGUISHER  -  PULL"),
    c(DR, "range", "RANGE SELECTOR  -  1-3 / 1-2"),
    c(DR, "dhatch", "DRIVER'S HATCH"),
    c(DR, "park", "PARKING BRAKE (LATERALS LATCHED)"),
    c(CT, "radio", "AN/VRC-46  -  REPORT"),
    c(CO, "can50", "M2  -  NEW AMMUNITION BOX"),
    c(CT, "ramp", "RAMP  -  RAISE / LOWER"),
    c(TR, "cargo", "CARGO HATCH"),
    c(CO, "chatch", "COMMANDER'S HATCH"),
];

/// A vehicle's stations (`buildStations(interior, model, type)`), as rules.
#[derive(Clone, Copy, Debug)]
pub struct Stations {
    pub list: &'static [Control],
}
impl Stations {
    /// `buildStations(..., type)`: 'm60' or 'm113'.
    pub fn new(ty: &str) -> Stations {
        Stations { list: if ty == "m60" { M60 } else { M113 } }
    }
    /// `S.hitsFor(role)`: the ids of a station's controls, one per hit box, in the JS's order.
    pub fn hits_for(&self, role: &str) -> Vec<&'static str> {
        self.list.iter().filter(|x| x.roles.contains(&role)).map(|x| x.id).collect()
    }
    /// `S.labelOf(id)`: the last label given to that id, else the id in capitals.
    pub fn label_of(&self, id: &str) -> String {
        self.list.iter().rev().find(|x| x.id == id).map_or_else(|| id.to_uppercase(), |x| x.label.to_string())
    }
}
