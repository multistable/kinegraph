// SPDX-License-Identifier: Apache-2.0
//! What `releases plan` and `releases deploy` state: the body of `plan` or `deploy`, made from the leaf's words and the folder that they give (command line §8, API §7.2), and what the two share of their descriptions.
//!
//! The folder is judged first: the one given, or, where none is given and no `--revision` is, the folder in which the program was started; a file there is `invalid_argument` of `folder`, nothing there `no_file`, and the folder is taken as the system resolves it. Then what `check` of it does, through `cli_graphs`; then the evidence, the object that `--evidence` gives or else what `test` of the folder does, through `cli_rehearsals`; then `--labels`' object. The check and the rehearsals run off the leaf's task, so that the leaf stops waiting for them when its time is up; the work that it started goes on until the process ends. The body holds `workflows`, the folder's documents then the revisions; `manifests`, where the documents name any; `prune`, where it is given; `labels`, where they are given; and `evidence`, where there is any.

use std::fs;
use std::io::ErrorKind;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use cli_client::{Files, Met, Object, Unnamed};
use cli_rehearsals::NotTested;
use cli_runtime::{Expected, cut_path, resolved, same_file};
use output::{FileRefused, InvalidArgument, NoFile, ProgramReason, ProgramRefusal, Reason};
use serde_json::{Map, Value, json};

/// How long `releases plan` and `releases deploy` may take, in whole seconds: the check of a folder, as long as `check` may take, its rehearsals, as long as `test` may, and one call, its reply waited for 60 seconds.
pub(crate) const TIMEOUT: NonZeroU32 = match NonZeroU32::new(180) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// What a revision is to be, as the leaf takes one as a word of its own (command line §8).
const REVISION_FORM: &str = "a revision, written `<workflow>@<digest>`";

/// What `folder` is to be, where a file stands at it.
const FOLDER_FORM: &str = "a folder";

/// Returns the value of a revision that `value` writes, as the reader judges it: a word with an `@`, and text on each side of its first.
///
/// # Errors
///
/// What a revision is to be, where `value` is not so written.
pub(crate) fn revision_judged(value: &str) -> Result<Value, Expected> {
    match value.split_once('@') {
        Some((workflow, digest)) if !workflow.is_empty() && !digest.is_empty() => {
            Ok(Value::String(value.to_owned()))
        }
        Some(_) | None => Err(Expected(REVISION_FORM.to_owned())),
    }
}

/// Returns the members of the schema of the `args` of `releases plan` and `releases deploy` that the two share, `evidence` among them where `evidence` gives its description, and `out`, which `out` describes.
pub(crate) fn properties(evidence: Option<&str>, out: &str) -> Value {
    let object = "An object: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input.";
    let mut properties = json!({
        "folder": {"type": "string", "minLength": 1, "description": "The folder whose documents are checked, whose scenarios are rehearsed, and which is deployed. Given none and no `--revision`, the folder in which the program was started."},
        "revision": {"type": "array", "items": {"type": "string", "pattern": "^[^@]+@.+$"}, "description": "A revision of a workflow that the workflow already has, written `<workflow>@<digest>`, stated in place of a document, once for each workflow."},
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
        Some(folder_of(named, files.folder).map_err(program)?)
    };
    let mut workflows = Vec::new();
    let mut manifests = Vec::new();
    if let Some(folder) = &folder {
        let checked = off_task(folder, cli_graphs::checked_folder)
            .await?
            .map_err(program)?;
        workflows
            .extend((checked.documents.into_iter()).map(|document| json!({"document": document})));
        manifests = checked.manifests;
    }
    workflows.extend(revisions);
    let evidence = match (evidence, &folder) {
        (Evidence::Given(object), _) => {
            Some(object.read("evidence", files).await.map_err(program)?)
        }
        (Evidence::Rehearsed, Some(folder)) => Some(rehearsed(folder).await?),
        (Evidence::Rehearsed, None) => None,
    };
    let mut body = Map::new();
    body.insert("workflows".to_owned(), Value::Array(workflows));
    if !manifests.is_empty() {
        let manifests = manifests.into_iter().map(Value::Object).collect();
        body.insert("manifests".to_owned(), Value::Array(manifests));
    }
    if words.get("prune").and_then(Value::as_bool) == Some(true) {
        body.insert("prune".to_owned(), Value::Bool(true));
    }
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
/// What no reason names, where the work is lost, which is a fault of the program's own.
async fn off_task<T: Send + 'static>(folder: &Path, work: fn(&Path) -> T) -> Result<T, Box<Met>> {
    let folder = folder.to_owned();
    tokio::task::spawn_blocking(move || work(&folder))
        .await
        .map_err(|lost| Box::new(Met::Unnamed(Unnamed::of(&lost))))
}

/// Returns the folder that `named` names, read from the folder that `folder` gives where it is relative, or that folder itself where none is named, as the system resolves it.
///
/// # Errors
///
/// `no_file` where nothing stands there, or the folder in which the program was started cannot be read; `invalid_argument` of `folder` where a file stands there; `read_refused` where the system refuses to say what stands there.
fn folder_of(
    named: Option<&str>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<PathBuf, ProgramRefusal> {
    let named = named.map(Path::new);
    let path = match named {
        Some(named) => resolved(named, folder).ok_or_else(|| no_file(named))?,
        None => folder().ok_or_else(|| no_file(Path::new(".")))?,
    };
    match fs::metadata(&path) {
        Ok(metadata) if metadata.is_dir() => Ok(same_file(&path)),
        Ok(_) => Err(ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: "folder".to_owned(),
            expected: FOLDER_FORM.to_owned(),
            valid: None,
        })),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Err(no_file(&path))
        }
        Err(error) => Err(ProgramRefusal::ReadRefused(FileRefused {
            path: cut_path(&path),
            why: error.to_string(),
        })),
    }
}

/// Returns the refusal of `path`, at which nothing stands.
fn no_file(path: &Path) -> ProgramRefusal {
    ProgramRefusal::NoFile(NoFile {
        path: cut_path(path),
    })
}
