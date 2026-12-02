//! Named presentation calibration against the authored FIG aperture centres and blade tops.
//! Nominal source eye relief is retained. No weapon geometry, zero, shot direction or camera FOV changes.
use ngc_core::{
    jsmath as m,
    three::{Euler, Order, Quaternion, Vector3},
};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SightProfile {
    #[default]
    Source,
    /// Centre the actual rear aperture and front blade/reticle, retaining nominal eye relief.
    /// The M60 leaf deploys with ADS; the M203 arm receives a blade-top calibration.
    NativeAligned,
}

/// Weapon-local landmarks for the ready, deployed sights (not a reload or folded LAW).
/// Camera-space eye is the origin. These are sight references, not a third-person cheek-contact solution.
#[derive(Clone, Copy, Debug)]
pub struct SightLine {
    pub rear: Vector3,
    pub front: Vector3,
    pub eye_relief: f64,
}
pub(super) fn quadrant_correction() -> f64 {
    // Rear hole centre y=.006, front blade top y=.012, longitudinal separation .072.
    // Calibrate the hinged sight, retaining the M203 weapon's actual ballistic elevation.
    m::atan2(0.006, 0.072)
}
impl SightLine {
    /// FIG weapon classes: rifle/M16, mg/M60, gl/M203, law/M72, pistol/M1911.
    /// `elevation` is the current M203's sight_elevation(None); other classes ignore it.
    pub fn for_class(cls: &str, sight: &Value, elevation: f64) -> Option<Self> {
        let (rear, front) = match cls {
            "rifle" => (Vector3::ZERO, Vector3::new(0.0, 0.0, -0.5)),
            "mg" => (Vector3::new(0.0, 0.0, -0.01), Vector3::new(0.0, -0.002, -0.551)),
            "pistol" => (Vector3::new(0.0, 0.0, 0.003), Vector3::new(0.0, 0.0, -0.1735)),
            "law" => (Vector3::ZERO, Vector3::new(0.0, 0.0, -0.34)),
            "gl" => {
                // The metadata rear/front omit the pivot's z offset. Use actual quadrant-arm geometry.
                let pivot = Vector3::new(-0.03, -0.004, -0.02);
                let q = Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), -elevation - quadrant_correction());
                (
                    pivot.add(Vector3::new(0.0, 0.006, 0.006).apply_quaternion(q)),
                    pivot.add(Vector3::new(0.0, 0.012, -0.066).apply_quaternion(q)),
                )
            }
            _ => return None,
        };
        Some(Self { rear, front, eye_relief: sight["eyeRelief"].as_f64()? })
    }
    /// A rigid weapon pose whose authored same-X sight points lie on camera -Z, rear eye_relief away.
    pub fn placement(self) -> (Vector3, Quaternion) {
        let d = self.front.sub(self.rear);
        let pitch = m::atan2(-d.y, -d.z);
        let q = Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), pitch);
        (Vector3::new(0.0, 0.0, -self.eye_relief).sub(self.rear.apply_quaternion(q)), q)
    }
    pub(super) fn values(self, yaw: f64, pitch: f64) -> [f64; 6] {
        let (p, q) = self.placement();
        let relative = Quaternion::from_euler(Euler::new(pitch, yaw, 0.0, Order::YXZ));
        let p = p.apply_quaternion(relative);
        [p.x, p.y, p.z, Euler::from_quaternion(q, Order::YXZ).x, 0.0, 0.0]
    }
}
