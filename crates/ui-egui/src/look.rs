//! How Promail looks and moves: colours and type, icons drawn in code, widgets and a
//! drop-down's keys, motion, fonts (the interface's, and the computer's to write in), thumbnails,
//! background work's progress, and right-to-left text.

pub mod bidi;
pub mod craft_fonts;
pub(crate) mod drop_down;
pub mod faces;
pub(crate) mod fields;
pub mod icons;
// Points of drawings, some near π by chance.
#[allow(clippy::approx_constant)]
mod icons_phosphor;
pub mod mail_fonts;
pub mod motion;
pub(crate) mod pdf_text;
pub(crate) mod people_box;
pub(crate) mod photos;
pub(crate) mod progress;
pub mod sizes;
pub mod theme;
pub(crate) mod thumbs;
pub(crate) mod widgets;
