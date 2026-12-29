// SPDX-License-Identifier: Apache-2.0
//! The lines that a library says, kept by the thread that said them, for the tests that stand beside its loop: each runs its worker on a runtime of one thread, the test's own.
//!
//! The tests of `kinegraph-sdk` and of `kinegraph-sdk-temporal` read this file, so it names nothing of either.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, ThreadId};

use log::{Level, LevelFilter, Log, Metadata, Record};

/// The lines that the library said, each with the thread that said it and its level.
static SAID: Mutex<Vec<(ThreadId, Level, String)>> = Mutex::new(Vec::new());

/// The logger of the tests, which keeps each line that the library says, and no record of another crate's: a record is the library's where its target is the crate, or a module of it.
struct Kept;

/// Returns whether a record of `target` is the library's own, by the crate's name as the build gives it.
fn own(target: &str) -> bool {
    let crate_name = env!("CARGO_CRATE_NAME");
    target == crate_name
        || target
            .strip_prefix(crate_name)
            .is_some_and(|rest| rest.starts_with("::"))
}

impl Log for Kept {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        own(metadata.target())
    }

    fn log(&self, record: &Record<'_>) {
        if own(record.target()) {
            (SAID.lock().unwrap_or_else(PoisonError::into_inner)).push((
                thread::current().id(),
                record.level(),
                record.args().to_string(),
            ));
        }
    }

    fn flush(&self) {}
}

/// Returns the lines that the library said on the test's thread, each with its level, after installing the tests' logger where none is.
pub(crate) fn said() -> Vec<(Level, String)> {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        log::set_logger(&Kept).unwrap();
        log::set_max_level(LevelFilter::Trace);
    });
    let here = thread::current().id();
    (SAID.lock().unwrap_or_else(PoisonError::into_inner).iter())
        .filter(|(thread, _, _)| *thread == here)
        .map(|(_, level, line)| (*level, line.clone()))
        .collect()
}
