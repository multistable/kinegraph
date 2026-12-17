// SPDX-License-Identifier: Apache-2.0
//! The files of the web page that the program serves, embedded when it is built.
//!
//! The page is built once, outside Cargo, into `ui/bundle/files/`, so that building the Rust workspace needs no Node. A debug build that finds no bundle embeds one page in its place, which says so and gives the commands that build one. A release build that finds none fails with the same commands, so that no program is released without its page. That holds for every release build: one from a clone, and `cargo install` from git.

/// A file of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct File {
    /// Its path, from the page's root and with no slash before it, such as `index.html`.
    pub path: &'static str,
    /// Its media type, as the header `content-type` gives it.
    pub media_type: &'static str,
    /// What it holds.
    pub bytes: &'static [u8],
}

/// Every file of the page, in the order of their paths, as the build script wrote them.
static FILES: &[File] = include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// Returns the file of the page at `path`, or none where the page has no such file. There is always one at `index.html`.
///
/// # Examples
///
/// ```
/// let page = kinegraph_ui_files::file("index.html").ok_or("the page has an index")?;
/// assert_eq!(page.media_type, "text/html; charset=utf-8");
/// assert_eq!(kinegraph_ui_files::file("../Cargo.toml"), None);
/// # Ok::<(), &str>(())
/// ```
#[must_use]
pub fn file(path: &str) -> Option<&'static File> {
    FILES.iter().find(|file| file.path == path)
}
