// SPDX-License-Identifier: Apache-2.0
//! The lines that the use cases say, kept by a logger that the tests set once for the whole program, each with its level and the thread that said it; a test reads those that hold a text of its own, such as a run's id or a digest, since the tests run at once, or, of a line that holds none, those of its own thread.

use std::sync::{Mutex, Once, PoisonError};
use std::thread::{self, ThreadId};

use log::{Level, LevelFilter, Log, Metadata, Record};

/// The logger that keeps each line said.
struct Kept(Mutex<Vec<(ThreadId, Level, String)>>);

impl Log for Kept {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        (self.0.lock().unwrap_or_else(PoisonError::into_inner)).push((
            thread::current().id(),
            record.level(),
            record.args().to_string(),
        ));
    }

    fn flush(&self) {}
}

/// The one logger of the program.
static KEPT: Kept = Kept(Mutex::new(Vec::new()));

/// Sets the logger, once.
static SET: Once = Once::new();

/// Keeps every line said from now on, where they are not kept already.
pub(crate) fn listen() {
    SET.call_once(|| {
        log::set_logger(&KEPT).unwrap();
        log::set_max_level(LevelFilter::Trace);
    });
}

/// Returns each line said since [`listen`] was first called that holds `text`, with its level, in the order said.
pub(crate) fn said_with(text: &str) -> Vec<(Level, String)> {
    said_by(None, text)
}

/// Returns the lines that [`said_with`] gives of `text`, those that `thread` said alone where one is given.
pub(crate) fn said_by(thread: Option<ThreadId>, text: &str) -> Vec<(Level, String)> {
    (KEPT.0.lock().unwrap_or_else(PoisonError::into_inner).iter())
        .filter(|(by, _, line)| thread.is_none_or(|thread| thread == *by) && line.contains(text))
        .map(|(_, level, line)| (*level, line.clone()))
        .collect()
}
