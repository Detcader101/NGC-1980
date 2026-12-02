//! Authored FP presentation sockets; gameplay/model anchors retain their source authority.
use ngc_core::three::{Euler, Matrix4, Quaternion, Vector3};
#[derive(Clone, Copy, Debug)]
pub struct Socket {
    pub rotation: Quaternion,
    pub offset: [f64; 3],
    pub grip_r: f64,
    pub trigger: bool,
    pub thumb: &'static str,
}
fn frame(back: [f64; 3], thumb: [f64; 3]) -> Quaternion {
    let x = Vector3::new(back[0], back[1], back[2]).normalize();
    let y = Vector3::new(thumb[0], thumb[1], thumb[2]).normalize();
    let z = x.cross(y).normalize();
    let y = z.cross(x);
    Quaternion::from_rotation_matrix(&Matrix4::make_basis(x, y, z))
}
pub fn hand_socket(key: &str, side: &str, anchor: &str, has_launcher: bool) -> Option<Socket> {
    let under_l = frame([0.0, 1.0, 0.0], [-0.65, 0.0, -0.76]);
    let under_r = frame([0.0, -1.0, 0.0], [0.65, 0.0, -0.76]);
    let (rotation, offset, grip_r, thumb) = if anchor == "fore" && side == "L" {
        match key {
            "M16A1" => {
                if has_launcher {
                    (under_l, [0.0, -0.058, 0.020], 0.029, "m203")
                } else {
                    (under_l, [0.0, 0.0, 0.055], 0.028, "wrap")
                }
            }
            "M60" => (under_l, [0.0, 0.045, 0.105], 0.033, "wrap"),
            "M1911A1" => (Quaternion::from_euler(Euler::xyz(-0.3, 0.0, 0.0)), [0.012, -0.008, -0.018], 0.030, "wrap"),
            "M72A2" => (under_l, [0.028, 0.01, 0.055], 0.041, "law"),
            _ => return None,
        }
    } else if key == "M72A2" && side == "R" && anchor == "grip" {
        (under_r, [-0.028, 0.0, 0.09], 0.041, "law")
    } else {
        return None;
    };
    Some(Socket { rotation, offset, grip_r, trigger: false, thumb })
}
