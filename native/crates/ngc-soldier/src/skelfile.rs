//! The soldier's skeleton and motion as the crate reads them: `soldier.skel` and `soldier.clips`, our own small
//! binary formats written by `native/tools/soldier/motion.py` (committed under `native/assets/soldier/`, compiled
//! into the crate: no file, no JSON and no glTF reader at run time).
//!
//! All numbers little-endian; strings are a `u8` length and UTF-8 bytes; `f32` throughout; quaternions `(x, y, z, w)`.
//! The model frame is the body's glTF's: metres, Y up, the figure facing -Z, his right +X, the soles at y 0.
//!
//! **`soldier.skel`**
//! ```text
//! "NGCSKEL1"  u32 J (63)
//! J x { name, i16 parent (-1 = none; parents come first), f32x3 rest local translation, f32x4 rest local rotation }
//!       (the skin's joint order: joint i here is joint i of the GLB's skin; locals exactly the glTF nodes')
//! u8 n, n x u8   the middle level's joints (24)        u8 n, n x u8   the far level's joints (16)
//! the M16A1 (ngc-infantry weaponmodels/m16.rs anchors; the weapon's frame: origin the rear sight's aperture on
//! the sight line, -Z to the muzzle, +Y up): f32x3 grip, fore, butt, muzzle, cheek; f32 eye relief, length,
//! the right eye's offset along the eye bone's +X
//! f32x3 the shoulder pocket from the right shoulder joint (rest, model frame)
//! f32x3 x 4  the elbows' directions for the arms' IK: left standing, left prone, right standing, right prone
//! ```
//! **`soldier.clips`**
//! ```text
//! "NGCCLIP1"  u32 clip count  u32 J
//! per clip: name, u8 flags (1 loops, 2 has the rifle's frame, 4 the rifle sits at the eye), u32 frames n,
//!   f32 frames a second, f32 speed (m/s along -Z; 0 = in place),
//!   [flags & 2: f32x4 + f32x3 the rifle's frame relative to spine_03 (rotation, translation)],
//!   n x J x f32x4 local rotations (one hemisphere per joint along time),
//!   n x f32x3 the pelvis's local translation (its parent Root's frame), n x u8 contacts (bit 0 left foot planted,
//!   bit 1 right)
//! ```

use ngc_core::three::{Quaternion, Vector3};

/// `soldier.skel` as committed.
pub static SKEL_BYTES: &[u8] = include_bytes!("../../../assets/soldier/soldier.skel");
/// `soldier.clips` as committed.
pub static CLIPS_BYTES: &[u8] = include_bytes!("../../../assets/soldier/soldier.clips");

/// The skeleton: hierarchy and rest, the tiers' joint sets, the rifle's anchors.
#[derive(Clone, Debug)]
pub struct Skel {
    pub names: Vec<String>,
    pub parent: Vec<Option<usize>>,
    pub rest_t: Vec<Vector3>,
    pub rest_r: Vec<Quaternion>,
    /// The rest in the model frame (by forward kinematics of the locals).
    pub rest_world_r: Vec<Quaternion>,
    pub rest_world_p: Vec<Vector3>,
    pub mid: Vec<usize>,
    pub far: Vec<usize>,
    pub m16: Rifle,
    pub pocket: Vector3,
    /// Elbow directions for the arms' IK: `[side][prone]`, side 0 left, 1 right.
    pub elbow_pole: [[Vector3; 2]; 2],
}

/// A rifle's anchors in its own frame (origin the rear sight's aperture on the sight line, -Z to the muzzle, +Y up).
#[derive(Clone, Copy, Debug)]
pub struct Rifle {
    pub grip: Vector3,
    pub fore: Vector3,
    pub butt: Vector3,
    pub muzzle: Vector3,
    pub cheek: Vector3,
    pub eye_relief: f64,
    pub length: f64,
    /// The right eye (behind the sights) from the eye bone, along the bone's +X.
    pub right_eye_x: f64,
}

/// One clip: a loop or a pose of one frame.
#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub looped: bool,
    pub frames: usize,
    pub fps: f64,
    /// m/s along the model's -Z (the speed the clip was made for); 0 in place.
    pub speed: f64,
    /// The rifle's frame relative to spine_03, and whether the rifle sits at the eye (aimed: placed from the eye).
    pub weapon: Option<(Quaternion, Vector3, bool)>,
    pelvis: Vec<[f32; 3]>,
    contact: Vec<u8>,
    joints: usize,
    /// soldier4: the rotations as normalized f64 quaternions, made once at load (the pose reads them every tick)
    rot64: Vec<Quaternion>,
}

impl Clip {
    /// The cycle's length (s).
    pub fn duration(&self) -> f64 {
        self.frames as f64 / self.fps
    }
    /// Local rotation of joint `j` at frame `f`.
    pub fn rot(&self, f: usize, j: usize) -> Quaternion {
        self.rot64[f * self.joints + j]
    }
    /// A frame's rotations, every joint (soldier4).
    pub fn frame(&self, f: usize) -> &[Quaternion] {
        &self.rot64[f * self.joints..(f + 1) * self.joints]
    }
    /// The pelvis's local translation at frame `f`.
    pub fn pelvis(&self, f: usize) -> Vector3 {
        let p = self.pelvis[f];
        Vector3::new(p[0] as f64, p[1] as f64, p[2] as f64)
    }
    /// The contact bits at frame `f` (bit 0 left, bit 1 right).
    pub fn contact(&self, f: usize) -> u8 {
        self.contact[f]
    }
    /// For a looping clip at phase `ph` (0..1): the two frames and the blend between them.
    pub fn at_phase(&self, ph: f64) -> (usize, usize, f64) {
        if self.frames == 1 {
            return (0, 0, 0.0);
        }
        let x = ph.rem_euclid(1.0) * self.frames as f64;
        let a = (x.floor() as usize).min(self.frames - 1);
        let b = if a + 1 == self.frames { if self.looped { 0 } else { a } } else { a + 1 };
        (a, b, x - a as f64)
    }
}

/// The clips by name.
#[derive(Clone, Debug)]
pub struct Clips {
    pub clips: Vec<Clip>,
}

impl Clips {
    pub fn get(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.name == name)
    }
    pub fn index(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }
}

/// What can be wrong with a file.
#[derive(Debug, PartialEq, Eq)]
pub enum FileError {
    Magic,
    Short,
    Joints,
}

struct Rd<'a> {
    b: &'a [u8],
    at: usize,
}

impl Rd<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], FileError> {
        let s = self.b.get(self.at..self.at + n).ok_or(FileError::Short)?;
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, FileError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, FileError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn i16(&mut self) -> Result<i16, FileError> {
        let s = self.take(2)?;
        Ok(i16::from_le_bytes([s[0], s[1]]))
    }
    fn f32(&mut self) -> Result<f32, FileError> {
        let s = self.take(4)?;
        Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f(&mut self) -> Result<f64, FileError> {
        Ok(self.f32()? as f64)
    }
    fn v3(&mut self) -> Result<Vector3, FileError> {
        Ok(Vector3::new(self.f()?, self.f()?, self.f()?))
    }
    fn q(&mut self) -> Result<Quaternion, FileError> {
        Ok(Quaternion::new(self.f()?, self.f()?, self.f()?, self.f()?).normalize())
    }
    fn name(&mut self) -> Result<String, FileError> {
        let n = self.u8()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

impl Skel {
    pub fn parse(b: &[u8]) -> Result<Skel, FileError> {
        let mut r = Rd { b, at: 0 };
        if r.take(8)? != b"NGCSKEL1" {
            return Err(FileError::Magic);
        }
        let n = r.u32()? as usize;
        let (mut names, mut parent, mut rest_t, mut rest_r) = (vec![], vec![], vec![], vec![]);
        for k in 0..n {
            names.push(r.name()?);
            let p = r.i16()?;
            let p = if p < 0 { None } else { Some(p as usize) };
            if p.is_some_and(|p| p >= k) {
                return Err(FileError::Joints);
            }
            parent.push(p);
            rest_t.push(r.v3()?);
            rest_r.push(r.q()?);
        }
        let mut tier = || -> Result<Vec<usize>, FileError> {
            let n = r.u8()? as usize;
            Ok(r.take(n)?.iter().map(|&x| x as usize).collect())
        };
        let mid = tier()?;
        let far = tier()?;
        let m16 = Rifle {
            grip: r.v3()?,
            fore: r.v3()?,
            butt: r.v3()?,
            muzzle: r.v3()?,
            cheek: r.v3()?,
            eye_relief: r.f()?,
            length: r.f()?,
            right_eye_x: r.f()?,
        };
        let pocket = r.v3()?;
        let mut elbow_pole = [[Vector3::new(0.0, -1.0, 0.0); 2]; 2];
        for side in &mut elbow_pole {
            for p in side.iter_mut() {
                *p = r.v3()?;
            }
        }
        let mut s = Skel {
            names,
            parent,
            rest_t,
            rest_r,
            rest_world_r: vec![],
            rest_world_p: vec![],
            mid,
            far,
            m16,
            pocket,
            elbow_pole,
        };
        let (wr, wp) = s.fk(&s.rest_r, s.rest_t[1]);
        s.rest_world_r = wr;
        s.rest_world_p = wp;
        Ok(s)
    }

    /// The committed skeleton.
    pub fn load() -> Skel {
        Skel::parse(SKEL_BYTES).expect("soldier.skel")
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
    /// A joint's index by name (panics on an unknown name: the names are the asset's, fixed).
    pub fn i(&self, name: &str) -> usize {
        self.names.iter().position(|n| n == name).unwrap_or_else(|| panic!("no joint {name}"))
    }

    /// Forward kinematics: local rotations (the pelvis's translation given, every other joint's its rest) to model
    /// rotations and positions. Joint 1 is the pelvis (asserted by the tests).
    pub fn fk(&self, local: &[Quaternion], pelvis_t: Vector3) -> (Vec<Quaternion>, Vec<Vector3>) {
        let n = self.len();
        let mut wr = vec![Quaternion::IDENTITY; n];
        let mut wp = vec![Vector3::default(); n];
        self.fk_into(local, pelvis_t, &mut wr, &mut wp);
        (wr, wp)
    }

    /// Forward kinematics into the caller's buffers (soldier4: no allocation in the pose's tick).
    pub fn fk_into(&self, local: &[Quaternion], pelvis_t: Vector3, wr: &mut [Quaternion], wp: &mut [Vector3]) {
        for k in 0..self.len() {
            let t = if k == 1 { pelvis_t } else { self.rest_t[k] };
            match self.parent[k] {
                None => {
                    wr[k] = local[k];
                    wp[k] = t;
                }
                Some(p) => {
                    let pr = wr[p];
                    let pp = wp[p];
                    wr[k] = pr.multiply(local[k]);
                    wp[k] = pp + t.apply_quaternion(pr);
                }
            }
        }
    }

    /// Forward kinematics of the joints `range` (each joint's parent before it: the skin's order), the others left as
    /// they are: a limb's update after its locals changed (soldier4). The pelvis (joint 1) is not in any range here.
    pub fn fk_range(
        &self,
        range: std::ops::Range<usize>,
        local: &[Quaternion],
        wr: &mut [Quaternion],
        wp: &mut [Vector3],
    ) {
        for k in range {
            if let Some(p) = self.parent[k] {
                let pr = wr[p];
                let pp = wp[p];
                wr[k] = pr.multiply(local[k]);
                wp[k] = pp + self.rest_t[k].apply_quaternion(pr);
            }
        }
    }
}

impl Clips {
    pub fn parse(b: &[u8], joints: usize) -> Result<Clips, FileError> {
        let mut r = Rd { b, at: 0 };
        if r.take(8)? != b"NGCCLIP1" {
            return Err(FileError::Magic);
        }
        let n = r.u32()? as usize;
        if r.u32()? as usize != joints {
            return Err(FileError::Joints);
        }
        let mut clips = Vec::with_capacity(n);
        for _ in 0..n {
            let name = r.name()?;
            let flags = r.u8()?;
            let frames = r.u32()? as usize;
            let fps = r.f()?;
            let speed = r.f()?;
            let weapon = if flags & 2 != 0 { Some((r.q()?, r.v3()?, flags & 4 != 0)) } else { None };
            let mut rot = Vec::with_capacity(frames * joints);
            for _ in 0..frames * joints {
                rot.push([r.f32()?, r.f32()?, r.f32()?, r.f32()?]);
            }
            let mut pelvis = Vec::with_capacity(frames);
            for _ in 0..frames {
                pelvis.push([r.f32()?, r.f32()?, r.f32()?]);
            }
            let contact = r.take(frames)?.to_vec();
            let rot64 = rot
                .iter()
                .map(|q| Quaternion::new(q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64).normalize())
                .collect();
            clips.push(Clip {
                name,
                looped: flags & 1 != 0,
                frames,
                fps,
                speed,
                weapon,
                pelvis,
                contact,
                joints,
                rot64,
            });
        }
        Ok(Clips { clips })
    }

    /// The committed clips.
    pub fn load(joints: usize) -> Clips {
        Clips::parse(CLIPS_BYTES, joints).expect("soldier.clips")
    }
}

/// FNV-1a 64 of a byte string (the committed files' guard in the tests).
pub fn fnv64(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
