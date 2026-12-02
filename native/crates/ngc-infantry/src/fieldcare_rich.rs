//! Short-lived access to the real model. No borrow is held across a field-care host callback.
use crate::{medical::Medical, richmarine::RichMarine};
use std::{
    cell::{Ref, RefCell, RefMut},
    ops::{Deref, DerefMut},
    rc::Rc,
};
/// A care record may own its model (the original API) or retain the host's shared model.
/// Cloning a shared record clones only its handle; treatment uses the actual model and RNG.
pub trait CareRich: Clone + std::fmt::Debug {
    fn read(&self) -> RichRead<'_>;
    fn write(&mut self) -> RichWrite<'_>;
}
pub enum RichRead<'a> {
    Owned(&'a RichMarine),
    Shared(Ref<'a, RichMarine>),
}
impl Deref for RichRead<'_> {
    type Target = RichMarine;
    fn deref(&self) -> &RichMarine {
        match self {
            Self::Owned(r) => r,
            Self::Shared(r) => r,
        }
    }
}
pub enum RichWrite<'a> {
    Owned(&'a mut RichMarine),
    Shared(RefMut<'a, RichMarine>),
}
impl Deref for RichWrite<'_> {
    type Target = RichMarine;
    fn deref(&self) -> &RichMarine {
        match self {
            Self::Owned(r) => r,
            Self::Shared(r) => r,
        }
    }
}
impl DerefMut for RichWrite<'_> {
    fn deref_mut(&mut self) -> &mut RichMarine {
        match self {
            Self::Owned(r) => r,
            Self::Shared(r) => r,
        }
    }
}
impl CareRich for RichMarine {
    fn read(&self) -> RichRead<'_> {
        RichRead::Owned(self)
    }
    fn write(&mut self) -> RichWrite<'_> {
        RichWrite::Owned(self)
    }
}
impl CareRich for Rc<RefCell<RichMarine>> {
    fn read(&self) -> RichRead<'_> {
        RichRead::Shared(self.borrow())
    }
    fn write(&mut self) -> RichWrite<'_> {
        RichWrite::Shared(self.borrow_mut())
    }
}
pub enum MedicalRead<'a> {
    Owned(&'a Medical),
    Shared(Ref<'a, Medical>),
}
impl Deref for MedicalRead<'_> {
    type Target = Medical;
    fn deref(&self) -> &Medical {
        match self {
            Self::Owned(m) => m,
            Self::Shared(m) => m,
        }
    }
}
impl<'a> RichRead<'a> {
    pub(crate) fn medical(self) -> MedicalRead<'a> {
        match self {
            Self::Owned(r) => MedicalRead::Owned(&r.medical),
            Self::Shared(r) => MedicalRead::Shared(Ref::map(r, |r| &r.medical)),
        }
    }
}
pub enum MedicalWrite<'a> {
    Owned(&'a mut Medical),
    Shared(RefMut<'a, Medical>),
}
impl Deref for MedicalWrite<'_> {
    type Target = Medical;
    fn deref(&self) -> &Medical {
        match self {
            Self::Owned(m) => m,
            Self::Shared(m) => m,
        }
    }
}
impl DerefMut for MedicalWrite<'_> {
    fn deref_mut(&mut self) -> &mut Medical {
        match self {
            Self::Owned(m) => m,
            Self::Shared(m) => m,
        }
    }
}
impl<'a> RichWrite<'a> {
    pub(crate) fn medical(self) -> MedicalWrite<'a> {
        match self {
            Self::Owned(r) => MedicalWrite::Owned(&mut r.medical),
            Self::Shared(r) => MedicalWrite::Shared(RefMut::map(r, |r| &mut r.medical)),
        }
    }
}
