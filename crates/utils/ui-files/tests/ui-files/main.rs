// SPDX-License-Identifier: Apache-2.0
//! The embedded files against the bundle that stands in the repository now, or against its absence: the tests hold with and without one.

use std::path::{Path, PathBuf};

use kinegraph_ui_files::file;

/// Returns the folder of the bundle.
fn bundle() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../ui/bundle/files")
}

/// The page's index is the bundle's where there is one, and otherwise says that there is none and how to build it.
///
/// Scenario: the repository as it stands, with or without a bundle in `ui/bundle/files/`.
///
/// Expected behavior:
/// - with a bundle, the index holds the bytes of the bundle's own;
/// - with none, it says that the build holds no web page, and gives both commands that build one;
/// - either way, it is HTML.
#[test]
fn the_index_is_the_bundles_or_says_that_there_is_none() {
    let index = file("index.html").unwrap();

    if let Ok(bundled) = std::fs::read(bundle().join("index.html")) {
        assert_eq!(index.bytes, bundled);
    } else {
        let page = std::str::from_utf8(index.bytes).unwrap();
        for said in [
            "holds no web page",
            "pnpm --dir ui install --frozen-lockfile",
            "pnpm --dir ui --recursive run build",
        ] {
            assert!(page.contains(said), "the page does not say `{said}`");
        }
    }
    assert_eq!(index.media_type, "text/html; charset=utf-8");
}

/// Every script that the bundle holds is embedded, with a type that a browser runs, and a path that names no file gives none.
///
/// Scenario: each file of the bundle's folder `assets`, where there is a bundle; then paths of no file: the root, a folder, the index with a slash before it, and one that leaves the page's folder.
///
/// Expected behavior:
/// - each script is given with its own bytes, as JavaScript;
/// - each of the other paths gives none.
#[test]
fn each_script_is_embedded_and_no_other_path_gives_a_file() {
    for entry in std::fs::read_dir(bundle().join("assets"))
        .into_iter()
        .flatten()
    {
        let place = entry.unwrap().path();
        let name = place.file_name().unwrap().to_str().unwrap();
        let embedded = file(&format!("assets/{name}")).unwrap();

        assert_eq!(embedded.bytes, std::fs::read(&place).unwrap(), "{name}");
        assert_eq!(embedded.media_type, "text/javascript; charset=utf-8");
    }

    let none = ["", "assets", "/index.html", "../files/index.html"].map(file);
    assert_eq!(none, [None; 4]);
}
