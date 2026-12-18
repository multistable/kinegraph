// SPDX-License-Identifier: Apache-2.0
//! Picks the files that the crate embeds, and writes the table of them.
//!
//! They are those of the bundle, which is built outside Cargo into `ui/bundle/files/`. Where there is none, a debug build embeds one page that says so, and a release build fails: both give the commands that build it.

use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// The command that installs what builds the bundle, run from the repository's root.
const INSTALL: &str = "pnpm --dir ui install --frozen-lockfile";

/// The command that builds the bundle, run after [`INSTALL`] from the same place.
const BUILD: &str = "pnpm --dir ui --recursive run build";

fn main() {
    if let Err(error) = embedded() {
        println!("cargo::error={error}");
    }
}

/// Writes the table of the files that the crate embeds to `files.rs`, in Cargo's folder for what a script writes.
///
/// # Errors
///
/// Where a release build finds no bundle, where the bundle is not whole ([`whole`]) or holds a file of no known type, and where a file is not read or written.
fn embedded() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    // Cargo runs a script that was compiled in another checkout, where the two share a `target/` or one is a copy of the other. So the script asks where it runs, and not where it was compiled. And the watched path goes through the crate's own folder: Cargo then sees that it is another checkout's, and runs the script again.
    let bundle = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?).join("../../../ui/bundle");
    // The folder around the files is in the repository, so it is always there. While a path that it watches is missing, Cargo runs the script again at every build.
    println!("cargo::rerun-if-changed={}", bundle.display());
    let folder = bundle.join("files");
    let files = if folder.join("index.html").is_file() {
        let files = files(&folder)?;
        whole(&fs::read_to_string(folder.join("index.html"))?, &files)?;
        files
    } else if std::env::var("PROFILE")? == "release" {
        return Err(format!(
            "a release build embeds the web page, and `ui/bundle/files/` holds none: from the repository's root, run `{INSTALL}`, then `{BUILD}`"
        )
        .into());
    } else {
        let folder = out.join("no-bundle");
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("index.html"), no_bundle())?;
        files(&folder)?
    };
    fs::write(out.join("files.rs"), table(&files)?)?;
    Ok(())
}

/// Refuses a bundle whose `index` names a file that is not among its `files`, or names none: a browser would show an empty page.
fn whole(index: &str, files: &[(String, PathBuf)]) -> Result<(), String> {
    let named: Vec<&str> = ["src=\"/", "href=\"/"]
        .iter()
        .flat_map(|attribute| index.split(attribute).skip(1))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    if named.is_empty() {
        return Err(format!(
            "the bundle's `index.html` names no script: build the bundle again, with `{BUILD}`"
        ));
    }
    match (named.iter()).find(|named| !files.iter().any(|(path, _)| path == *named)) {
        None => Ok(()),
        Some(missing) => Err(format!(
            "the bundle's `index.html` names `{missing}`, and the bundle holds no such file: build it again, with `{BUILD}`"
        )),
    }
}

/// Returns the page of a build with no bundle.
fn no_bundle() -> String {
    format!(
        "<!doctype html>
<html lang=\"en\">
<meta charset=\"utf-8\">
<title>kinegraph</title>
<h1>kinegraph</h1>
<p>This build of the program holds no web page. To give it one, run these from the repository's root, then build the program again:</p>
<pre>{INSTALL}
{BUILD}</pre>
<p><a href=\"/v1/describe\">What the program says of itself</a> is served without one.</p>
</html>
"
    )
}

/// Returns every file under `folder`, in the order of their names: its path from there, and its place on the disk.
fn files(folder: &Path) -> Result<Vec<(String, PathBuf)>, Box<dyn Error>> {
    let mut places = Vec::new();
    walk(folder, &mut places)?;
    places.sort();
    let mut files = Vec::new();
    for place in places {
        files.push((text(place.strip_prefix(folder)?)?.to_owned(), place));
    }
    Ok(files)
}

/// Returns the table of `files`, as the Rust expression that the crate includes.
fn table(files: &[(String, PathBuf)]) -> Result<String, Box<dyn Error>> {
    let mut rows = String::new();
    for (path, place) in files {
        let (media_type, place) = (media_type(path)?, text(place)?);
        writeln!(
            rows,
            "File {{ path: {path:?}, media_type: {media_type:?}, bytes: include_bytes!({place:?}) }},"
        )?;
    }
    Ok(format!("&[\n{rows}]\n"))
}

/// Returns `path` as text.
fn text(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("the path {} is no text", path.display()))
}

/// Adds every file under `folder`, at any depth, to `places`.
fn walk(folder: &Path, places: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let place = entry?.path();
        if place.is_dir() {
            walk(&place, places)?;
        } else {
            places.push(place);
        }
    }
    Ok(())
}

/// Returns the media type of the file at `path`, by its ending.
///
/// # Errors
///
/// Where the ending is not listed here: a browser refuses a script or a style of the wrong type, and shows an empty page.
fn media_type(path: &str) -> Result<&'static str, String> {
    match path.rsplit_once('.') {
        Some((_, "html")) => Ok("text/html; charset=utf-8"),
        Some((_, "js")) => Ok("text/javascript; charset=utf-8"),
        Some((_, "md")) => Ok("text/markdown; charset=utf-8"),
        Some(_) | None => Err(format!(
            "the bundle holds `{path}`, and the build script of `kinegraph-ui-files` knows no media type for it: add its ending there"
        )),
    }
}
