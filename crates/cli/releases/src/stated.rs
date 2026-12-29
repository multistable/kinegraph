// SPDX-License-Identifier: Apache-2.0
//! What `releases plan` and `releases deploy` state: the body of `plan` or `deploy`, made from the leaf's words and the folder that they give (command line §8, API §7.2), and what the two share of their descriptions.
//!
//! The folder is judged first: the one given, or, where none is given and no `--revision` is, the folder in which the program was started; a file there is `invalid_argument` of `folder`, nothing there `no_file`, and the folder is taken as the system resolves it. Then what `check` of it does, through `cli_graphs`; then the evidence, the object that `--evidence` gives or else what `test` of the folder does, through `cli_rehearsals`; then `--labels`' object. The check and the rehearsals run off the leaf's task, so that the leaf stops waiting for them when its time is up; the work that it started goes on until the process ends. The body holds `workflows`, the folder's documents then the revisions; `manifests`, of the kinds that the documents name, those that the given folder's own lock file holds, none where it holds none of them; `prune`, where it is given; `labels`, where they are given; and `evidence`, where there is any.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use cli_client::{Files, Met, OBJECT_DESCRIBED, Object, Unnamed};
use cli_graphs::CheckedFolder;
use cli_rehearsals::NotTested;
use cli_runtime::{Expected, one_folder};
use graphs::WorkflowName;
use output::{ProgramReason, Reason};
use serde_json::{Map, Value, json};

/// How long `releases plan` and `releases deploy` may take, in whole seconds: the check of a folder, as long as `check` may take, its rehearsals, as long as `test` may, and one call, its reply waited for 60 seconds.
pub(crate) const TIMEOUT: NonZeroU32 = match NonZeroU32::new(180) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns what a revision is to be, as the leaf takes one as a word of its own (command line §8): its form, and its workflow's name's (document §1).
fn revision_form() -> String {
    format!(
        "a revision, written `<workflow>@<digest>`, the workflow's name {}",
        WorkflowName::FORM
    )
}

/// Returns the pattern that the description states of a revision: a workflow's name as [`WorkflowName::PATTERN`] states it, an `@`, and its digest, one character or more, which the server judges (deployments §8 item 2). A pattern cannot say the most characters of the name, [`WorkflowName::LONGEST`], so the description's words say it, and the reader judges it.
fn revision_pattern() -> String {
    let name = WorkflowName::PATTERN.trim_end_matches('$');
    format!("{name}@.+$")
}

/// Returns the value of a revision that `value` writes, as the reader judges it: a word with an `@`, a workflow's name before its first, as [`WorkflowName::written`] reads one, and text after it.
///
/// # Errors
///
/// What a revision is to be, where `value` is not so written.
pub(crate) fn revision_judged(value: &str) -> Result<Value, Expected> {
    match value.split_once('@') {
        Some((workflow, digest))
            if WorkflowName::written(workflow).is_some() && !digest.is_empty() =>
        {
            Ok(Value::String(value.to_owned()))
        }
        Some(_) | None => Err(Expected(revision_form())),
    }
}

/// Returns the members of the schema of the `args` of `releases plan` and `releases deploy` that the two share, `evidence` among them where `evidence` gives its description, and `out`, which `out` describes.
pub(crate) fn properties(evidence: Option<&str>, out: &str) -> Value {
    let object = OBJECT_DESCRIBED;
    let mut properties = json!({
        "folder": {"type": "string", "minLength": 1, "description": "The folder whose documents are checked, whose scenarios are rehearsed, and which is deployed. Given none and no `--revision`, the folder in which the program was started."},
        "revision": {"type": "array", "items": {"type": "string", "pattern": revision_pattern()}, "description": format!("A revision of a workflow that the workflow already has, written `<workflow>@<digest>`, whose workflow's name is {} characters at most, stated in place of a document, once for each workflow.", WorkflowName::LONGEST)},
        "prune": {"type": "boolean", "description": "Retire every workflow that is live in the space and that the deployment does not state."},
        "labels": {"type": "string", "description": format!("The deployment's labels, each a text by its name. {object}")},
    });
    if let (Some(described), Some(members)) = (evidence, properties.as_object_mut()) {
        members.insert(
            "evidence".to_owned(),
            json!({"type": "string", "description": format!("{described} {object}")}),
        );
    }
    if let Some(members) = properties.as_object_mut() {
        members.insert(
            "out".to_owned(),
            json!({"type": "string", "description": out}),
        );
    }
    properties
}

/// The program's own reasons that `releases plan` and `releases deploy` meet beside those of every leaf that asks a server, in the order in which they are met: of the folder, of the check, of the files that the options name, of the rehearsals, and of the file that `--out` names.
pub(crate) const MEETS: [ProgramReason; 7] = [
    ProgramReason::NoFile,
    ProgramReason::ReadRefused,
    ProgramReason::FileUnreadable,
    ProgramReason::DocumentRefused,
    ProgramReason::ScenarioRefused,
    ProgramReason::NotPassed,
    ProgramReason::WriteRefused,
];

/// The reasons of the calls `plan` and `deploy` beside those of any call in a space: a deployment that is refused, which a plan that holds `refusal` is too.
pub(crate) const ANSWERED: [Reason; 1] = [Reason::DeploymentRefused];

/// Where the evidence of a deployment comes from.
pub(crate) enum Evidence {
    /// The folder's scenarios, rehearsed: how many passed.
    Rehearsed,
    /// The object that `--evidence` gives, read once the folder is checked.
    Given(Object),
}

/// What a leaf states: the body of its call, and the folder that it read, as the system resolves it, where it read one.
pub(crate) struct Stated {
    /// The body of `plan` or `deploy`.
    pub(crate) body: Map<String, Value>,
    /// The folder, where the leaf read one.
    pub(crate) folder: Option<PathBuf>,
}

/// Returns what the leaf states, run with `words`, with the caller's `files`, its evidence from `evidence`.
///
/// # Errors
///
/// What the folder, the check, a file that an option names or the rehearsals met, as a refusal of the program's own; or what `test` met that no reason names, [`Met::Unnamed`].
pub(crate) async fn stated(
    words: &Map<String, Value>,
    files: &mut Files<'_>,
    evidence: Evidence,
) -> Result<Stated, Box<Met>> {
    let program = |refusal| Box::new(Met::Program(refusal));
    let revisions: Vec<Value> = (words.get("revision").and_then(Value::as_array))
        .map_or_default(|revisions| revisions.iter().filter_map(stated_revision).collect());
    let named = words.get("folder").and_then(Value::as_str);
    let folder = if named.is_none() && !revisions.is_empty() {
        None
    } else {
        Some(one_folder(named.map(Path::new), files.folder).map_err(program)?)
    };
    let checked = match &folder {
        Some(folder) => Some(
            off_task(folder, cli_graphs::checked_folder)
                .await?
                .map_err(program)?,
        ),
        None => None,
    };
    let mut body = folder_body(checked);
    if words.get("prune").and_then(Value::as_bool) == Some(true) {
        body.insert("prune".to_owned(), Value::Bool(true));
    }
    if let Some(Value::Array(workflows)) = body.get_mut("workflows") {
        workflows.extend(revisions);
    }
    let evidence = match (evidence, &folder) {
        (Evidence::Given(object), _) => {
            Some(object.read("evidence", files).await.map_err(program)?)
        }
        (Evidence::Rehearsed, Some(folder)) => Some(rehearsed(folder).await?),
        (Evidence::Rehearsed, None) => None,
    };
    if let Some(labels) = words.get("labels").and_then(Value::as_str) {
        let object = Object::of("labels", labels).map_err(program)?;
        let labels = object.read("labels", files).await.map_err(program)?;
        body.insert("labels".to_owned(), Value::Object(labels));
    }
    if let Some(evidence) = evidence {
        body.insert("evidence".to_owned(), Value::Object(evidence));
    }
    Ok(Stated { body, folder })
}

/// Returns the body of `plan` or `deploy` of what the check of a folder gave, `checked`, where a folder was read, as `releases plan` and `releases deploy` state it before `prune` and any `--revision`, `--labels` or evidence: one item of `workflows` with `document` for each document, in the order of the files' names, and the manifests of the kinds that they name, where there are any (command line §8). `dev` deploys a folder so, with `prune` and nothing else (project §5).
#[must_use]
pub fn folder_body(checked: Option<CheckedFolder>) -> Map<String, Value> {
    let (documents, manifests) =
        checked.map_or_default(|checked| (checked.documents, checked.manifests));
    let workflows = (documents.into_iter())
        .map(|document| json!({"document": document}))
        .collect();
    let mut body = Map::new();
    body.insert("workflows".to_owned(), Value::Array(workflows));
    if !manifests.is_empty() {
        let manifests = manifests.into_iter().map(Value::Object).collect();
        body.insert("manifests".to_owned(), Value::Array(manifests));
    }
    body
}

/// Returns the item of `workflows` that the revision `revision`, written `<workflow>@<digest>`, states: the workflow's `name` and the `revision`'s digest, split at its first `@`, each passed on as it is written for the server to judge.
fn stated_revision(revision: &Value) -> Option<Value> {
    let (name, digest) = revision.as_str()?.split_once('@')?;
    Some(json!({"name": name, "revision": digest}))
}

/// Returns the evidence of the folder's scenarios: how many it rehearsed, each of which passed.
///
/// # Errors
///
/// What `test` of the folder would be refused as, but for a folder that holds no scenario; or what it met that no reason names.
async fn rehearsed(folder: &Path) -> Result<Map<String, Value>, Box<Met>> {
    match off_task(folder, cli_rehearsals::folder_tested).await? {
        Ok(tested) => Ok(json!({"passed": tested.passed})
            .as_object()
            .cloned()
            .unwrap_or_default()),
        Err(NotTested::Refused(refusal)) => Err(Box::new(Met::Program(refusal))),
        Err(
            unnamed @ (NotTested::NotCarriedOut { file: _, things: _ }
            | NotTested::Fault { file: _, fault: _ }),
        ) => Err(Box::new(Met::Unnamed(Unnamed::of(&unnamed)))),
    }
}

/// Returns what `work` gives of `folder`, run off the leaf's task, so that the leaf stops waiting for it when its time is up; the work goes on until it ends, or the process does.
///
/// # Errors
///
/// What no reason names, where the work is lost, which is a fault of the program's own: said by its case alone, in fixed words, never by the text of the library that ran it, which may hold the message of a panic (security §4).
async fn off_task<T: Send + 'static>(folder: &Path, work: fn(&Path) -> T) -> Result<T, Box<Met>> {
    let folder = folder.to_owned();
    tokio::task::spawn_blocking(move || work(&folder))
        .await
        .map_err(|lost| {
            let said = if lost.is_panic() {
                "the work ended with a panic"
            } else {
                "the work was cancelled"
            };
            Box::new(Met::Unnamed(Unnamed::of(&said)))
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use cli_client::{Met, Unnamed};

    use super::off_task;

    /// Work that ends with a panic, whose message is known.
    fn panics(_: &Path) {
        panic!("words of the panic");
    }

    /// Work lost to a panic is said by its case alone: the panic's message stands nowhere in what the program says.
    ///
    /// Scenario: work that panics with "words of the panic" is run off the leaf's task, on a runtime of the test's own.
    ///
    /// Expected behavior:
    /// - what no reason names is said as "the work ended with a panic", and nothing more.
    #[test]
    fn work_lost_to_a_panic_is_said_by_its_case_alone() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();

        let lost = runtime.block_on(off_task(Path::new("."), panics));

        let said = match lost.map_err(|met| *met) {
            Err(Met::Unnamed(unnamed)) => Some(unnamed),
            Ok(()) | Err(_) => None,
        };
        assert_eq!(said, Some(Unnamed::of(&"the work ended with a panic")));
    }
}
