// SPDX-License-Identifier: Apache-2.0
//! What the tests of SQLite's crate and of the adapters over it share of a damaged database: every page past those that hold its schema overwritten, so that it opens and its rows cannot be read. It stands once, here, and the adapters' tests include it by its path.

use std::fs;
use std::path::Path;

/// The size of a page of a database that SQLite makes, which `kinegraph-sqlite` does not change.
const PAGE: usize = 4096;

/// Overwrites with `0xff` every page of the database file at `path` but those that hold its schema, once every connection to it is closed, so that no write-ahead log is left. The schema is held by the first page; where it does not fit there, the first page is the root of its tree, and the pages that it points to hold it, each a leaf.
pub(crate) fn damaged_past_its_schema(path: &Path) {
    assert!(!path.with_extension("db-wal").exists());
    let mut file = fs::read(path).unwrap();
    assert!(file.len() > PAGE, "{} bytes", file.len());
    let schema = schema_pages(&file);
    for (number, page) in file.chunks_mut(PAGE).enumerate() {
        if !schema.contains(&(number + 1)) {
            page.fill(0xff);
        }
    }
    fs::write(path, file).unwrap();
}

/// Returns the numbers, from 1, of the pages of `file` that hold the schema: the first, and the leaves that it points to where it is an interior page of the schema's table.
fn schema_pages(file: &[u8]) -> Vec<usize> {
    let header = 100;
    let number = |at: usize| {
        usize::try_from(u32::from_be_bytes(file[at..at + 4].try_into().unwrap())).unwrap()
    };
    let twice = |at: usize| usize::from(u16::from_be_bytes([file[at], file[at + 1]]));
    match file[header] {
        0x0d => vec![1],
        0x05 => {
            let cells = twice(header + 3);
            let mut pages = vec![1, number(header + 8)];
            pages.extend((0..cells).map(|cell| number(twice(header + 12 + 2 * cell))));
            for page in &pages[1..] {
                assert_eq!(file[(page - 1) * PAGE], 0x0d, "page {page} is no leaf");
            }
            pages
        }
        kind => panic!("the first page is of the kind {kind}, no page of a table"),
    }
}
