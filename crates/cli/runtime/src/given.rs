// SPDX-License-Identifier: Apache-2.0
//! What the caller gave, as a leaf takes it: a text, cut as a line carries it (command line §10 item 3); a file that the caller names, read as text from the folder that the program was started in (command line §5); the files that a leaf takes of the paths that it is given, and the one folder that a leaf takes (command line §8).

mod alone;
mod cut;
mod file;
mod folder;

pub use alone::one_folder;
pub use cut::{carried, cut, cut_path};
pub use file::{
    NO_START_FOLDER, NotText, file_text, file_text_within, file_toml, read_within, resolved,
};
pub use folder::{path_judged, read_in_folder, read_taken, same_file};
