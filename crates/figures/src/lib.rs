//! SVG figures and CSV tables.
//!
//! The web page and the exporter call the same functions, so the report shows
//! the curves of the tool. Functions return text and write no file.
//!
//! A figure carries its assumptions and, in a separate block, the validity
//! flags of the model.

mod bars;
mod curves;
mod entry;
mod error;
mod map;
mod notes;
mod plot;
mod spectrum;
mod svg;
pub mod tables;

pub use bars::{Palette, comparison};
pub use curves::{assumptions, case_study, levels, ratios};
pub use entry::{Entry, reach};
pub use error::FigureError;
pub use map::{Basemap, ExclusionMap, METZ, Zone};
pub use notes::{mechanism, number, point_flags, study_flags};
pub use spectrum::spectrum;
pub use svg::{Style, escape_into};
