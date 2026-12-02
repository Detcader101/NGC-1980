//! The inputs of one tick: plain values, the same for a person and an AI agent (ARENA F5: the action set is the
//! control table's). No JSON on the hot path (the first attempt's lesson, findings 1c).

/// The buttons, a bit each. Their names are the control table's actions (the program's `binds.rs`, marked block of
/// `soldierfoot`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Buttons(pub u32);

impl Buttons {
    pub const SPRINT: Self = Self(1);
    /// The walk toggle (a press turns walking on or off).
    pub const WALK: Self = Self(1 << 1);
    /// Crouch: a press goes stand ↔ crouch, and prone → crouch.
    pub const CROUCH: Self = Self(1 << 2);
    /// Prone: a press goes prone, and prone → stand.
    pub const PRONE: Self = Self(1 << 3);
    pub const LEAN_LEFT: Self = Self(1 << 4);
    pub const LEAN_RIGHT: Self = Self(1 << 5);
    pub const AIM: Self = Self(1 << 6);
    pub const FIRE: Self = Self(1 << 7);
    pub const RELOAD: Self = Self(1 << 8);
    /// The fire selector (a press: the next mode).
    pub const SELECTOR: Self = Self(1 << 9);
    pub const BREATH: Self = Self(1 << 10);
    /// Vault / use (a press at an edge vaults; elsewhere job 6's uses).
    pub const VAULT: Self = Self(1 << 11);

    pub const NONE: Self = Self(0);
    /// Every button with its control-table name (for the arena's action list and the trace's scripts).
    pub const ALL: [(Self, &'static str); 12] = [
        (Self::SPRINT, "sprint"),
        (Self::WALK, "walk"),
        (Self::CROUCH, "crouch"),
        (Self::PRONE, "prone"),
        (Self::LEAN_LEFT, "lean_left"),
        (Self::LEAN_RIGHT, "lean_right"),
        (Self::AIM, "aim"),
        (Self::FIRE, "fire"),
        (Self::RELOAD, "reload"),
        (Self::SELECTOR, "fire_selector"),
        (Self::BREATH, "breath_hold"),
        (Self::VAULT, "vault_use"),
    ];

    #[inline]
    pub fn has(self, b: Self) -> bool {
        self.0 & b.0 != 0
    }
    #[inline]
    pub fn set(&mut self, b: Self, on: bool) {
        if on {
            self.0 |= b.0;
        } else {
            self.0 &= !b.0;
        }
    }
    #[inline]
    pub fn with(self, b: Self) -> Self {
        Self(self.0 | b.0)
    }
}

impl std::ops::BitOr for Buttons {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}

/// One tick's input.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// Strafe (+ right) and forward (+ forward), each -1..1 (a stick or the keys); longer than 1 is cut to 1.
    pub move_x: f64,
    pub move_y: f64,
    /// The view's turn this tick (rad): yaw + = to the left, pitch + = up. Raw mouse counts × sensitivity, no smoothing,
    /// no acceleration (findings 1c: "the same turn per count at every fps").
    pub look_yaw: f64,
    pub look_pitch: f64,
    /// The buttons held during this tick.
    pub held: Buttons,
    /// Buttons pressed since the last tick (a tap that was released before the tick ran still counts once).
    pub pressed: Buttons,
}

impl Input {
    /// A button pressed this tick: newly held, or tapped since the last tick.
    #[inline]
    pub fn press(&self, prev: Buttons, b: Buttons) -> bool {
        self.pressed.has(b) || (self.held.has(b) && !prev.has(b))
    }
}

/// The player's choices that change how the buttons answer (each its own option, SOLDIER.md "Inputs").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Lean on a press, off on the next (default: held).
    pub lean_toggle: bool,
    /// Sights on a press, off on the next (default: held).
    pub aim_toggle: bool,
}
