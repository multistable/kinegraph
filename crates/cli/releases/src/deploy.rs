// SPDX-License-Identifier: Apache-2.0
//! `releases deploy [<folder>]`: the call `deploy` (API §7.2, deployments §5), of the folder's documents, checked and rehearsed, or of the stated revisions, with the evidence that `releases plan` composes, or the object that `--evidence` gives in its place, and the reply, the deployment's number and its changes, as its result.
//!
//! Its next action reads the deployment that it made, by its number (command line §8).

use std::num::NonZeroU32;

use access::Permission;
use cli_client::{ASKED, Client, Files, Met, Object, Passed, parameters, reply_unread, template};
use output::{
    Asks, Context, DeployResult, Effect, Lasting, Leaf as Fields, NextAction, PROGRAM, ResultSchema,
};
use serde_json::{Map, Value};

use crate::deployment::cut;
use crate::stated::{ANSWERED, Evidence, MEETS, TIMEOUT, properties, stated};

/// The leaf's path.
pub(crate) const PATH: &str = "releases deploy";

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let evidence = "The deployment's evidence, in place of the folder's scenarios, which are then not rehearsed.";
    let out = "A file to write the whole reply to, as one JSON value, in place of the result.";
    Fields {
        path: PATH.to_owned(),
        description: "Deploy to the space a folder's documents, checked and rehearsed, or stated revisions, and give the deployment's number and changes.".to_owned(),
        template: template(
            PATH,
            "[<folder>] [--revision <revision>] [--prune] [--labels <labels>] [--evidence <evidence>] [--out <out>]",
        ),
        parameters: parameters(properties(Some(evidence), out), &[]),
        examples: vec![
            format!("{PROGRAM} {PATH} refunds{ASKED}"),
            format!("{PROGRAM} {PATH} refunds --prune --labels '{{\"commit\":\"4b825dc\"}}'{ASKED}"),
            format!("{PROGRAM} {PATH} refunds --evidence @evidence.json{ASKED}"),
        ],
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::Server {
            permissions: vec![Permission::Deploy],
        },
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<DeployResult>(),
            timeout_seconds: TIMEOUT,
        },
        errors: cli_client::reasons(&MEETS, &ANSWERED),
    }
}

/// Returns what the leaf passes back when it runs with `words`, its arguments but `--server`, `--space` and `--out`, through `client`, with the caller's `files`: the reply, whole and cut, and the next action that reads the deployment that it made; or what it met.
///
/// # Errors
///
/// What stating the deployment or the call met, and `reply_unread` of a reply that holds no deployment's number.
pub(crate) async fn ran(
    words: &Map<String, Value>,
    client: &Client,
    files: &mut Files<'_>,
) -> Result<Passed, Box<Met>> {
    let evidence = match words.get("evidence").and_then(Value::as_str) {
        Some(evidence) => Evidence::Given(
            Object::of("evidence", evidence).map_err(|refusal| Box::new(Met::Program(refusal)))?,
        ),
        None => Evidence::Rehearsed,
    };
    let stated = stated(words, files, evidence).await?;
    let reply = client
        .call(Context::Releases, "deploy", &stated.body, 0)
        .await?;
    let Some(number) = (reply.get("number").and_then(Value::as_u64))
        .and_then(|number| u32::try_from(number).ok())
        .and_then(NonZeroU32::new)
    else {
        return Err(reply_unread(Some(200)));
    };
    let read = NextAction {
        command: format!(
            "{PROGRAM} {} {number}{}",
            crate::deployment::PATH,
            client.asking()
        ),
        description: "Read the deployment that it made.".to_owned(),
    };
    let result = Value::Object(reply);
    Ok(Passed {
        cut: cut(&result, Some(number)),
        result,
        next_actions: vec![read],
    })
}
