//! Wire Lab: a free wire-jewellery design core (parts, bend data, decomposition).
//!
//! Everything is in millimetres: x to the right, y down, z towards you.

pub mod bead;
pub mod card;
pub mod checks;
pub mod coil;
pub mod design;
pub mod edit;
pub mod explode;
pub mod history;
pub mod library;
pub mod partial;
pub mod pick;
pub mod ring;
pub mod samples;
pub mod scene;
pub mod steps;
pub mod vec3;
pub mod view;
pub mod wire;

pub use vec3::V3;
