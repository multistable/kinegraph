// SPDX-License-Identifier: Apache-2.0
//! What the caller gave, as a leaf takes it: a text, cut as a line carries it (command line §10 item 3), and a file that the caller names, read as text from the folder that the program was started in (command line §5).

mod cut;
mod file;

pub use cut::{carried, cut, cut_path};
pub use file::{NotText, file_text, file_text_within, read_within, resolved};
