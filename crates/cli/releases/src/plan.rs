// SPDX-License-Identifier: Apache-2.0
//! `releases plan [<folder>]`: the call `plan` (API §7.2, deployments §6), of what the folder's documents, checked and rehearsed, or the stated revisions, would change, and the reply that holds `changes` as its result.
//!
//! A plan that holds `refusal` is refused as `deploy` of the same would be: `deployment_refused`, whose details are the refusal, made as the server makes that problem and carried as a server's problem is (command line §2, §8). Where the invocation gave neither `--labels` nor `--revision`, the next action makes the deployment that the plan shows, of the folder as the system resolves it, with `--prune` where it was given.

use std::path::Path;

use access::Permission;
use cli_client::{ASKED, Client, Files, Met, Passed, parameters, reply_unread, template};
use cli_runtime::shell_word;
use output::{
    Asks, Context, Effect, Lasting, Leaf as Fields, NextAction, PROGRAM, PlanResult, ProblemRead,
    Reason, ResultSchema,
};
use serde_json::{Map, Value, json};

use crate::deployment::cut;
use crate::stated::{ANSWERED, Evidence, MEETS, TIMEOUT, properties, stated};

/// The leaf's path.
pub(crate) const PATH: &str = "releases plan";

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let out = "A file to write the whole plan to, as one JSON value, in place of the result.";
    Fields {
        path: PATH.to_owned(),
        description: "Plan a deployment to the space of a folder's documents, checked and rehearsed, or of stated revisions, and give the changes that it would make.".to_owned(),
        template: template(
            PATH,
            "[<folder>] [--revision <revision>] [--prune] [--labels <labels>] [--out <out>]",
        ),
        parameters: parameters(properties(None, out), &[]),
        examples: vec![
            format!("{PROGRAM} {PATH} refunds{ASKED}"),
            format!("{PROGRAM} {PATH} refunds --prune{ASKED}"),
            format!(
                "{PROGRAM} {PATH} --revision refunds@sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08{ASKED}"
            ),
        ],
        effect: Effect::Read,
        untrusted: false,
        asks: Asks::Server {
            permissions: vec![Permission::Plan],
        },
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<PlanResult>(),
            timeout_seconds: TIMEOUT,
        },
        errors: cli_client::reasons(&MEETS, &ANSWERED),
    }
}

/// Returns what the leaf passes back when it runs with `words`, its arguments but `--server`, `--space` and `--out`, through `client`, with the caller's `files`: the reply that holds `changes`, whole and cut, and the next action that makes the deployment that it shows; or what it met.
///
/// # Errors
///
/// What stating the deployment or the call met; `deployment_refused` of a plan that holds `refusal`; and `reply_unread` of a reply that holds neither.
pub(crate) async fn ran(
    words: &Map<String, Value>,
    client: &Client,
    files: &mut Files<'_>,
) -> Result<Passed, Box<Met>> {
    let stated = stated(words, files, Evidence::Rehearsed).await?;
    let reply = client
        .call(Context::Releases, "plan", &stated.body, 0)
        .await?;
    let reply = planned(reply)?;
    let given = |member| words.contains_key(member);
    let next_actions = match &stated.folder {
        Some(folder) if !given("labels") && !given("revision") => {
            let pruned = if given("prune") { " --prune" } else { "" };
            deploy(folder, pruned, &client.asking())
                .into_iter()
                .collect()
        }
        Some(_) | None => Vec::new(),
    };
    let result = Value::Object(reply);
    Ok(Passed {
        cut: cut(&result, None),
        result,
        next_actions,
    })
}

/// Returns `reply`, the reply of `plan`, where it holds `changes` (API §7.2).
///
/// # Errors
///
/// `deployment_refused`, as [`refused`] makes it, of a plan that holds `refusal`; and `reply_unread` of a reply that holds neither.
pub fn planned(reply: Map<String, Value>) -> Result<Map<String, Value>, Box<Met>> {
    if let Some(refusal) = reply.get("refusal") {
        return Err(refused(refusal));
    }
    if !reply.get("changes").is_some_and(Value::is_array) {
        return Err(reply_unread(Some(200)));
    }
    Ok(reply)
}

/// Returns the refusal of a plan that holds `refusal`: the problem `deployment_refused`, whose details are the refusal, as the server writes it where `deploy` of the same is refused (API §4, §7.2).
fn refused(refusal: &Value) -> Box<Met> {
    let reason = Reason::DeploymentRefused;
    let problem = json!({
        "type": reason.address(),
        "status": reason.status(),
        "title": reason.title(),
        "code": reason.class(),
        "reason": reason.name(),
        "details": refusal,
        "fix": reason.fix(),
    });
    serde_json::from_value::<ProblemRead>(problem).map_or_else(
        |_| reply_unread(Some(200)),
        |problem| Box::new(Met::Problem(problem)),
    )
}

/// Returns the next action that makes the deployment that the plan shows: `releases deploy` of `folder`, as the system resolves it, then `pruned`, ` --prune` where it was given and nothing otherwise, then `asking`, the words that ask the server and the space that the leaf asked; or none where `folder` is no UTF-8 text, since a next action runs as it is written, and one that cannot be written is left out (command line §2, §10 item 6).
fn deploy(folder: &Path, pruned: &str, asking: &str) -> Option<NextAction> {
    Some(NextAction {
        command: format!(
            "{PROGRAM} {} {}{pruned}{asking}",
            crate::deploy::PATH,
            shell_word(folder.to_str()?),
        ),
        description: "Make the deployment that the plan shows.".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;
    use std::path::Path;

    use super::deploy;

    /// The plan's next action is left out where the folder's path is no UTF-8 text, and is written where it is.
    ///
    /// Scenario: the next action is written of the folder `/work/refunds`, then of a folder whose path holds the byte 0xFF, each with `--prune` and the words that ask a server.
    ///
    /// Expected behavior:
    /// - of `/work/refunds`, it is `kinegraph releases deploy /work/refunds --prune` and those words;
    /// - of the other, there is none.
    #[cfg(unix)]
    #[test]
    fn a_folder_whose_path_is_no_utf8_text_has_no_next_action() {
        let asking = " --server http://127.0.0.1:5463 --space shop";
        let bytes = OsString::from_vec(b"/work/\xffrefunds".to_vec());

        let written = deploy(Path::new("/work/refunds"), " --prune", asking);
        let unwritten = deploy(Path::new(&bytes), " --prune", asking);

        assert_eq!(
            written.map(|action| action.command),
            Some(format!(
                "kinegraph releases deploy /work/refunds --prune{asking}"
            ))
        );
        assert_eq!(unwritten, None);
    }
}
