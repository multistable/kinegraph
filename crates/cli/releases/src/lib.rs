// SPDX-License-Identifier: Apache-2.0
//! The leaves of releases that ask a server, in the order of command line §8: `releases plan [<folder>]` and `releases deploy [<folder>]`, which compose, and `releases deployment <number>`, which makes the call `deployment` (API §7.2). Each takes `--server`, `--space` and `--out` (command line §6, §10).
//!
//! `releases plan` and `releases deploy` take one folder, as `check` takes one: where none is given and no `--revision` is, the folder in which the program was started; a file there is `invalid_argument` and nothing there `no_file`. Given `--revision` and no folder, each reads no folder. Of a folder, each first does what `check` of it does, and is refused as `check` would be; then what `test` of it does, and is refused as `test` would be, but that a folder that holds no scenario is not, and that `releases deploy` given `--evidence` reads no scenario. What `test` meets that no reason names, the program says on standard error, as it says it of `test`. Only then does each ask the server, with one item of `workflows` for each document, in the order of the files' names, then one for each `--revision`, in the order given, split at its first `@` into the workflow's `name` and the `revision`'s digest; the manifests of the kinds that the documents name, each once, as the folder's lock file holds them; `prune` and `labels` as their options give them; and as `evidence`, what `--evidence` gives, or else, where the folder's scenarios were read, how many passed (command line §8). A plan that holds `refusal` is the refusal that `deploy` of the same would answer, `deployment_refused`, carried as a server's problem is.
//!
//! A result whose line would be past its bound is cut to how many of its changes are of each `change`, and of a deployment its number, with `result_cut`; the program writes it whole to the file that `--out` names (command line §8, §10). [`folder_body`], [`planned`], [`numbered`] and [`counted`] are the body of a folder's deployment, a plan's reply judged, the number of a deployment read from its reply, and the counts of a cut, for a leaf that deploys a folder as these do, `dev` (project §5). After `releases deploy`, the next action reads the deployment that it made; after `releases plan`, where it was given neither `--labels` nor `--revision`, it makes the deployment that the plan shows, of the folder as the system resolves it.

mod deploy;
mod deployment;
mod plan;
mod stated;

pub use deployment::{counted, numbered};
pub use plan::planned;
pub use stated::folder_body;

use cli_client::{Client, Files, Met, Object, Passed};
use cli_runtime::{Expected, path_judged};
use output::{LeafDescription, NotALeaf};
use serde_json::{Map, Value};

/// The first word of the leaves of releases, and its sentence in the tree (command line §8).
pub const FIRST_WORD: (&str, &str) = (
    "releases",
    "Plan, make and read the deployments of a space.",
);

/// A leaf of releases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// `releases plan [<folder>]`, which plans the deployment of a folder, or of stated revisions.
    Plan,
    /// `releases deploy [<folder>]`, which makes the deployment of a folder, or of stated revisions.
    Deploy,
    /// `releases deployment <number>`, which reads one deployment by its number.
    Deployment,
}

impl Leaf {
    /// Every leaf of releases, in the order of the tree.
    pub const ALL: [Self; 3] = [Self::Plan, Self::Deploy, Self::Deployment];

    /// Returns the leaf's path.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Plan => plan::PATH,
            Self::Deploy => deploy::PATH,
            Self::Deployment => deployment::PATH,
        }
    }

    /// Returns the leaf whose path is `path`, where there is one.
    #[must_use]
    pub fn of(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|leaf| leaf.path() == path)
    }

    /// Returns the leaf's description.
    ///
    /// # Errors
    ///
    /// [`NotALeaf`] where the description is not what command line §7 asks of it, which is a fault of the program's.
    pub fn description(self) -> Result<LeafDescription, NotALeaf> {
        LeafDescription::new(match self {
            Self::Plan => plan::described(),
            Self::Deploy => deploy::described(),
            Self::Deployment => deployment::described(),
        })
    }

    /// Returns the value of the leaf's argument of `member` that `value`, as its word is written, gives, as the reader judges it: `--server` an address and `--space` a space's name, as the client judges them; a folder a path that is not empty; a revision `<workflow>@<digest>`; `--labels` and `--evidence` an object's JSON text or an `@` form; a deployment's number a whole one, from 1, which the arguments hold as the number; any other as it is written.
    ///
    /// # Errors
    ///
    /// What the value is to be, where it is not of its form.
    pub fn judged(self, member: &str, value: &str) -> Result<Value, Expected> {
        if let Some(judged) = cli_client::form(member, value) {
            return judged;
        }
        match member {
            "folder" => path_judged(value),
            "revision" => stated::revision_judged(value),
            "labels" | "evidence" => Object::form(value),
            "number" => deployment::number_judged(value),
            _ => Ok(Value::String(value.to_owned())),
        }
    }
}

impl cli_client::Leaf for Leaf {
    /// Returns what the leaf passes back when it runs with `words` through `client`, with the caller's `files`, or what it met.
    fn ran(
        &self,
        words: &Map<String, Value>,
        client: &Client,
        files: &mut Files<'_>,
    ) -> impl Future<Output = Result<Passed, Box<Met>>> {
        let leaf = *self;
        async move {
            match leaf {
                Self::Plan => plan::ran(words, client, files).await,
                Self::Deploy => deploy::ran(words, client, files).await,
                Self::Deployment => deployment::ran(words, client).await,
            }
        }
    }
}
