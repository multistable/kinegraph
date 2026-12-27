// SPDX-License-Identifier: Apache-2.0
//! The logger of the program (security §4): each record of the program's own, at its level or above, written as one JSON object on a line, `at`, `level` and `text` in that order, its texts escaped as the command line's line escapes them.
//!
//! A line is written whole, with one write and a flush, while the logger holds its stream, so that two threads never mix their lines, on the thread that says the record: a program whose standard error is not read waits on it. A write that the stream refuses is dropped, since nowhere is left to say it; the next record is written as if it had not been. A record's text is always UTF-8, since it is made as Rust's text, and a line feed in it is written as `\n`, so a line is one line whatever the record says.

use std::io::Write;
use std::sync::{Mutex, PoisonError, RwLock};

use log::{Level, LevelFilter, Log, Metadata, Record};
use serde_json::{Map, Value};

/// The program's name, the head of the target of each record of its own: its own, or `kinegraph_` and the name of one of its crates.
const PROGRAM: &str = "kinegraph";

/// What writes the program's log.
pub struct Logger {
    /// The least level that is written.
    level: RwLock<LevelFilter>,
    /// What gives the instant of a line, as the engine writes one (types §2.6).
    now: Box<dyn Fn() -> String + Send + Sync>,
    /// The stream that the lines are written on.
    out: Mutex<Box<dyn Write + Send>>,
}

impl Logger {
    /// Returns the logger that writes each line on `out`, at the instant that `now` gives, at `warn` until its level is set.
    pub fn new(
        now: impl Fn() -> String + Send + Sync + 'static,
        out: impl Write + Send + 'static,
    ) -> Self {
        Self {
            level: RwLock::new(LevelFilter::Warn),
            now: Box::new(now),
            out: Mutex::new(Box::new(out)),
        }
    }

    /// Sets the least level that it writes to `level`.
    pub fn set_level(&self, level: LevelFilter) {
        *self.level.write().unwrap_or_else(PoisonError::into_inner) = level;
    }

    /// Returns the line of `record`, ended by its line feed, or none where it is not written as JSON.
    fn line(&self, level: &str, record: &Record<'_>) -> Option<String> {
        let mut members = Map::new();
        members.insert("at".to_owned(), Value::String((self.now)()));
        members.insert("level".to_owned(), Value::String(level.to_owned()));
        members.insert("text".to_owned(), Value::String(record.args().to_string()));
        let mut line = output::written_json(&Value::Object(members)).ok()?;
        line.push('\n');
        Some(line)
    }
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        let level = *self.level.read().unwrap_or_else(PoisonError::into_inner);
        own(metadata.target()) && metadata.level() <= level && word(metadata.level()).is_some()
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let Some(line) = word(record.level()).and_then(|level| self.line(level, record)) else {
            return;
        };
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let _written = out.write_all(line.as_bytes()).and_then(|()| out.flush());
    }

    fn flush(&self) {
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let _flushed = out.flush();
    }
}

/// Returns whether `target`, a record's, is the program's own: its name, or `kinegraph_` and a crate's, whatever module follows.
fn own(target: &str) -> bool {
    let head = target.split("::").next().unwrap_or_default();
    head == PROGRAM
        || head
            .strip_prefix(PROGRAM)
            .is_some_and(|rest| rest.starts_with('_'))
}

/// Returns the word of `level` (command line §1 item 4), or none for `trace`, which no level of the program's writes.
const fn word(level: Level) -> Option<&'static str> {
    match level {
        Level::Error => Some("error"),
        Level::Warn => Some("warn"),
        Level::Info => Some("info"),
        Level::Debug => Some("debug"),
        Level::Trace => None,
    }
}

/// The logger of the process, once installed.
#[derive(Clone, Copy)]
pub struct Installed(&'static Logger);

impl Installed {
    /// Sets the least level that the logger writes to `level`, as the `log` facade asks it of the program's records too.
    pub fn set_level(self, level: LevelFilter) {
        self.0.set_level(level);
        log::set_max_level(level);
    }
}

/// Why a logger is not installed: the process has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInstalled;

/// Makes `logger` the logger of the process, for as long as the process runs, at the level that it holds.
///
/// # Errors
///
/// [`NotInstalled`] where the process has a logger already.
pub fn install(logger: Logger) -> Result<Installed, NotInstalled> {
    let level = *logger.level.read().unwrap_or_else(PoisonError::into_inner);
    let logger: &'static Logger = Box::leak(Box::new(logger));
    log::set_logger(logger).map_err(|_| NotInstalled)?;
    log::set_max_level(level);
    Ok(Installed(logger))
}
