// SPDX-License-Identifier: Apache-2.0
//! The files that the pages of the specification show, against the schemas.

use std::path::Path;

use serde_json::Value;

use crate::schemas::File;

/// Returns each block of JSON that a page of `docs/spec` shows and that is a whole file, with the page's name.
///
/// A block that is not JSON alone, such as two nodes side by side, is a part of a file and is left out.
fn shown() -> std::io::Result<Vec<(String, File, Value)>> {
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/spec");
    let mut pages = Vec::new();
    for entry in std::fs::read_dir(&spec)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "md") {
            pages.push(path);
        }
    }
    pages.sort();
    let mut shown = Vec::new();
    for page in pages {
        let name = page.display().to_string();
        let mut block: Option<String> = None;
        for line in std::fs::read_to_string(&page)?.lines() {
            if let Some(json) = block.as_mut() {
                if line == "```" {
                    if let Ok(value) = serde_json::from_str::<Value>(json)
                        && let Some(file) = File::of(&value)
                    {
                        shown.push((name.clone(), file, value));
                    }
                    block = None;
                } else {
                    json.push_str(line);
                    json.push('\n');
                }
            } else if line == "```json" {
                block = Some(String::new());
            }
        }
    }
    Ok(shown)
}

/// Every whole document, manifest, lock file and scenario that the specification shows passes its schema.
///
/// Scenario: each block of JSON on the pages of `docs/spec` that is a document, a manifest, a lock file or a scenario is validated against the schema that the crate generates for the file.
///
/// Expected behavior:
/// - the pages show at least one document, the document page's, four manifests, the manifest page's three and the providers page's, and one scenario, the scenario page's;
/// - each passes its schema.
#[test]
fn every_file_that_the_pages_show_passes_its_schema() {
    let shown = shown().unwrap();
    let count = |kind| shown.iter().filter(|(_, file, _)| *file == kind).count();

    assert!(
        count(File::Document) >= 1,
        "no document was found on the pages"
    );
    assert!(
        count(File::Manifest) >= 4,
        "fewer than four manifests were found on the pages"
    );
    assert!(
        count(File::Scenario) >= 1,
        "no scenario was found on the pages"
    );
    for (page, file, value) in &shown {
        let complaints = file.complaints(value).unwrap();
        assert!(
            complaints.is_empty(),
            "{page}: the {file:?} that it shows: {complaints:?}"
        );
    }
}
