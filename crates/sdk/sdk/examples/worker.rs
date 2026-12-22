// SPDX-License-Identifier: Apache-2.0
//! A worker's program: the kind that it carries, and its `main`, which owns the runtime and says why the worker ended.
//!
//! It carries one kind, `shop.remind@1`, which reminds a customer of an order once the time that its node gives has passed. Started with `--manifests` as its last argument, it writes its lock file and ends. Otherwise it is a worker, told its server, its space and its credential by its variables, until `SIGINT` or `SIGTERM`. It writes the worker's lines on standard error, through a logger of its own, as the library installs none. It ends with status 0 at its stop, and with status 1 and the reason on standard error otherwise.
//!
//! The crate's tests start it in a process of its own, as `tests/sdk/worker.rs` says.

use std::io::Write as _;
use std::process::ExitCode;
use std::time::Duration;

use kinegraph_sdk::{Failed, Job, Worker, effect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a reminder takes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Reminder {
    /// The order that the customer is reminded of.
    #[schemars(transform = kinegraph_sdk::takes::expression)]
    order_id: String,
    /// How long to wait before the reminder, in seconds.
    after_seconds: u64,
}

/// What a reminder gives.
#[derive(Serialize, JsonSchema)]
struct Reminded {
    /// What the customer is told.
    said: String,
}

/// Reminds a customer of an order once the time given has passed.
async fn remind(job: Job, config: Reminder) -> Result<Reminded, Failed> {
    tokio::time::sleep(Duration::from_secs(config.after_seconds)).await;
    Ok(Reminded {
        said: format!("Your order {} is waiting ({}).", config.order_id, job.key()),
    })
}

/// The program's logger: each of the worker's lines on standard error.
struct Said;

impl log::Log for Said {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Warn
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "this is the one place that writes the worker's lines"
    )]
    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let _ = writeln!(std::io::stderr(), "{}", record.args());
        }
    }

    fn flush(&self) {}
}

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes why the worker ended"
)]
fn main() -> ExitCode {
    if log::set_logger(&Said).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let config = Reminder {
        order_id: "o1".to_owned(),
        after_seconds: 3600,
    };
    let reminded = Reminded {
        said: "Your order o1 is waiting (k1).".to_owned(),
    };
    let kind = effect(
        "shop.remind@1",
        "Remind a customer of an order once a time has passed.",
        remind,
    )
    .example(config, reminded);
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
