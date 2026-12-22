// SPDX-License-Identifier: Apache-2.0
//! What a worker is handed and where it finds its secrets, as the tests make them: an attempt at a job of the shop's space, and a folder of secrets of the test's own.

use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use graphs::{KindName, KindVersion, Name};
use runs::{Job, JobKey, Pointer, RunId, SecretRead, Tag, Work};
use serde_json::{Map, Value};

/// The trace under which every test's attempt is asked for.
pub(crate) const TRACE: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

/// Returns the first attempt at the job `k1` of the space `shop`, at the kind given, with its configuration and each read of a secret, by its name and its position.
pub(crate) fn handed(kind: &str, config: &Value, reads: &[(&str, Pointer)]) -> Job {
    let (name, version) = kind.split_once('@').unwrap();
    Job {
        key: JobKey("k1".to_owned()),
        attempt: NonZeroU32::MIN,
        space: "shop".parse().unwrap(),
        work: Work::Effect {
            kind: KindName(name.to_owned()),
            version: KindVersion(version.to_owned()),
            run: RunId("run-1".to_owned()),
            node: Name("refund".to_owned()),
            tag: Tag("[]".to_owned()),
            config: config.as_object().cloned().unwrap_or_else(Map::new),
            connection: None,
            secrets: (reads.iter())
                .map(|(name, at)| SecretRead::new(name.parse().unwrap(), at.clone()).unwrap())
                .collect(),
        },
        deadline: "2026-12-20T23:00:30Z".parse().unwrap(),
        trace: TRACE.to_owned(),
    }
}

/// A folder of secrets of one test's own, under the build's folder for tests, made empty and removed once the test is done.
pub(crate) struct Folder(PathBuf);

/// How many folders this program has made, so that each has a name of its own.
static MADE: AtomicU32 = AtomicU32::new(0);

impl Folder {
    /// Returns an empty folder of secrets, named for the test.
    pub(crate) fn new(test: &str) -> Self {
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("sdk-secrets")
            .join(format!("{test}-{}-{made}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// Returns the folder's path.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// Writes the secret `name` of the space `shop`, its file holding the bytes given.
    pub(crate) fn holds(&self, name: &str, bytes: &[u8]) -> &Self {
        let space = self.0.join("shop");
        fs::create_dir_all(&space).unwrap();
        fs::write(space.join(name), bytes).unwrap();
        self
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
