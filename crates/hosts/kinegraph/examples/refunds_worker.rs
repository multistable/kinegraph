// SPDX-License-Identifier: Apache-2.0
//! The worker's program of the project `refunds`, on the Rust library: it carries one kind, `refunds.refund@1`, which refunds an order.
//!
//! Started with `--manifests` as its last argument, it writes its lock file and ends. Otherwise it is a worker, told by its variables which runner it serves and what it needs for that one, until `SIGINT` or `SIGTERM`. It ends with status 0 at its stop, and with status 1 and the reason on standard error otherwise.
//!
//! The program's tests name it in a project file, by its path, as `tests/kinegraph/authoring/developing.rs` says, and start it by itself on a server of each runner, as `tests/kinegraph/serving/by_one_worker.rs` does.

extern crate sdk as kinegraph_sdk;

use std::io::Write as _;
use std::process::ExitCode;

use kinegraph_sdk::{Failed, Job, Worker, effect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a refund takes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Refund {
    /// The order to refund.
    #[schemars(transform = kinegraph_sdk::takes::expression)]
    order_id: String,
}

/// What a refund gives.
#[derive(Serialize, JsonSchema)]
struct Refunded {
    /// The refund's id.
    refund_id: String,
}

/// Refunds an order.
async fn refund(job: Job, config: Refund) -> Result<Refunded, Failed> {
    Ok(Refunded {
        refund_id: format!("{}-{}", config.order_id, job.key()),
    })
}

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes why the worker ended"
)]
fn main() -> ExitCode {
    let config = Refund {
        order_id: "o1".to_owned(),
    };
    let refunded = Refunded {
        refund_id: "r1".to_owned(),
    };
    let kind = effect("refunds.refund@1", "Refund an order.", refund).example(config, refunded);
    let worker = Worker::default().carry(kind);
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = writeln!(
                std::io::stderr(),
                "the worker's runtime was not made: {error}"
            );
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(worker.run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            let _ = writeln!(std::io::stderr(), "{why}");
            ExitCode::FAILURE
        }
    }
}
