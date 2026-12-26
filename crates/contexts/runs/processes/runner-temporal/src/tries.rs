// SPDX-License-Identifier: Apache-2.0
//! What an activity of the server's says of a try that fails (Temporal runner §8, local §7): what a later try may mend at `warn`, at each try that meets it; and what no later try mends at `error`, once across the activity's tries, at the first try that meets it, whatever the tries before it met.
//!
//! A try knows the lines that the tries before it said by a mark, the list of the lines said, a JSON array of texts, which the last try that said a line recorded as its heartbeat's detail, and which Temporal hands each later try of the activity (the library sends a try's last detail with its failure). A try that says a line once records the list with its line added, and each try that holds a mark records it again. A detail that is no array of texts, as another build's may be, or one that never reached Temporal because the worker ended first, is no mark: it is read as no line said, so its line is said again. Nothing of the mark's form holds from one build to the next.

use serde_json::Value;
use temporalio_common::data_converters::RawValue;
use temporalio_sdk::activities::{ActivityContext, ActivityError};

use crate::crossing::{encoded_of, raw};
use crate::value_of;

/// Why a try of an activity of the server's fails, with what it says of it.
pub(crate) enum Failed {
    /// What a later try may mend: the store, or what keeps the deployments, did not serve the call. Its line is said at `warn`, at each try.
    Again {
        /// What is said.
        line: String,
        /// The failure of the try.
        failure: ActivityError,
    },
    /// What no later try mends. Its line is said at `error`, once across the activity's tries.
    Once {
        /// What is said.
        line: String,
        /// The failure of the try.
        failure: ActivityError,
    },
}

/// Returns what a try of an activity of the server's answers, `answered`, once it has said its line as the module's head says, the try being the one that `context` names.
pub(crate) async fn tried(
    context: &ActivityContext,
    answered: Result<RawValue, Failed>,
) -> Result<RawValue, ActivityError> {
    match answered {
        Ok(answer) => Ok(answer),
        Err(Failed::Again { line, failure }) => {
            log::warn!("{line}; Temporal tries again");
            let said = said(context);
            if !said.is_empty() {
                mark(context, said).await;
            }
            Err(failure)
        }
        Err(Failed::Once { line, failure }) => {
            let mut said = said(context);
            if !said.contains(&line) {
                log::error!("{line}; Temporal tries again, and this is said once");
                said.push(line);
                mark(context, said).await;
            }
            Err(failure)
        }
    }
}

/// Returns the lines that the tries before the one that `context` names said, as the mark that it is handed lists them: none where it is handed no detail, more than one, or one that is no array of texts.
fn said(context: &ActivityContext) -> Vec<String> {
    let details = context.heartbeat_details().raw();
    let mut details = details.iter();
    let (Some(detail), None) = (details.next(), details.next()) else {
        return Vec::new();
    };
    let Ok(Value::Array(lines)) = value_of(&encoded_of(detail)) else {
        return Vec::new();
    };
    let lines = lines.iter().map(|line| line.as_str().map(str::to_owned));
    lines.collect::<Option<Vec<String>>>().unwrap_or_default()
}

/// Records `said`, the lines said, as the heartbeat's detail of the try that `context` names.
async fn mark(context: &ActivityContext, said: Vec<String>) {
    let Ok(mark) = raw(&Value::from(said)) else {
        return;
    };
    if context.record_heartbeat(mark).await.is_err() {
        log::warn!(
            "an activity of the server's cannot record that it said a line, which a later try may say again"
        );
    }
}
