//! Computation core of the DAB+ and POCSAG compatibility study.
//!
//! `docs/MODEL.md` defines the equations and `docs/ASSUMPTIONS.md` the default
//! values. This crate has no dependency, reads no file and draws nothing.
//!
//! [`Model::new`] validates a [`Study`]. A [`Model`] then evaluates points and
//! protection distances without error: every value it returns is finite.

#![deny(clippy::pedantic, clippy::as_conversions, clippy::indexing_slicing)]

pub mod defaults;
mod error;
mod geo;
mod grid;
mod height;
mod mask;
mod model;
mod pattern;
mod propagation;
mod protection;
mod selectivity;
mod solver;
mod study;
mod units;

pub use error::PhysicsError;
pub use geo::{Geographic, LocalFrame};
pub use grid::{Grid, Layout};
pub use height::{Height, Sight};
pub use mask::EmissionMask;
pub use model::{Assessment, Case, Domain, Emissions, Mechanism, Model, Noise, Side};
pub use pattern::{HorizontalPattern, Position};
pub use propagation::LogDistance;
pub use protection::{Limit, Protection, Reach, TwoSided};
pub use selectivity::SelectivityCurve;
pub use solver::Contour;
pub use study::{Blocking, Criterion, DabTransmitter, NoiseLimit, PocsagTransmitter, Receiver};
pub use study::Study;
pub use units::{Db, Dbi, Dbm, Hertz, Metres};
