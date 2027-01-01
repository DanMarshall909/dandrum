//! What the studio host knows of a studio: the folder that a musician keeps their
//! patches, script and pages in, as its `studio.yaml` describes it.

mod description;
pub mod ffi;

#[cfg(test)]
mod description_tests;
#[cfg(test)]
mod ffi_tests;
#[cfg(test)]
mod test_folder;

pub use dandrum_note_scheduler as note_scheduler;
pub use description::{Description, FILE, Track, VERSION, Window, page_file};
