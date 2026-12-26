// SPDX-License-Identifier: Apache-2.0
//! What an activity of the server's says of a try that fails (Temporal runner §8, local §7): what a later try may mend at `warn`, at each try that meets it; and what no later try mends at `error`, once across the activity's tries, at the first try that meets it, whatever the tries before it met.
//!
//! A try knows that it was said by a mark that a try before it recorded as its heartbeat's detail, which Temporal hands each later try of the activity (the library sends a try's last detail with its failure). Each try that holds the mark, or says the line, records it, so a try that meets something else between keeps it.

use serde_json::Value;
use temporalio_common::data_converters::RawValue;
use temporalio_sdk::activities::{ActivityContext, ActivityError};

use crate::crossing::{encoded_of, raw};
use crate::value_of;

/// The mark that a try records as its heartbeat's detail once the line that no later try mends is said.
const SAID: &str = "said";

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
    let said = marked(context);
    match answered {
        Ok(answer) => Ok(answer),
        Err(Failed::Again { line, failure }) => {
            log::warn!("{line}; Temporal tries again");
            if said {
                mark(context).await;
            }
            Err(failure)
        }
        Err(Failed::Once { line, failure }) => {
            if !said {
                log::error!("{line}; Temporal tries again, and this is said once");
            }
            mark(context).await;
            Err(failure)
        }
    }
}

/// Returns whether a try before the one that `context` names recorded the mark.
fn marked(context: &ActivityContext) -> bool {
    let details = context.heartbeat_details().raw();
    let read = details.iter().map(|payload| value_of(&encoded_of(payload)));
    read.into_iter()
        .any(|value| value.is_ok_and(|value| value == SAID))
}

/// Records the mark as the heartbeat's detail of the try that `context` names.
async fn mark(context: &ActivityContext) {
    let Ok(said) = raw(&Value::from(SAID)) else {
        return;
    };
    if context.record_heartbeat(said).await.is_err() {
        log::warn!(
            "an activity of the server's cannot record that it said a line, which a later try may say again"
        );
    }
}
