// SPDX-License-Identifier: Apache-2.0
//! The worker that carries a program's kinds, one for each kind and version, and the lock file of their manifests, which the program gives where it is asked for its manifests (manifest §5).

use std::fmt;

use graphs::{LockFile, Manifest, One};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Effect, NotAnEffect};

/// A kind as a worker carries it, whatever its handler takes and gives.
trait Carried: Send + Sync {
    /// Returns the kind's manifest, worked out of its code and of what is stated beside it.
    fn stated(&self) -> Result<graphs::Effect, NotAnEffect>;
}

impl<C, O> Carried for Effect<C, O>
where
    C: Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static,
{
    fn stated(&self) -> Result<graphs::Effect, NotAnEffect> {
        Effect::stated(self)
    }
}

/// The kinds that a program carries, each made by [`effect`](crate::effect).
///
/// A program makes one of its kinds and carries each, as `Worker::default().carry(refund).carry(fee)`.
#[derive(Default)]
pub struct Worker {
    /// The kinds, in the order in which they were carried.
    carried: Vec<Box<dyn Carried>>,
}

impl Worker {
    /// Returns the worker with one more kind.
    #[must_use]
    pub fn carry<C, O>(mut self, kind: Effect<C, O>) -> Self
    where
        C: Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
        O: Serialize + JsonSchema + Send + Sync + 'static,
    {
        self.carried.push(Box::new(kind));
        self
    }

    /// Returns the lock file of the kinds that the worker carries: one manifest for each kind and version, sorted by kind and then by version, each compared as text, written as one line of JSON (manifest §5).
    ///
    /// # Errors
    ///
    /// Where a kind's manifest cannot be worked out, or two kinds are of one kind and version, with the reason.
    pub fn lock_file(&self) -> Result<String, NotCarried> {
        let mut stated = (self.carried.iter())
            .map(|kind| kind.stated())
            .collect::<Result<Vec<_>, _>>()
            .map_err(NotCarried::NotAnEffect)?;
        stated.sort_by(|first, second| {
            (&first.kind.0, &first.version.0).cmp(&(&second.kind.0, &second.version.0))
        });
        for pair in stated.windows(2) {
            if let [first, second] = pair
                && (&first.kind, &first.version) == (&second.kind, &second.version)
            {
                return Err(NotCarried::Twice {
                    kind: format!("{}@{}", first.kind.0, first.version.0),
                });
            }
        }
        let kinds = stated.into_iter().map(Manifest::Effect).collect();
        // No input is known to reach this arm: a lock file's maps are keyed by text, and serde_json writes every value that a manifest holds. It stands because the writer's type can fail.
        serde_json::to_string(&LockFile { lock: One, kinds }).map_err(|error| {
            NotCarried::NotAnEffect(NotAnEffect::because(format!(
                "the lock file cannot be written: {error}"
            )))
        })
    }
}

/// What keeps a worker from giving the lock file of the kinds that it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotCarried {
    /// A kind's manifest cannot be worked out.
    NotAnEffect(NotAnEffect),
    /// Two kinds are of one kind and version, and a lock file holds one manifest for each.
    Twice {
        /// The kind and its version, as a node writes them.
        kind: String,
    },
}

impl fmt::Display for NotCarried {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnEffect(refused) => refused.fmt(formatter),
            Self::Twice { kind } => write!(
                formatter,
                "`{kind}` is carried by two handlers: a worker carries one handler for each kind and version, and its lock file one manifest for each"
            ),
        }
    }
}

impl std::error::Error for NotCarried {}
