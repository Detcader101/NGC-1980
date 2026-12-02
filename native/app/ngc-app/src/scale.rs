//! The scale the fight's rounds fly on, chosen once for the whole program: the war (`SimOptions::scale`) and every
//! craft the player takes are built with the same one.
//!
//! `ngc_air::rounds::Scale::Source` is what the JS computes: a door-gun round at 75 m/s that dies after 135 m, a
//! 20 mm at 520 m/s. `Scale::Real` (a native departure: findings/native-scale.md, SWEEP.md X1) flies every round the
//! aircraft and the war's guns fire on its published muzzle velocity, drag and standard gravity, as the infantry's
//! rounds already do, with the sights, the AI's lead and the opening ranges on the same numbers.
//!
//! **`NGC_ROUNDS=real` switches it on.** It is off by default until the program draws and aims for it (a real round
//! crosses 28 m in a frame at 30 frames a second: a dot is not seen, it must be a streak; the Huey's reflex sight
//! is drawn for the source's 14 mil; the HUD's numbers are the source's): the jobs of `native-briefs/app-rounds.md`
//! and `app-war3.md`. When both are in, the default turns over and `NGC_ROUNDS=js` restores the source's.

use ngc_air::jetplay::JetPlay;
use ngc_air::rounds::Scale;
use ngc_air::tomcatplay::TomcatPlay;

/// The scale every round in the program flies on.
pub fn rounds() -> Scale {
    static S: std::sync::OnceLock<Scale> = std::sync::OnceLock::new();
    *S.get_or_init(|| match std::env::var("NGC_ROUNDS").as_deref() {
        Ok("real") => Scale::Real,
        _ => Scale::Source,
    })
}

/// How long a round is drawn (m): what it covers in a thirtieth of a second, 30 m at most (the scale agent's rule
/// for a tracer that would otherwise cross the screen between two frames). A source round keeps the JS's own length.
#[allow(dead_code)] // (for the two jobs named above: the one rule both draw by)
pub fn streak(speed: f64) -> f64 {
    (speed / 30.0).min(30.0)
}

/// A new Hornet's game on the program's scale (`JetPlay::new(9.0)` as the JS builds her).
pub fn hornet() -> JetPlay {
    let mut p = JetPlay::new(9.0);
    p.scale = rounds();
    p
}

/// A new Tomcat's game on the program's scale.
pub fn tomcat() -> TomcatPlay {
    let mut p = TomcatPlay::new(9.0);
    p.scale = rounds();
    p
}
