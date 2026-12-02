//! Read-only descriptions of the actual marine.js collector, for the host's controls screen.
//! This does not replace its dispatch, change defaults, or promise a rebinding implementation.
use super::MarineInput;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarineDefaultControl {
    Key(&'static str),
    MouseButton(u8),
    MouseMotion,
    Wheel(i8),
    PadAxis(u8),
    PadButton(u8),
    PadTrigger(u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarineInputTrigger {
    Press,
    Hold,
    Motion,
    DelayedTap,
    DoubleTap,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarineShift {
    Any,
    Required,
    Forbidden,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarineActionDefault {
    /// Stable description ID; device/context alternatives can have the same ID.
    pub id: &'static str,
    pub label: &'static str,
    pub controls: &'static [MarineDefaultControl],
    pub trigger: MarineInputTrigger,
    pub shift: MarineShift,
    pub context: &'static str,
    /// Actual collector press/held/output or host control name (not an executable command).
    pub output: &'static str,
}
use MarineDefaultControl::*;
use MarineInputTrigger::*;
use MarineShift::*;
macro_rules! action {($id:expr,$label:expr,[$($key:expr),*],$trigger:ident,$shift:ident,$context:expr,$output:expr)=>{MarineActionDefault{id:$id,label:$label,controls:&[$($key),*],trigger:$trigger,shift:$shift,context:$context,output:$output}};}
static ACTIONS: &[MarineActionDefault] = &[
    action!("move.forward", "Move forward", [Key("KeyW"), Key("ArrowUp")], Hold, Any, "on foot", "move[1]+"),
    action!("move.back", "Move backward", [Key("KeyS"), Key("ArrowDown")], Hold, Any, "on foot", "move[1]-"),
    action!("move.left", "Move left", [Key("KeyA")], Hold, Any, "on foot", "move[0]-"),
    action!("move.right", "Move right", [Key("KeyD")], Hold, Any, "on foot", "move[0]+"),
    action!("turn.left", "Turn left", [Key("ArrowLeft")], Hold, Any, "on foot", "look[0]-"),
    action!("turn.right", "Turn right", [Key("ArrowRight")], Hold, Any, "on foot", "look[0]+"),
    action!("look", "Look", [MouseMotion], Motion, Any, "no open screen", "look"),
    action!("fire", "Fire", [MouseButton(0)], Hold, Any, "active, pointer locked, no open screen", "held.fire"),
    action!("aim", "Aim", [MouseButton(2)], Hold, Any, "active, pointer locked, no open screen", "held.ads"),
    action!("sprint", "Sprint", [Key("ShiftLeft"), Key("ShiftRight")], Hold, Any, "ADS below 0.5", "sprint"),
    action!("breath", "Hold breath", [Key("ShiftLeft"), Key("ShiftRight")], Hold, Any, "ADS above 0.5", "holdBreath"),
    action!("lean.left", "Lean left", [Key("KeyQ")], Hold, Any, "on foot", "lean-"),
    action!("lean.right", "Lean right", [Key("KeyE")], Hold, Any, "on foot", "lean+"),
    action!(
        "walk.toggle",
        "Toggle walking",
        [Key("ControlLeft"), Key("CapsLock")],
        Press,
        Any,
        "alive, no open screen",
        "walkMode"
    ),
    action!("stance.crouch", "Crouch", [Key("KeyC")], Press, Any, "alive, no open screen", "stance:crouch"),
    action!("dive", "Dive", [Key("KeyC")], Hold, Any, "on foot", "dive"),
    action!("stance.prone", "Go prone", [Key("KeyZ")], Press, Any, "alive, no open screen", "stance:prone"),
    action!("stance.stand", "Stand", [Key("KeyX")], Press, Any, "alive, no open screen", "stance:stand"),
    action!("jump", "Jump", [Key("Space")], Press, Any, "standing, alive, no open screen", "jump"),
    action!("stance.stand", "Stand", [Key("Space")], Press, Any, "not standing, alive, no open screen", "stance:stand"),
    action!("weapon.mode", "Change fire mode", [Key("KeyB")], Press, Any, "alive, no open screen", "mode"),
    action!("weapon.charge", "Charge weapon", [Key("KeyO")], Press, Any, "alive, no open screen", "charge"),
    action!("weapon.assist", "Forward assist", [Key("KeyU")], Press, Any, "alive, no open screen", "fa"),
    action!("weapon.sight.up", "Raise sight setting", [Key("PageUp")], Press, Any, "alive, no open screen", "sightUp"),
    action!(
        "weapon.sight.down",
        "Lower sight setting",
        [Key("PageDown")],
        Press,
        Any,
        "alive, no open screen",
        "sightDown"
    ),
    action!("weapon.ia", "Immediate action", [Key("KeyT")], Press, Forbidden, "alive, no open screen", "ia"),
    action!("weapon.remedial", "Remedial action", [Key("KeyT")], Press, Required, "alive, no open screen", "remedial"),
    action!("weapon.check.mag", "Check magazine", [Key("KeyL")], Press, Forbidden, "alive, no open screen", "checkMag"),
    action!(
        "weapon.check.chamber",
        "Check chamber",
        [Key("KeyL")],
        Press,
        Required,
        "alive, no open screen",
        "checkChamber"
    ),
    action!("weapon.reload", "Reload", [Key("KeyR")], DelayedTap, Any, "not LAW; tap delayed 300 ms", "reload"),
    action!(
        "weapon.reload.speed",
        "Speed reload",
        [Key("KeyR")],
        DoubleTap,
        Any,
        "not LAW; second press within 300 ms",
        "reloadSpeed"
    ),
    action!("weapon.law", "Deploy or stow LAW", [Key("KeyR")], Press, Any, "current weapon M72A2", "law"),
    action!("weapon.bipod", "Toggle bipod", [Key("KeyN")], Press, Any, "alive, no open screen", "bipod"),
    action!("weapon.launcher", "Toggle grenade launcher", [Key("KeyG")], Press, Forbidden, "launcher fitted", "gl"),
    action!(
        "grenade.frag",
        "Fragmentation grenade",
        [Key("KeyG")],
        Press,
        Forbidden,
        "no launcher fitted",
        "throwGrenade"
    ),
    action!(
        "grenade.smoke",
        "Smoke grenade",
        [Key("KeyG")],
        Press,
        Required,
        "alive, no open screen",
        "throwGrenade:smoke"
    ),
    action!(
        "grenade.smoke",
        "Smoke grenade",
        [Key("Semicolon"), Key("Quote")],
        Press,
        Any,
        "alive, no open screen",
        "throwGrenade:smoke"
    ),
    action!("slot.1", "Weapon slot 1", [Key("Digit1")], Press, Forbidden, "slot exists", "slot1"),
    action!("slot.2", "Weapon slot 2", [Key("Digit2")], Press, Forbidden, "slot exists", "slot2"),
    action!("slot.3", "Weapon slot 3", [Key("Digit3")], Press, Forbidden, "slot exists", "slot3"),
    action!("slot.4", "Weapon slot 4", [Key("Digit4")], Press, Forbidden, "slot exists", "slot4"),
    action!(
        "slot.next",
        "Next weapon",
        [Wheel(1)],
        Motion,
        Any,
        "active, pointer locked, no open screen, multiple slots",
        "slot.next"
    ),
    action!(
        "slot.previous",
        "Previous weapon",
        [Wheel(-1)],
        Motion,
        Any,
        "active, pointer locked, no open screen, multiple slots",
        "slot.previous"
    ),
    action!("gear", "Inventory", [Key("Tab"), Key("KeyI")], Press, Any, "gear screen open or alive", "screen:gear"),
    action!("health", "Health screen", [Key("KeyH")], Press, Any, "health screen open or alive", "screen:health"),
    action!("interact", "Interact", [Key("KeyF")], Press, Forbidden, "alive, no open screen", "interact"),
    action!(
        "care.hold",
        "Change casualty hold",
        [Key("KeyF")],
        Press,
        Required,
        "alive, no open screen",
        "care.cycleHold"
    ),
    action!("care.quick", "Quick aid", [Key("KeyK")], Press, Any, "alive, no open screen", "quickAid"),
    action!("view", "Change view", [Key("KeyV")], Press, Any, "alive, no open screen", "view"),
    action!(
        "move.pad",
        "Move",
        [PadAxis(0), PadAxis(1)],
        Motion,
        Any,
        "gamepad enabled; magnitude below 0.6 walks",
        "move"
    ),
    action!("look", "Look", [PadAxis(2), PadAxis(3)], Motion, Any, "gamepad enabled", "look"),
    action!("fire", "Fire", [PadTrigger(7)], Hold, Any, "gamepad enabled; value above 0.4", "fire"),
    action!("aim", "Aim", [PadTrigger(6)], Hold, Any, "gamepad enabled; value above 0.4", "ads"),
    action!("sprint", "Sprint", [PadButton(10)], Hold, Any, "gamepad enabled", "sprint"),
    action!("jump", "Jump", [PadButton(0)], Press, Any, "standing; gamepad enabled", "jump"),
    action!("stance.stand", "Stand", [PadButton(0)], Press, Any, "not standing; gamepad enabled", "stance:stand"),
    action!("stance.crouch", "Crouch", [PadButton(1)], Press, Any, "gamepad enabled", "stance:crouch"),
    action!("dive", "Dive", [PadButton(1)], Hold, Any, "gamepad enabled", "dive"),
    action!("weapon.reload", "Reload", [PadButton(2)], Press, Any, "gamepad enabled", "reload"),
    action!("slot.next", "Next weapon", [PadButton(3)], Press, Any, "gamepad enabled", "slot.next"),
];
impl MarineInput {
    /// Static menu data only: no dispatch, allocation, RNG, clock or per-frame update.
    /// The program's escape/pause/F9/craft-entry controls are deliberately in its own binding table.
    pub fn default_actions() -> &'static [MarineActionDefault] {
        ACTIONS
    }
}
