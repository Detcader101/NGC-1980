//! NGC-1980 native: the aircraft models, built in code as the JS builds them, returned as data
//! ([`ngc_geo::Model`]: the object tree, the meshes, the materials). Engine-free; the program turns a model into
//! what its engine draws.
//!
//! The UH-1H first (docs/ngc1980/native-briefs/models-huey.md), then the fixed-wing aircraft (models-jets.md): the
//! F-14A first.

pub mod ah1tmodel;
pub mod ah1ttrace;
pub mod c130model;
pub mod c130trace;
pub mod ch46model;
pub mod ch46trace;
pub mod ch53dmodel;
pub mod ch53dtrace;
pub mod f14trace;
pub mod fa18trace;
pub mod gaugekit;
pub mod hornetgeo;
pub mod hueycabin;
pub mod hueycockpit;
pub mod hueydraw;
pub mod hueygeo;
pub mod hueyhifi;
pub mod hueymodel;
pub mod hueyrefit;
pub mod hueysight;
pub mod hueytex;
pub mod jetcockpit;
pub mod jetdraw;
pub mod jetmodel;
pub mod jetupdate;
pub mod lod;
pub mod loftsurf;
pub mod markings;
pub mod measure;
pub mod meshkit;
pub mod mv22model;
pub mod raycast;
pub mod rotarykit;
pub mod rwmodel;
pub mod rwrscope;
pub mod sr71cockpit;
pub mod sr71draw;
pub mod sr71geo;
pub mod sr71model;
pub mod sr71pit;
pub mod sr71pittrace;
pub mod sr71trace;
pub mod stationtable;
pub mod storesgeo;
pub mod tomcatcockpit;
pub mod tomcatdraw;
pub mod tomcatgeo;
pub mod tomcatmodel;
pub mod tomcatupdate;
pub mod uh1panels;
pub mod uh1trace;
pub mod waspmodel;
