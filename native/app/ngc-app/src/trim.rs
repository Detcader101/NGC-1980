//! The trimmer for a spring-centred stick and pedals (the program's: the flight models are not touched; they are
//! handed the stick's deflection with the trim on top, as a stick with a moving centre would hand it).
//!
//! - **Trim here** (the Huey's force trim button; T in every aircraft): the stick's present deflection becomes the
//!   trim. The stick is then let go back to its centre: until it has come back (within 0.1) it is not read, so the
//!   aircraft keeps what it had instead of getting the deflection twice; from there on it moves about the trim.
//! - **Trim release** (held): the stick moves the trim; let go, where it is becomes the trim (as above).
//! - **Trim reset**: the trim back to none (the take-off trim).
//! - **Trim keys and the trim hat**: the trim moved at a steady rate (a fifth of full travel a second).
//!
//! Axes: x (roll, + right), y (pitch, + aft, as the stick reads), z (pedals / rudder, + right).

#[derive(Clone, Copy, Debug, Default)]
pub struct Trimmer {
    pub off: [f64; 3],
    /// waiting for the stick to come back to its centre after a trim
    pub wait: bool,
    pub releasing: bool,
    /// trims set (the report's)
    pub count: u32,
}

/// What the trimmer is asked this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct TrimIn {
    pub set: bool,
    pub release: bool,
    pub reset: bool,
    /// the trim keys or the hat: -1..1 per axis
    pub rate: [f64; 3],
}

pub const RATE: f64 = 0.2;

impl Trimmer {
    /// One frame: `raw` the stick and pedals as read (centred, -1..1). Answers what the flight model is handed.
    pub fn step(&mut self, raw: [f64; 3], i: TrimIn, dt: f64) -> [f64; 3] {
        let add = |a: [f64; 3], b: [f64; 3]| std::array::from_fn::<f64, 3, _>(|k| (a[k] + b[k]).clamp(-1.0, 1.0));
        if i.reset {
            *self = Trimmer { count: self.count, ..Trimmer::default() };
        }
        for k in 0..3 {
            self.off[k] = (self.off[k] + i.rate[k] * RATE * dt).clamp(-1.0, 1.0);
        }
        if i.release {
            self.releasing = true;
            self.wait = false;
            return add(self.off, raw);
        }
        if (self.releasing && !i.release) || i.set {
            self.off = add(self.off, raw);
            self.releasing = false;
            self.wait = true;
            self.count += 1;
        }
        if self.wait {
            if raw.iter().all(|v| v.abs() < 0.1) {
                self.wait = false;
            } else {
                return self.off;
            }
        }
        add(self.off, raw)
    }
    pub fn line(&self) -> String {
        format!(
            "trim roll {:+.2} pitch {:+.2} pedals {:+.2}{}",
            self.off[0],
            self.off[1],
            self.off[2],
            if self.wait { " (stick to centre)" } else { "" }
        )
    }
}
