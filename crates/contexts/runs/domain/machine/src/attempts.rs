// SPDX-License-Identifier: Apache-2.0
//! Work that is done outside the machine, in attempts (machine §5.2, §5.3): the first attempt that a firing asks for, an effect's or a mounted process's, and each settlement judged as it arrives. After a failed attempt at an effect's work comes another attempt or the firing's end; the work of a mounted process is tried once, and how its firing closes is `mounted.rs`'s.

pub(crate) mod mounted;

use std::num::NonZeroU32;
use std::time::Duration;

use check::{Effect, Graph, Manifested, Node, Retry, Shape};
use found::Found;
use graphs::{AnotherAttempt, EngineErrorType, Name};
use pointer::Pointer;
use runs::{
    Attempt, AttemptKey, Command, Error, Failure, Firing, Instant, JobKey, Made, OpenJob, Phase,
    Reached, Settled, Settlement, State, Taken, Violation, attempt_error_details, duration_of,
    state::TokenId,
};
use serde_json::{Map, Value, json};
use validator::{Unmet, Validator};

use crate::attempts::mounted::{closed_on_failed, failed};
use crate::phase::advance;
use crate::regions::Region;
use crate::values::configuration::resolve_configuration;
use crate::values::reading::node_sources;
use crate::values::violation::{entered, past_the_bound, too_large, violated, violation};
use crate::{attempt_key, errors, job_key, ready};

/// What a settlement of an attempt at an effect's work comes to once it is judged (machine §5.3).
pub(crate) enum Judged {
    /// A result that passes the schema of `main`.
    Passed(Value),
    /// A failed attempt, as the failure that it failed with (machine §5.3): a failure that was given and passes what the kind states, the error that the engine makes of what was given and does not pass, or a failure that the engine made of the attempt. Its error is the one that the firing fails with where no other attempt is made; its `retryable` is the failure's own, or, of an error that the engine makes, its row's last column (errors §3.1); and its `retry_after_seconds` is the wait before another attempt that the failure named, where it named one.
    Failed(Failure),
}

/// Starts the firing of the node `node` under the tag of `region`, an effect's or a mounted process's, which holds `manifested` and stands at `place` in the document's `nodes`, at `now`, and returns the `run` of attempt 1 (machine §5.2, types §2.5).
///
/// Its configuration is worked out over what the node reads, a field that gives no value left out, held to a value's bound (bounds §1), and validated against its kind's `config`. Where it passes, the job opens, with the configuration as it was resolved, and the `run` must not start before `now`. This build reads no secret, so the configuration fills no position from one and the `run` names none.
///
/// # Errors
///
/// The error that the firing fails with, where no job opens and nothing is asked for: `expression.failed`, where an expression of the configuration fails; and `config.violated`, where the configuration is past the bound or does not pass, whose `details` are the violation counted from the configuration. An effect's firing fails with it, and a mounted process's closes on `failed` with it (foundations §2.3).
pub(crate) fn first_attempt(
    graph: &Graph,
    state: &mut State,
    place: usize,
    node: &Node,
    manifested: &Manifested,
    region: &Region<'_>,
    now: Instant,
) -> Result<Command, Error> {
    let firing = region.firing(node.id());
    let data = Value::Object(node_sources(graph, state, region, node.id(), now));
    let config = match resolve_configuration(manifested, place, &data) {
        Ok(config) => config,
        Err(failed) => {
            return Err(errors::expression_failed(&failed.position));
        }
    };
    let resolved = Value::Object(config.clone());
    if let Some(violation) = entered(Some(manifested.config_validator()), &resolved) {
        return Err(errors::config_violated(&violation));
    }
    let job = job_key(&state.run, &firing.node, &firing.tag);
    let command = run(
        node,
        manifested,
        &job,
        NonZeroU32::MIN,
        &firing,
        config.clone(),
        now,
    );
    state.jobs.insert(
        job,
        OpenJob {
            firing,
            attempt: NonZeroU32::MIN,
            config,
            secrets: Vec::new(),
        },
    );
    Ok(command)
}

/// Returns the state and the commands, before its end, of the step that takes the `attempt_settled` of `key` with `settled` at `now`; or none where `key` is not the key of the newest attempt of a job that is open, as of an attempt that settled before, one after which another was asked for, or one that the run never asked for. Such an occurrence changes nothing and records no taken id (machine §5.3, §5.9).
///
/// The attempt's key is taken, and the settlement is judged. Of an effect, a result is held to a value's bound (bounds §1) and validated against the schema of `main`: one that passes both closes the job, and the firing succeeds and emits it on `main`; one that does not is a failed attempt, with `result.violated`. A failure is held to the bound and judged against what the kind states (errors §4): one that does not pass is a failed attempt with `failure.violated`, which keeps what the failure said of another attempt. A failure that the engine made is a failed attempt as it stands (machine §2). After a failed attempt, [`another_attempt`] decides: the step asks `run` for the next attempt under the job's key, with the configuration as it was resolved, not to start before `now` and [`wait_before`] it; or the job closes and the firing fails with the attempt's error. Of a mounted process, whose firing is open, since a closed one has no open job, the job closes, and the firing closes on `failed` with the error that [`failed`] gives: its work is tried once, whatever the failure says of another attempt. Every node that then becomes ready fires.
pub(crate) fn attempt_settled(
    graph: &Graph,
    state: &State,
    key: &AttemptKey,
    settled: &Settled,
    now: Instant,
) -> Option<(State, Vec<Command>)> {
    let (job, open) =
        (state.jobs.iter()).find(|(job, open)| attempt_key(job, open.attempt) == *key)?;
    if state.firings.get(&open.firing).map(Reached::phase) != Some(Phase::Running) {
        return None;
    }
    let (job, open) = (job.clone(), open.clone());
    let node = graph.node(&open.firing.node)?;
    let mut state = state.clone();
    state
        .taken
        .insert(Taken::AttemptSettled { key: key.clone() });
    let after = match node.shape() {
        Shape::Effect(effect) => {
            effect_settled(&mut state, node, effect, &job, &open, settled, now)
        }
        Shape::Mounted(mounted) => {
            let failed = failed(mounted.manifested(), settled);
            let id = TokenId::Firing;
            After::Ended(closed_on_failed(
                &mut state,
                &open.firing,
                id,
                &failed.error,
            ))
        }
        // A job that this build opens is an effect's or a mounted process's, so a job of another node is none that it opened.
        Shape::Trigger(_)
        | Shape::Transform(_)
        | Shape::Choice(_)
        | Shape::Wait(_)
        | Shape::Receive(_) => return None,
    };
    let mut commands = Vec::new();
    match after {
        After::Another(command) => commands.push(command),
        After::Ended(reached) => {
            state.jobs.remove(&job);
            if let Some(current) = state.firings.get_mut(&open.firing) {
                advance(current, reached);
            }
        }
    }
    commands.extend(ready::fire_ready(graph, &mut state, now));
    Some((state, commands))
}

/// What comes after an attempt at a job that settled (machine §5.3).
enum After {
    /// This `run`, of the next attempt at the job, which stays open.
    Another(Command),
    /// The end of the job, and of its firing, which reaches this.
    Ended(Reached),
}

/// Returns what comes after the attempt at the work of `effect`, of the node `node`, that settled with `settled` at `now`, the newest of the job `job`, which `open` holds, as [`attempt_settled`] says; in `state`, the token that a result makes, or the job with its next attempt.
fn effect_settled(
    state: &mut State,
    node: &Node,
    effect: &Effect,
    job: &JobKey,
    open: &OpenJob,
    settled: &Settled,
    now: Instant,
) -> After {
    let failed = match judged(effect, settled) {
        Judged::Passed(result) => {
            let (succeeded, token) = ready::succeeded_on_main(&open.firing, result);
            state.tokens.push(token);
            return After::Ended(succeeded);
        }
        Judged::Failed(failed) => failed,
    };
    let Some(next) = another_attempt(effect.retry(), open.attempt, &failed) else {
        return After::Ended(Reached::Failed {
            error: failed.error,
        });
    };
    let wait = wait_before(effect.retry(), open.attempt, failed.retry_after_seconds);
    let again = OpenJob {
        attempt: next,
        ..open.clone()
    };
    state.jobs.insert(job.clone(), again);
    After::Another(run(
        node,
        effect.manifested(),
        job,
        next,
        &open.firing,
        open.config.clone(),
        now.later_by(wait),
    ))
}

/// Returns the number of the next attempt at a job after its attempt numbered `number` failed as `failed` says, or none where no other attempt is made (machine §5.3): another is made where the failure allows one and fewer than the `attempts` of `retry` have been made, counted from the job's first. The page's clause on `non_retryable_error_types` waits for the check to give that list, which it refuses so far.
pub(crate) fn another_attempt(
    retry: &Retry,
    number: NonZeroU32,
    failed: &Failure,
) -> Option<NonZeroU32> {
    (failed.retryable && number < retry.attempts())
        .then(|| number.checked_add(1))
        .flatten()
}

/// Returns the wait before the attempt that follows the attempt numbered `number` (machine §5.3): `first_seconds` of `retry` before the second, and `factor` times longer before each one after; or `named`, the wait that the failure named, where it is longer. The seconds are made a duration in one place, [`duration_of`], by which the failure's own wait is read too.
pub(crate) fn wait_before(retry: &Retry, number: NonZeroU32, named: Option<Duration>) -> Duration {
    // A first wait of 0 seconds times a factor that has grown past every double is no number, and 0 seconds times anything are no wait.
    let wait = duration_of(retry.first_seconds() * power_of(retry.factor(), number.get() - 1))
        .unwrap_or_default();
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

/// Returns the `run` of the attempt numbered `number` at the job `job` of the firing `firing` of the node `node`, which holds `manifested`, given `config`, not to start before `not_before` (machine §3).
fn run(
    node: &Node,
    manifested: &Manifested,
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
        timeout_seconds: manifested.timeout_seconds(),
        not_before,
    })
}

/// Returns the node `id` of `graph` with its effect, or none where it is not an effect's.
pub(crate) fn effect_of<'g>(graph: &'g Graph, id: &Name) -> Option<(&'g Node, &'g Effect)> {
    let node = graph.node(id)?;
    match node.shape() {
        Shape::Effect(effect) => Some((node, effect)),
        Shape::Trigger(_)
        | Shape::Transform(_)
        | Shape::Choice(_)
        | Shape::Wait(_)
        | Shape::Mounted(_)
        | Shape::Receive(_) => None,
    }
}

/// Returns what `settled` of an attempt at the work of `effect` comes to (machine §2, §5.3, errors §4): what was given is judged, and a failure that the engine made is a failed attempt as it stands. An attempt at an effect's work gives a result or a failure, and only the program of a mounted process settles with nothing (machine §2): one that did would be a result that is not there, which does not pass, with `result.violated`.
pub(crate) fn judged(effect: &Effect, settled: &Settled) -> Judged {
    match settled {
        Settled::Given(Settlement::Result(result)) => {
            match entered(Some(effect.main_validator()), result) {
                None => Judged::Passed(result.clone()),
                Some(violation) => Judged::Failed(violated_result(&violation)),
            }
        }
        Settled::Given(Settlement::Failure(failure)) => {
            Judged::Failed(judged_failure(effect.manifested(), failure))
        }
        Settled::Made(made) => Judged::Failed(made.failure().clone()),
        Settled::Nothing => Judged::Failed(violated_result(&Violation {
            at: Pointer::root(),
            expected: "a result".to_owned(),
            found: Found::Missing,
        })),
    }
}

/// Returns the failure that the engine makes of a result that does not pass, as `violation` describes it: `result.violated`, with what its row says of another attempt (errors §3.1).
fn violated_result(violation: &Violation) -> Failure {
    Failure {
        error: errors::result_violated(violation),
        retryable: engine_retryable(EngineErrorType::ResultViolated, None),
        retry_after_seconds: None,
    }
}

/// Returns what `failure`, which a worker or the program of a mounted process gave of an attempt at the work of a node that holds `manifested`, fails the attempt with (errors §4): the failure itself where it passes, as [`failure_violation`] judges it, and else `failure.violated`, which keeps what the failure said of another attempt.
pub(crate) fn judged_failure(manifested: &Manifested, failure: &Failure) -> Failure {
    match failure_violation(manifested, failure) {
        None => failure.clone(),
        Some(violation) => Failure {
            error: errors::failure_violated(&violation),
            retryable: engine_retryable(EngineErrorType::FailureViolated, Some(failure)),
            retry_after_seconds: failure.retry_after_seconds,
        },
    }
}

/// Returns `settlement`, which a worker gave of `attempt`, an attempt of a run of `graph`, as it is to be recorded (worker §3, local §4): as it was given where it passes, and else as the failure that the engine makes of it, with its violation as its details. A result passes where it is within a value's bound (bounds §1) and passes the schema of its effect's port `main`; one that does not is `result.violated`. A failure passes where it is within the bound, its error type is one that the kind states, or one of the four that a library or a provider makes, and its details pass what is stated for that type; one that does not is `failure.violated`, which keeps what the failure said of another attempt (errors §4). It judges as [`apply`](crate::apply) judges a settlement that it takes as given, so the step's state is the same either way. Where `attempt`'s node is no effect's, the settlement is returned as it was given: no worker is handed an attempt at the work of another node.
#[must_use]
pub fn settled(graph: &Graph, attempt: &Attempt, settlement: Settlement) -> Settled {
    let given = Settled::Given(settlement);
    let Some((_, effect)) = effect_of(graph, &attempt.node) else {
        return given;
    };
    let Judged::Failed(failed) = judged(effect, &given) else {
        return given;
    };
    let violated = [
        EngineErrorType::ResultViolated,
        EngineErrorType::FailureViolated,
    ];
    if !EngineErrorType::of(&failed.error.error_type).is_some_and(|of| violated.contains(&of)) {
        return given;
    }
    let made = Made::new(failed);
    // Each of the two types allows what `judged` says of another attempt, and its details are the violation (errors §3.1), so `Made::new` takes it.
    made.map_or(given, Settled::Made)
}

/// Returns whether another attempt may follow an attempt that the engine failed with `engine_type`, by its row's last column (errors §3.1), as the published language reads it ([`AnotherAttempt::retryable`]): the row's word where it has one, else as `said`, the failure that did not pass, said; and no other attempt where the type has no row.
fn engine_retryable(engine_type: EngineErrorType, said: Option<&Failure>) -> bool {
    match engine_type.another_attempt().map(AnotherAttempt::retryable) {
        Some(Some(retryable)) => retryable,
        Some(None) => said.is_some_and(|failure| failure.retryable),
        None => false,
    }
}

/// Returns nothing where `failure` is within a value's bound and passes what the kind of `manifested` states, or the violation that describes it, counted from the failure (bounds §1, errors §4).
///
/// The bound is asked first, of the failure as it is written ([`past_the_bound`]). One that could not be written would be answered as past the bound, and no failure reaches that: only a map whose keys are not texts stops `serde_json` writing a value, and a failure's type holds none. A failure within the bound passes where its error type is one that the kind states, or one of the four that a library or a provider makes, and its `details` pass, as [`stated_violation`] says.
fn failure_violation(manifested: &Manifested, failure: &Failure) -> Option<Violation> {
    let bound = serde_json::to_value(failure).map_or_else(
        |_| Some(too_large(Found::Object)),
        |written| past_the_bound(&written),
    );
    if bound.is_some() {
        return bound;
    }
    stated_violation(manifested, &failure.error, EngineErrorType::in_a_failure)
}

/// Returns nothing where `payload`, which a node that holds `manifested` emits on its port `failed`, is an error that passes, or the violation that describes it, counted from the payload (types §2.5, errors §4): a value's bound, asked first (bounds §1); the form of an error, an exact object (errors §1); and then its error type, which is one that the kind states or one of the engine's that `also` takes, and its `details`, as [`details_violated`] says.
///
/// A run's step and a scenario's reader hold such a payload here alike, and differ in what `also` takes alone. A step takes none of the engine's, since an error that the work of a mounted process closes with is one of its kind's (errors §4). A reader takes those that an attempt at such work can fail with too, so that a scenario can show a failure that a rehearsal has no program to make: the step then closes the firing on `failed` with `emission.violated` (types §2.5).
#[must_use]
pub fn error_violated(
    manifested: &Manifested,
    payload: &Value,
    also: fn(EngineErrorType) -> bool,
) -> Option<Violation> {
    let form = Validator::new(&Error::schema()).ok();
    if let Some(violation) = entered(form.as_ref(), payload) {
        return Some(violation);
    }
    let Ok(error) = serde_json::from_value::<Error>(payload.clone()) else {
        // A value that passes the schema of an error's form is read as an error, since the schema states what the type reads.
        return Some(Violation {
            at: Pointer::root(),
            expected: "an error".to_owned(),
            found: Found::of(payload),
        });
    };
    stated_violation(manifested, &error, also)
}

/// Returns nothing where the type of `error` is one that the kind of `manifested` states, or one of the engine's that `also` takes, and its `details` pass [`details_violated`]; or the violation that describes it, counted from the error (errors §4): at `/type`, with the types that would have passed, or of its details.
fn stated_violation(
    manifested: &Manifested,
    error: &Error,
    also: fn(EngineErrorType) -> bool,
) -> Option<Violation> {
    let error_type = &error.error_type;
    if manifested.states(error_type) || EngineErrorType::of(error_type).is_some_and(also) {
        return details_violated(manifested, error);
    }
    let types = (manifested.error_types().cloned())
        .chain(
            (EngineErrorType::ALL.into_iter())
                .filter(|engine_type| also(*engine_type))
                .map(EngineErrorType::error_type),
        )
        .map(|error_type| Value::String(error_type.0))
        .collect();
    Some(violation(&Unmet {
        at: Pointer::root().key("type"),
        keyword: "enum".to_owned(),
        keyword_at: Pointer::root().key("enum"),
        expected: Some(Value::Array(types)),
        found: Found::String,
        of_a_key: false,
    }))
}

/// Returns nothing where the `details` of `error`, which the work of a node that holds `manifested` failed with, pass what is stated of them, or the violation that describes them, counted from the error (errors §1, §4). It is the one place where an error's details are held to its type, for the machine and for every reader above it.
///
/// What is stated of them is what the kind states for the error's type, where it states the type, and else the details that errors §3.1 states for its type, where it is an error of an attempt ([`attempt_error_details`]); of any other type, nothing is. Details that a schema states pass it. Two violations have no schema to fail, and each is written as the keyword that a schema would state, so that its `expected` is in the validator's words, as every other violation's is: details where none are stated, as `false` at `/details` would refuse them ("no value"), and none where some are, as `required` would ("this key, which is required"). A schema that the validator did not read is answered as the first where details are given, and as the second where none are.
#[must_use]
pub fn details_violated(manifested: &Manifested, error: &Error) -> Option<Violation> {
    let error_type = &error.error_type;
    let engine;
    let read = if manifested.states(error_type) {
        manifested.details_validator(error_type).map(Ok)
    } else {
        // An error of an attempt's schema is its type's in the published language, which the validator reads, as `a_library_type_s_failure_is_validated_against_its_row`, which passes a failure of each such type, holds; one that it did not read is answered below as details that do not pass.
        engine = EngineErrorType::of(error_type)
            .and_then(attempt_error_details)
            .map(|schema| Validator::new(&schema));
        engine.as_ref().map(Result::as_ref)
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
    match (read, &error.details) {
        (None, None) => None,
        (None | Some(Err(_)), Some(_)) => unmet("false", Value::Bool(false), Found::Object),
        (Some(_), None) => unmet("required", json!(["details"]), Found::Missing),
        (Some(Ok(validator)), Some(details)) => {
            violated(validator, &Value::Object(details.clone())).map(|violation| Violation {
                at: (violation.at.steps()).fold(details_at.clone(), |at, step| at.key(&step)),
                ..violation
            })
        }
    }
}
