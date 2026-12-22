// SPDX-License-Identifier: Apache-2.0
//! An effect's work, done in attempts (machine §5.2, §5.3): the first attempt that its firing asks for, each settlement judged as it arrives, and then another attempt or the firing's end.

use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::time::Duration;

use check::{Effect, Graph, Node, Retry, Shape};
use found::Found;
use graphs::{AnotherAttempt, EngineErrorType, Name};
use pointer::Pointer;
use runs::state::TokenId;
use runs::{
    Attempt, AttemptKey, Command, Error, Failure, Firing, Instant, JobKey, OpenJob, Phase, Reached,
    Settlement, State, Taken, Token, Violation,
};
use serde_json::{Map, Value, json};
use validator::Unmet;

use crate::not_applied::{KindSchema, NotApplied, NotCarriedOut};
use crate::phase::advance;
use crate::values::configuration::resolve_configuration;
use crate::values::reading::node_sources;
use crate::violation::{held, violation};
use crate::{attempt_key, errors, job_key, ready};

/// What an effect's firing comes to as it starts (machine §5.2).
pub(crate) enum Begun {
    /// Its configuration passes, its job is open, and the step asks for this `run`, of attempt 1.
    Asked(Command),
    /// Its configuration could not be worked out, or does not pass its kind's `config`: the firing fails with this error, and nothing is asked for.
    Failed(Error),
}

/// What a settlement comes to once it is judged (machine §5.3).
enum Judged {
    /// A result that passes the schema of `main`.
    Passed(Value),
    /// A failed attempt.
    Failed(FailedAttempt),
}

/// A failed attempt (machine §5.3): a failure that passes what the kind states, or the error that the engine makes of a settlement that does not pass.
pub(crate) struct FailedAttempt {
    /// The attempt's error, which the firing fails with where no other attempt is made.
    pub(crate) error: Error,
    /// Whether another attempt could help: the failure's own `retryable`, or, of an error that the engine makes, its row's last column (errors §3.1).
    pub(crate) retryable: bool,
    /// The wait before another attempt that the failure named, where it named one.
    pub(crate) named: Option<Duration>,
}

/// Starts the firing `firing` of the effect `effect`, whose node `node` stands at `place` in the document's `nodes`, at `now` (machine §5.2, types §2.5).
///
/// Its configuration is worked out over what the node reads, a field that gives no value left out, and validated against its kind's `config`. Where an expression of it fails, the firing fails with `expression.failed`, and where the configuration does not pass, with `config.violated`, whose `details` are the violation counted from the configuration; nothing is asked for. Otherwise the job opens, with the configuration as it was resolved, and the step asks `run` for attempt 1, which must not start before `now`. This build reads no secret, so the configuration fills no position from one and the `run` names none.
///
/// # Errors
///
/// Returns [`NotApplied::NotCarriedOut`] where the validator cannot read `config`. The start refuses such a graph, and a run's revision is the graph that it started from, so this is never met.
pub(crate) fn first_attempt(
    graph: &Graph,
    state: &mut State,
    place: usize,
    node: &Node,
    effect: &Effect,
    firing: &Firing,
    now: Instant,
) -> Result<Begun, NotApplied> {
    let data = Value::Object(node_sources(graph, state, node.id(), now));
    let config = match resolve_configuration(effect, place, &data) {
        Ok(config) => config,
        Err(failed) => {
            return Ok(Begun::Failed(errors::expression_failed(&failed.position)));
        }
    };
    let passed = held(effect.config_schema(), &Value::Object(config.clone()))
        .map_err(|_| unreadable(node, KindSchema::Config))?;
    if let Some(violation) = passed {
        return Ok(Begun::Failed(errors::config_violated(&violation)));
    }
    let job = job_key(&state.run, &firing.node, &firing.tag);
    let command = run(
        node,
        effect,
        &job,
        NonZeroU32::MIN,
        firing,
        config.clone(),
        now,
    );
    state.jobs.insert(
        job,
        OpenJob {
            firing: firing.clone(),
            attempt: NonZeroU32::MIN,
            config,
            secrets: Vec::new(),
        },
    );
    Ok(Begun::Asked(command))
}

/// Returns the state and the commands, before its end, of the step that takes the `attempt_settled` of `key` with `settlement` at `now`; or none where `key` is not the key of the newest attempt of a job that is open, as of an attempt that settled before, one after which another was asked for, or one that the run never asked for. Such an occurrence changes nothing and records no taken id (machine §5.3, §5.9).
///
/// The attempt's key is taken, and the settlement is judged. A result is validated against the schema of `main`: one that passes closes the job, and the firing succeeds and emits it on `main`; one that does not is a failed attempt, with `result.violated`. A failure is judged against what the kind states (errors §4): one that does not pass is a failed attempt with `failure.violated`, which keeps what the failure said of another attempt. After a failed attempt, [`another_attempt`] decides: the step asks `run` for the next attempt under the job's key, with the configuration as it was resolved, not to start before `now` and [`wait_before`] it; or the job closes and the firing fails with the attempt's error. Every node that then becomes ready fires.
///
/// # Errors
///
/// Returns [`NotApplied::NotCarriedOut`] where the validator cannot read the schema of `main` or the schema of a stated failure's `details`. The start refuses such a graph, so this is never met.
pub(crate) fn attempt_settled(
    graph: &Graph,
    state: &State,
    key: &AttemptKey,
    settlement: &Settlement,
    now: Instant,
) -> Result<Option<(State, Vec<Command>)>, NotApplied> {
    let Some((job, open)) =
        (state.jobs.iter()).find(|(job, open)| attempt_key(job, open.attempt) == *key)
    else {
        return Ok(None);
    };
    if state.firings.get(&open.firing).map(Reached::phase) != Some(Phase::Running) {
        return Ok(None);
    }
    // A job that this build opens is an effect's, so a job of another node is none that it opened.
    let Some((node, effect)) = effect_of(graph, &open.firing.node) else {
        return Ok(None);
    };
    let (job, open) = (job.clone(), open.clone());
    let judged = judged(node, effect, settlement)?;
    let mut state = state.clone();
    state
        .taken
        .insert(Taken::AttemptSettled { key: key.clone() });
    let mut commands = Vec::new();
    let reached = match judged {
        Judged::Passed(result) => {
            state.tokens.push(Token {
                id: TokenId::Firing,
                node: open.firing.node.clone(),
                port: Name::main(),
                tag: open.firing.tag.clone(),
                payload: result,
            });
            Some(Reached::Succeeded {
                active: BTreeSet::from([Name::main()]),
            })
        }
        Judged::Failed(failed) => match another_attempt(effect.retry(), open.attempt, &failed) {
            Some(next) => {
                let not_before =
                    now.later_by(wait_before(effect.retry(), open.attempt, failed.named));
                commands.push(run(
                    node,
                    effect,
                    &job,
                    next,
                    &open.firing,
                    open.config.clone(),
                    not_before,
                ));
                state.jobs.insert(
                    job.clone(),
                    OpenJob {
                        attempt: next,
                        ..open.clone()
                    },
                );
                None
            }
            None => Some(Reached::Failed {
                error: failed.error,
            }),
        },
    };
    if let Some(reached) = reached {
        state.jobs.remove(&job);
        if let Some(current) = state.firings.get_mut(&open.firing) {
            advance(current, reached);
        }
    }
    commands.extend(ready::fire_ready(graph, &mut state, now)?);
    Ok(Some((state, commands)))
}

/// Returns the number of the next attempt at a job after its attempt numbered `made` failed as `failed` says, or none where no other attempt is made (machine §5.3): another is made where the failure allows one and fewer than the `attempts` of `retry` have been made, counted from the job's first. The page's clause on `non_retryable_error_types` waits for the check to give that list, which it refuses so far.
pub(crate) fn another_attempt(
    retry: &Retry,
    made: NonZeroU32,
    failed: &FailedAttempt,
) -> Option<NonZeroU32> {
    (failed.retryable && made < retry.attempts())
        .then(|| made.checked_add(1))
        .flatten()
}

/// Returns the wait before the attempt that follows the attempt numbered `made` (machine §5.3): `first_seconds` of `retry` before the second, and `factor` times longer before each one after; or `named`, the wait that the failure named, where it is longer. The seconds are made a duration in one place, [`duration_of`].
pub(crate) fn wait_before(retry: &Retry, made: NonZeroU32, named: Option<Duration>) -> Duration {
    let wait = duration_of(retry.first_seconds() * power_of(retry.factor(), made.get() - 1));
    named.map_or(wait, |named| named.max(wait))
}

/// Returns `factor` to the power `power`, by squaring: the factor is squared step by step, and each square that a bit of `power` names is multiplied in, from the lowest bit up, with `*` alone. It stops once the product is infinite.
///
/// No power of the standard library is used: of `powi` and `powf` it says that their precision varies by platform and by Rust version, and can differ within one execution. Each `*` is rounded as IEEE 754 says, in an order that the source fixes, so a wait is the same bit for bit wherever a step runs (law L1).
pub(crate) fn power_of(factor: f64, power: u32) -> f64 {
    let (mut product, mut square, mut left) = (1.0_f64, factor, power);
    while left > 0 && product.is_finite() {
        if left & 1 == 1 {
            product *= square;
        }
        left >>= 1;
        if left > 0 {
            square *= square;
        }
    }
    product
}

/// Returns `seconds` as a duration, rounded to the nearest nanosecond, as the standard library rounds them: the longest duration where they are more than it holds, and none where they are not more than 0.
pub(crate) fn duration_of(seconds: f64) -> Duration {
    Duration::try_from_secs_f64(seconds).unwrap_or(if seconds > 0.0 {
        Duration::MAX
    } else {
        Duration::ZERO
    })
}

/// Returns the `run` of the attempt numbered `number` at the job `job` of the firing `firing` of the effect `effect`, of the node `node`, given `config`, not to start before `not_before` (machine §3).
fn run(
    node: &Node,
    effect: &Effect,
    job: &JobKey,
    number: NonZeroU32,
    firing: &Firing,
    config: Map<String, Value>,
    not_before: Instant,
) -> Command {
    Command::Run(Attempt {
        key: attempt_key(job, number),
        job: job.clone(),
        attempt: number,
        node: firing.node.clone(),
        tag: firing.tag.clone(),
        kind: node.kind().clone(),
        version: node.version().clone(),
        config,
        secrets: Vec::new(),
        timeout_seconds: effect.timeout_seconds(),
        not_before,
    })
}

/// Returns the node `id` of `graph` with its effect, or none where it is not an effect's.
fn effect_of<'g>(graph: &'g Graph, id: &Name) -> Option<(&'g Node, &'g Effect)> {
    let node = graph.nodes().iter().find(|node| node.id() == id)?;
    match node.shape() {
        Shape::Effect(effect) => Some((node, effect)),
        Shape::Trigger(_) | Shape::Transform(_) | Shape::Choice(_) | Shape::Wait(_) => None,
    }
}

/// Returns what `settlement` of an attempt at the work of `effect`, of the node `node`, comes to (machine §5.3, errors §4).
fn judged(node: &Node, effect: &Effect, settlement: &Settlement) -> Result<Judged, NotApplied> {
    Ok(match settlement {
        Settlement::Result(result) => match held(effect.main_schema(), result)
            .map_err(|_| unreadable(node, KindSchema::Main))?
        {
            None => Judged::Passed(result.clone()),
            Some(violation) => Judged::Failed(FailedAttempt {
                error: errors::result_violated(&violation),
                retryable: engine_retryable(EngineErrorType::ResultViolated, None),
                named: None,
            }),
        },
        Settlement::Failure(failure) => match failure_violation(node, effect, failure)? {
            None => Judged::Failed(FailedAttempt {
                error: failure.error.clone(),
                retryable: failure.retryable,
                named: failure.retry_after_seconds,
            }),
            Some(violation) => Judged::Failed(FailedAttempt {
                error: errors::failure_violated(&violation),
                retryable: engine_retryable(EngineErrorType::FailureViolated, Some(failure)),
                named: failure.retry_after_seconds,
            }),
        },
    })
}

/// Returns whether another attempt may follow an attempt that the engine failed with `made`, by its row's last column (errors §3.1): allowed, not allowed, or as `said`, the failure that did not pass, said.
fn engine_retryable(made: EngineErrorType, said: Option<&Failure>) -> bool {
    match made.another_attempt() {
        Some(AnotherAttempt::Allowed) => true,
        Some(AnotherAttempt::AsTheFailureSaid) => said.is_some_and(|failure| failure.retryable),
        Some(AnotherAttempt::NotAllowed) | None => false,
    }
}

/// Returns nothing where `failure` passes what `effect`'s kind states, or the violation that describes it, counted from the failure (errors §4).
///
/// A failure passes where its error type is one that the kind states, with the `details` that it states for it, and none where it states none; or one of the four that a library or a provider makes, with the `details` that its row of errors §3.1 states. A stated type whose failure holds no `details` though its kind states them does not pass: an error holds the `details` that its type states (errors §1).
fn failure_violation(
    node: &Node,
    effect: &Effect,
    failure: &Failure,
) -> Result<Option<Violation>, NotApplied> {
    let error_type = &failure.error.error_type;
    let schema = if let Some(stated) = effect.failures().get(error_type) {
        stated.details.clone()
    } else if let Some(made) = EngineErrorType::of(error_type).filter(|made| made.in_a_failure()) {
        row_details(made)
    } else {
        let types = (effect.failures().keys().cloned())
            .chain(
                (EngineErrorType::ALL.into_iter())
                    .filter(|made| made.in_a_failure())
                    .map(EngineErrorType::error_type),
            )
            .map(|error_type| Value::String(error_type.0))
            .collect();
        return Ok(Some(violation(&Unmet {
            at: Pointer::root().key("type"),
            keyword: "enum".to_owned(),
            keyword_at: Pointer::root().key("enum"),
            expected: Some(Value::Array(types)),
            found: Found::String,
            of_a_key: false,
        })));
    };
    let details_at = Pointer::root().key("details");
    let unmet = |keyword: &str, expected: Value, found: Found| {
        Some(violation(&Unmet {
            at: details_at.clone(),
            keyword: keyword.to_owned(),
            keyword_at: Pointer::root().key(keyword),
            expected: Some(expected),
            found,
            of_a_key: false,
        }))
    };
    Ok(match (schema, &failure.error.details) {
        (None, None) => None,
        (None, Some(_)) => unmet("false", Value::Bool(false), Found::Object),
        (Some(_), None) => unmet("required", json!(["details"]), Found::Missing),
        (Some(schema), Some(details)) => held(&schema, &Value::Object(details.clone()))
            // A stated schema that the validator cannot read is refused at the start, and a row's is the machine's own, which it reads, so this is never met.
            .map_err(|_| {
                unreadable(
                    node,
                    KindSchema::Details {
                        error_type: error_type.clone(),
                    },
                )
            })?
            .map(|violation| Violation {
                at: (violation.at.steps()).fold(details_at.clone(), |at, step| at.key(&step)),
                ..violation
            }),
    })
}

/// Returns the schema of the `details` that the row of errors §3.1 states for `made`, one of the four that a library or a provider makes, or none where it states none: `attempt.crashed`, and every type that is not of the four, whose `details` no failure is judged by here.
fn row_details(made: EngineErrorType) -> Option<Map<String, Value>> {
    let object = |properties: Value, required: Value| {
        let schema = json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        });
        schema.as_object().cloned()
    };
    match made {
        EngineErrorType::SecretNotFound => object(
            json!({"name": {"type": "string"}, "what": {"enum": ["folder", "space", "file", "text"]}}),
            json!(["name", "what"]),
        ),
        EngineErrorType::ConnectionNotFound => {
            object(json!({"name": {"type": "string"}}), json!(["name"]))
        }
        EngineErrorType::ConfigViolated => Violation::schema().as_object().cloned(),
        EngineErrorType::AttemptCrashed
        | EngineErrorType::AttemptLost
        | EngineErrorType::AttemptTimedOut
        | EngineErrorType::AttemptNoWorker
        | EngineErrorType::AttemptNoRunner
        | EngineErrorType::ClosingMissing
        | EngineErrorType::ResultViolated
        | EngineErrorType::FailureViolated
        | EngineErrorType::ExpressionFailed
        | EngineErrorType::EmissionViolated
        | EngineErrorType::CollectToleranceExceeded
        | EngineErrorType::CallNotLive
        | EngineErrorType::CallNotCallable
        | EngineErrorType::CallArgumentsViolated
        | EngineErrorType::CallTooDeep
        | EngineErrorType::CallNotCompleted
        | EngineErrorType::RunEnded
        | EngineErrorType::ItemUpstreamFailed
        | EngineErrorType::ItemSkipped
        | EngineErrorType::RunUnansweredFailure
        | EngineErrorType::RunStalled
        | EngineErrorType::RunNoOutput
        | EngineErrorType::EngineFailed
        | EngineErrorType::EngineLost
        | EngineErrorType::SubscriptionNoResult => None,
    }
}

/// Returns the refusal of the graph whose node `node` states, through its kind, the schema `schema` that the validator cannot read.
fn unreadable(node: &Node, schema: KindSchema) -> NotApplied {
    NotApplied::NotCarriedOut(vec![NotCarriedOut::Schema {
        node: node.id().clone(),
        schema,
    }])
}
