// SPDX-License-Identifier: Apache-2.0
//! Word that a file under the project's folder changed, from the system's own watcher of files (project §5).
//!
//! Word only wakes `dev` to judge how the files stand: what the word says is not read. The watcher hands each word to a channel; `dev` waits for the next on a thread of the runtime's pool, then takes every word that has come with it, so that the words of one change are taken together and judged once, with no timer. The watcher is asked for the words that tell of a change, and for none of an open, which `dev`'s own look makes; and it follows no link. A word that is the watcher's error is said at `warn` in `dev`'s log, by its kind alone ([`kind`]), the limit on watched folders by a word of its own, and wakes `dev` as any word does. Once the watcher is dropped, the channel closes, and the wait ends.

use std::future::Future as _;
use std::path::Path;
use std::pin::Pin;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::task::{Context, Poll};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::task::{JoinHandle, spawn_blocking};

/// A word of the watcher: that something changed, or its error.
type Word = notify::Result<notify::Event>;

/// The watcher of a project's folder, and the wait for its next word.
pub struct Watched {
    /// The system's watcher, which watches the folder and all that is under it while it is held.
    watcher: Option<RecommendedWatcher>,
    /// The channel of its words, where no wait holds it.
    words: Option<Receiver<Word>>,
    /// The wait for the next word, which gives the channel back with it.
    waiting: Option<JoinHandle<(Receiver<Word>, Option<Word>)>>,
}

/// What the watcher said since `dev` last asked.
pub(crate) struct Woken {
    /// The kind of each error that it gave, in their order.
    pub(crate) errors: Vec<&'static str>,
}

/// The word of the watcher's error that the system's limit on what one user watches is reached: `dev`'s own, in the form of [`cli_log::KINDS`]' words, which name the system's own kinds alone. The watcher gives it as it watches the folder, where the folder and those under it are more than the limit lets it watch, and later as a word's error, where a folder that comes past the limit cannot be watched.
const WATCH_LIMIT: &str = "watch_limit_reached";

/// Returns the word of the kind of the watcher's `error`: `watch_limit_reached` where the system's limit on what one user watches is reached; otherwise that of the system's error that it holds, as [`cli_log::kind_of`] says it, or [`cli_log::OTHER`].
#[must_use]
pub fn kind(error: &notify::Error) -> &'static str {
    match &error.kind {
        notify::ErrorKind::Io(error) => cli_log::kind_of(error),
        notify::ErrorKind::PathNotFound => cli_log::kind_of(&std::io::ErrorKind::NotFound.into()),
        notify::ErrorKind::MaxFilesWatch => WATCH_LIMIT,
        notify::ErrorKind::Generic(_)
        | notify::ErrorKind::WatchNotFound
        | notify::ErrorKind::InvalidConfig(_)
        | notify::ErrorKind::WatchStartFailed
        | _ => cli_log::OTHER,
    }
}

/// Returns what the program says on standard error where the watcher of the folder cannot be made for `error`, by its kind ([`kind`]), with what an author can do where the system's limit on watched folders is reached.
#[must_use]
pub fn unwatched(error: &notify::Error) -> String {
    let kind = kind(error);
    match &error.kind {
        notify::ErrorKind::MaxFilesWatch => format!(
            "cannot watch the project's folder: {kind}: the system's limit on watched folders is reached: raise it (on Linux, fs.inotify.max_user_watches)"
        ),
        notify::ErrorKind::Io(_)
        | notify::ErrorKind::PathNotFound
        | notify::ErrorKind::Generic(_)
        | notify::ErrorKind::WatchNotFound
        | notify::ErrorKind::InvalidConfig(_)
        | notify::ErrorKind::WatchStartFailed
        | _ => format!("cannot watch the project's folder: {kind}"),
    }
}

/// Returns the watcher of `folder` and of all that is under it.
///
/// # Errors
///
/// What the system said, where it makes no watcher of the folder.
pub fn watched(folder: &Path) -> Result<Watched, notify::Error> {
    let (word, words) = channel();
    Ok(Watched {
        watcher: Some(watcher(folder, word)?),
        words: Some(words),
        waiting: None,
    })
}

/// Returns the system's watcher of `folder` and of all that is under it, which hands each of its words to `word`. It is asked for the kinds of word that tell of a change alone, so that `dev`'s own look at the folder, which opens it, does not wake it; and it follows no link, as `dev` answers none of what a link names (project §5).
fn watcher(folder: &Path, word: Sender<Word>) -> notify::Result<RecommendedWatcher> {
    let asked = notify::Config::default()
        .with_event_kinds(notify::EventKindMask::CORE)
        .with_follow_symlinks(false);
    let mut watcher = RecommendedWatcher::new(word, asked)?;
    watcher.watch(folder, RecursiveMode::Recursive)?;
    Ok(watcher)
}

impl Watched {
    /// Returns, where a word has come, what the watcher said with it and since; and waits for the next otherwise. A watcher that no longer gives words wakes `dev` no more.
    pub(crate) fn poll_woken(&mut self, context: &mut Context<'_>) -> Poll<Woken> {
        if let Some(words) = self.words.take() {
            self.waiting = Some(spawn_blocking(move || {
                let word = words.recv().ok();
                (words, word)
            }));
        }
        let Some(waiting) = self.waiting.as_mut() else {
            return Poll::Pending;
        };
        let Poll::Ready(given) = Pin::new(waiting).poll(context) else {
            return Poll::Pending;
        };
        self.waiting = None;
        let Ok((words, Some(first))) = given else {
            return Poll::Pending;
        };
        let errors = std::iter::once(first)
            .chain(words.try_iter())
            .filter_map(|word| word.err().map(|error| kind(&error)))
            .collect();
        self.words = Some(words);
        Poll::Ready(Woken { errors })
    }

    /// Stops watching, so that the wait for the next word ends.
    pub(crate) fn stop(&mut self) {
        self.watcher = None;
    }
}

#[cfg(test)]
mod tests;
