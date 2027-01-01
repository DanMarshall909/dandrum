//! What the studio host knows of a studio: the folder that a musician keeps their
//! patches, script and pages in, as its `studio.yaml` describes it, and the program
//! that runs beside the host to serve the pages and run the script.

mod description;
pub mod ffi;
pub mod process;

#[cfg(test)]
mod description_tests;
#[cfg(test)]
mod ffi_tests;
#[cfg(test)]
mod process_tests;
#[cfg(test)]
mod test_folder;

pub use dandrum_note_scheduler as note_scheduler;
pub use description::{Description, FILE, Track, VERSION, Window, page_file};
