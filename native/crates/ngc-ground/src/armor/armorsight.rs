//! The rules of `game/js/units/armor/armorsight.js` (`createSight`): the numbers the gunner's sight pictures are drawn
//! from, as numbers and strings for the program's renderer: the scale (pixels per radian of a field of view), the
//! eyepiece and the mil reticle of the M35E1 day sight / the TTS (the aiming cross's gap, the 2-mil ticks, the stadia),
//! the 7x50 binoculars' reticle, and the read-outs (range, round, READY, sight and stabiliser mode, the computer,
//! the TTS cooling). Which picture is shown when is armorplay.rs's `ArmorPlay::render_tick` (`drawOverlay`). Not here:
//! the canvas itself, the colours and fonts, and the thermal re-render (the renderer's).

use crate::armor::ballistics::round;
use crate::armor::m60a3::M60A3;
use ngc_core::jsmath;
use std::f64::consts::PI;

/// `pxPerRad = (H / 2) / tan(fov * PI / 360)`: the scale of a picture `h` pixels high with a vertical field `fov` (deg).
pub fn px_per_rad(h: f64, fov: f64) -> f64 {
    (h / 2.0) / jsmath::tan(fov * PI / 360.0)
}

/// The day / thermal sight's reticle on a `w` x `h` picture: the eyepiece radius, the aiming cross's central gap, the
/// azimuth ticks `(x, half length)` at every 2 mils (long at every fifth), the stadia below the centre (y).
#[derive(Clone, Debug, PartialEq)]
pub struct Reticle {
    pub r: f64,
    pub gap: f64,
    pub ticks: Vec<(f64, f64)>,
    pub stadia: Vec<f64>,
    /// the centre dot's radius
    pub dot: f64,
}
/// `SG.draw({ mode: 'day' | 'tts', fov })`'s reticle.
pub fn sight_reticle(w: f64, h: f64, fov: f64) -> Reticle {
    let ppr = px_per_rad(h, fov);
    let (cx, cy) = (w / 2.0, h / 2.0);
    let r = jsmath::min(w, h) * 0.46;
    let gap = 0.6e-3 * ppr;
    let mut ticks = Vec::new();
    for m in -10..=10i32 {
        if m == 0 {
            continue;
        }
        let x = cx + m as f64 * 2e-3 * ppr;
        let t = if m % 5 != 0 { 4.0 } else { 9.0 };
        if (x - cx).abs() < r * 0.9 {
            ticks.push((x, t));
        }
    }
    let mut stadia = Vec::new();
    let mut m = 2;
    while m <= 8 {
        let y = cy + m as f64 * 1e-3 * ppr;
        if y - cy < r * 0.6 {
            stadia.push(y);
        }
        m += 2;
    }
    Reticle { r, gap, ticks, stadia, dot: jsmath::max(1.5, gap * 0.3) }
}

/// The binoculars' two eyepieces (radius, half the spacing) and the reticle's mil in pixels (in the right eyepiece).
pub fn binos(w: f64, h: f64, fov: f64) -> (f64, f64, f64) {
    let r = jsmath::min(w * 0.3, h * 0.47);
    (r, r * 0.62, 1e-3 * px_per_rad(h, fov))
}

/// The bottom read-out: `RRRR  ROUND  READY | LOAD  | EMPTY` (`----` without a laser return).
pub fn readout(v: &M60A3) -> String {
    let rng = match v.laser.range {
        Some(r) if !r.is_nan() => format!("{:0>4}", ngc_core::jsutil::js_num_str(r)),
        _ => "----".into(),
    };
    let g = &v.gun;
    format!(
        "{rng}  {}  {}",
        round(g.round.unwrap_or(v.next)).short,
        if g.state == "ready" {
            "READY"
        } else if g.state == "loading" {
            "LOAD "
        } else {
            "EMPTY"
        }
    )
}
/// The top line: the sight and its magnification, the stabiliser's mode, the computer (`COMP <range>` / `BS 1200`).
pub fn status(v: &M60A3, tts: bool) -> String {
    let sight = if tts {
        format!("TTS {}X {}", ngc_core::jsutil::js_num_str(v.tts_mag), if v.tts_polarity == "wh" { "WH" } else { "BH" })
    } else {
        "DAY 8X".into()
    };
    let stab = if v.stab_mode == "STAB RUN-UP" {
        format!("STAB RUN-UP {}%", ngc_core::jsutil::js_num_str(jsmath::round(v.gyro * 100.0)))
    } else if !v.stab_mode.is_empty() {
        v.stab_mode.to_string()
    } else if v.hyd_p > 0.5 {
        if v.stab { "STAB".into() } else { "POWER".into() }
    } else {
        "MANUAL".into()
    };
    let comp =
        if v.fc.solved { format!("   COMP {}", ngc_core::jsutil::js_num_str(v.fc.range)) } else { "   BS 1200".into() };
    format!("{sight}   {stab}{comp}")
}
/// The TTS still cooling: `COOLING nn %` (none once it is cold: `ttsCool > 0.95`).
pub fn cooling(v: &M60A3, tts: bool) -> Option<String> {
    if tts && !(v.tts_cool > 0.95) {
        Some(format!("COOLING {} %", ngc_core::jsutil::js_num_str(jsmath::round(v.tts_cool * 100.0))))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheeled::vehiclefm::seeded_rnd;

    #[test]
    fn the_sight_picture() {
        let v = M60A3::new(None, None, seeded_rnd(1));
        assert_eq!(readout(&v), "----  SABOT  EMPTY");
        assert_eq!(status(&v, false), "DAY 8X   MANUAL   BS 1200");
        assert_eq!(status(&v, true), "TTS 8X WH   MANUAL   BS 1200");
        assert_eq!(cooling(&v, true).as_deref(), Some("COOLING 0 %"));
        let r = sight_reticle(1600.0, 900.0, 6.0);
        // 2-mil ticks at 6 deg: 450 / tan(3 deg) = 8586 px/rad, 17.2 px per 2 mils: all twenty inside 0.9 R
        assert_eq!(r.ticks.len(), 20);
        assert_eq!(r.stadia.len(), 4);
        assert!((r.gap - 0.6e-3 * px_per_rad(900.0, 6.0)).abs() < 1e-12);
    }
}
