// SPDX-License-Identifier: Apache-2.0
//! A stand-in's `error`, held to what an attempt of its node can fail with, and one that settles as a failure that the engine made held to what its type's row says of another attempt (scenario §2, errors §5).

use check::Effect;
use found::Found;
use graphs::{AnotherAttempt, EngineErrorType, FailsAnAttempt};
use machine::{details_violated, violation};
use pointer::Pointer;
use rehearsals::Unfit;
use runs::{Failure, Made, NotMade, Violation};
use serde_json::Value;
use validator::Unmet;

use super::Fault;

/// Returns nothing where `failure`, the `error` at `at`, is one that an attempt at `effect`'s work can fail with, and else its `error_refused`: with no violation where its error type is not one of those; with the violation of its details, counted from the failure, where they do not pass (errors §5); and, of an `error` that settles as a failure that the engine made, with the violation of what it says of another attempt where that is not what its type's row says (scenario §2).
///
/// Of which kinds an attempt can fail with a type is the published language's to say ([`graphs::ErrorType::fails_an_attempt`]), whether the details pass is the machine's ([`details_violated`]), which judges a failure of a run the same way, and whether an `error` is a failure that the engine made is [`Made::new`]'s, asked of every `error` whose type is one that such a failure may name ([`EngineErrorType::in_a_made_failure`]): the reader judges none of the three again, and it reads the row's word ([`AnotherAttempt::retryable`]) only to write the violation of a refusal that [`Made::new`] made ([`not_its_row`]).
///
/// # Errors
///
/// [`Fault::NotMade`], where [`Made::new`] refuses such an `error` for its type or its details though the machine's judge passed them. No input is known to reach it: see the fault.
pub(super) fn refused(
    effect: &Effect,
    failure: &Failure,
    at: Pointer,
) -> Result<Option<Unfit>, Fault> {
    let error_type = &failure.error.error_type;
    let of_its_kind = match error_type.fails_an_attempt() {
        FailsAnAttempt::OfEveryKind => true,
        FailsAnAttempt::OfAKindThatStatesIt => effect.manifested().states(error_type),
        // The check refuses a kind that states `connection` in this build, so no checked kind takes one.
        FailsAnAttempt::OfAKindThatTakesAConnection | FailsAnAttempt::OfNoKind => false,
    };
    if !of_its_kind {
        return Ok(Some(Unfit::ErrorRefused {
            at,
            violation: None,
        }));
    }
    if let Some(violation) = details_violated(effect.manifested(), &failure.error) {
        return Ok(Some(Unfit::ErrorRefused {
            at,
            violation: Some(violation),
        }));
    }
    let Some(engine_type) =
        EngineErrorType::of(error_type).filter(|engine_type| engine_type.in_a_made_failure())
    else {
        return Ok(None);
    };
    match Made::new(failure.clone()) {
        Ok(_) => Ok(None),
        Err(NotMade::NotWhatItsRowSays) => Ok(Some(Unfit::ErrorRefused {
            at,
            violation: Some(not_its_row(engine_type, failure)),
        })),
        Err(not @ (NotMade::NotTheEngines | NotMade::NotItsDetails)) => Err(Fault::NotMade(not)),
    }
}

/// Returns the violation of what `failure`, of the type `engine_type`, says of another attempt, which [`Made::new`] found not to be what the type's row says, counted from the failure: at `/retryable` where `retryable` is not the row's, as `const` would refuse it ("the value true"); else at `/retry_after_seconds`, where a wait is named, as a schema that is `false` would refuse it ("no value"). Each is written as that keyword, so that its `expected` is in the validator's words, as every other violation's is. The row's word is the published language's ([`AnotherAttempt::retryable`]): it is read here only to write the violation, and judges nothing again.
fn not_its_row(engine_type: EngineErrorType, failure: &Failure) -> Violation {
    let unmet = |key: &str, keyword: &str, expected: Value, found: Found| {
        violation(&Unmet {
            at: Pointer::root().key(key),
            keyword: keyword.to_owned(),
            keyword_at: Pointer::root().key(keyword),
            expected: Some(expected),
            found,
            of_a_key: false,
        })
    };
    let retryable = engine_type
        .another_attempt()
        .and_then(AnotherAttempt::retryable);
    match retryable.filter(|retryable| *retryable != failure.retryable) {
        Some(retryable) => unmet("retryable", "const", Value::Bool(retryable), Found::Boolean),
        None => unmet(
            "retry_after_seconds",
            "false",
            Value::Bool(false),
            Found::Number,
        ),
    }
}
