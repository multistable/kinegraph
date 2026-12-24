# SPDX-License-Identifier: Apache-2.0
"""The models of the worker's calls: what they read, what they write, and that they are current."""

import json
from datetime import UTC, datetime, timedelta, timezone
from pathlib import Path

import jsonschema
import pytest
from generated import Checked, checked
from jobs import engine_instant
from pydantic import JsonValue, TypeAdapter, ValidationError
from schemas import definition, validate

from kinegraph.model import Model
from kinegraph.runs import calls
from kinegraph.runs.calls import (
    Beat,
    BeatReply,
    BeatVerdict,
    Failure,
    SecretRead,
    SettleFailure,
    SettleReplyVerdict,
    SettleReplyViolated,
    SettleResult,
    SettleVerdict,
    Take,
    TakeReply,
    Violation,
)

# The model that the generator writes.
MODEL = Path(calls.__file__)

# The key of the job that the values name, in the form of machine §4: the run's id, and the
# firing, which is the node and the root tag.
KEY = '["run-1",["refund",[]]]'

# What `settle` replies, read as one of its two forms.
SETTLE_REPLY = TypeAdapter(SettleReplyVerdict | SettleReplyViolated)

# What `take` replies, with one attempt at an effect's work that reads one secret.
TAKEN = json.dumps(
    {
        "jobs": [
            {
                "key": KEY,
                "attempt": 1,
                "kind": "shop.refund",
                "version": "1",
                "run": "run-1",
                "node": "refund",
                "tag": "[]",
                "space": "team-a",
                "given": {"config": {"order": "A-1", "amount": 12.5, "key": None}},
                "connection": "shop-eu",
                "secrets": [{"name": "shop_key", "at": "/key"}],
                "deadline": "2026-12-20T23:00:30Z",
                "trace": "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            }
        ]
    },
    separators=(",", ":"),
)


def complaint(defined: str, value: JsonValue) -> str | None:
    """Returns the tests' judge's complaint of one definition about a value, or none."""
    try:
        validate(value, definition("worker.v1.json", defined))
    except jsonschema.ValidationError as refused:
        return refused.message
    return None


def test_an_attempt_is_read_as_the_engine_writes_it() -> None:
    """The models hold all that an attempt at an effect's work says, its key and tag as their texts.

    Scenario: what `take` replies with one attempt that names a connection and reads one secret is
    read, and written again through the models' writer.

    Expected behavior:
    - the key and the tag are the texts that the reply gives, and the attempt's number is 1;
    - the configuration holds null where the secret goes, and the secret names that position;
    - what is written is the reply, byte for byte.
    """
    taken = TakeReply.model_validate_json(TAKEN)

    job = taken.jobs[0].root
    assert (job.key, job.tag, job.attempt) == (KEY, "[]", 1)
    assert job.given.config["key"] is None
    assert [(secret.name, secret.at) for secret in job.secrets] == [("shop_key", "/key")]
    assert taken.written() == TAKEN


def test_an_attempt_s_number_written_with_a_zero_fraction_is_read_as_that_number() -> None:
    """An attempt's number written `2.0` is read as `2`, as the Rust library reads it.

    Types §2.6 makes `1` and `1.0` the same value.

    Scenario: what `take` replies is read with its attempt's number written `2.0`, and then `2.5`.

    Expected behavior:
    - `2.0` is read as the number 2;
    - `2.5` is refused, as pydantic's `ValidationError`.
    """
    reply = json.loads(TAKEN)
    reply["jobs"][0]["attempt"] = 2.0

    job = TakeReply.model_validate_json(json.dumps(reply)).jobs[0].root
    assert (job.key, job.attempt) == (KEY, 2)
    reply["jobs"][0]["attempt"] = 2.5
    with pytest.raises(ValidationError):
        TakeReply.model_validate_json(json.dumps(reply))


CRASHED = Failure(type="attempt.crashed", message="the code ended", retryable=True)


@pytest.mark.parametrize(
    ("defined", "body", "written"),
    [
        (
            "Take",
            Take(
                protocol=1, name="refunds-1", build="4fc4313", kinds=["shop.refund@1"], max_jobs=1
            ),
            {
                "protocol": 1,
                "name": "refunds-1",
                "build": "4fc4313",
                "kinds": ["shop.refund@1"],
                "max_jobs": 1,
            },
        ),
        (
            "Take",
            Take(
                protocol=1,
                name="refunds-1",
                build="4fc4313",
                kinds=["shop.refund@1"],
                max_jobs=1,
                wait_seconds=None,
            ),
            {
                "protocol": 1,
                "name": "refunds-1",
                "build": "4fc4313",
                "kinds": ["shop.refund@1"],
                "max_jobs": 1,
            },
        ),
        ("Beat", Beat(protocol=1, key=KEY, attempt=1), {"protocol": 1, "key": KEY, "attempt": 1}),
        (
            "Settle",
            SettleResult(protocol=1, key=KEY, attempt=1, result={"refund": "R-9", "note": None}),
            {"protocol": 1, "key": KEY, "attempt": 1, "result": {"refund": "R-9", "note": None}},
        ),
        (
            "Settle",
            SettleResult(protocol=1, key=KEY, attempt=1, result=None),
            {"protocol": 1, "key": KEY, "attempt": 1, "result": None},
        ),
        (
            "Settle",
            SettleResult(protocol=1, key=KEY, attempt=1, result=0),
            {"protocol": 1, "key": KEY, "attempt": 1, "result": 0},
        ),
        (
            "Settle",
            SettleFailure(protocol=1, key=KEY, attempt=1, failure=CRASHED),
            {
                "protocol": 1,
                "key": KEY,
                "attempt": 1,
                "failure": {
                    "type": "attempt.crashed",
                    "message": "the code ended",
                    "retryable": True,
                },
            },
        ),
    ],
)
def test_the_bodies_write_what_the_worker_says(
    defined: str, body: Model, written: JsonValue
) -> None:
    """Each body writes its members, a null that is its value among them, and leaves out the rest.

    Scenario: a `take` that waits for no job, one given its wait as None, a `beat`, and a `settle`
    with a result that holds a
    null, with the result null, with the result 0 and with a bare failure are written through the
    models' writer, and validated against their definitions in `contracts/schemas/worker.v1.json`,
    each read alone.

    Expected behavior:
    - neither `take` holds `wait_seconds`, and the failure holds `type`, `message` and
      `retryable` alone;
    - a result of null or 0 is written, and so is a null inside a result;
    - each passes its definition.
    """
    text = body.written()

    assert json.loads(text) == written
    assert complaint(defined, json.loads(text)) is None


@pytest.mark.parametrize(
    ("defined", "model_type", "value"),
    [
        pytest.param(
            "Violation",
            Violation,
            {"at": "/refund", "expected": "text", "found": "integer"},
            id="a-kind-that-is-none-of-the-seven",
        ),
        pytest.param(
            "Violation",
            Violation,
            {"at": "refund", "expected": "text", "found": "number"},
            id="a-place-that-is-no-pointer",
        ),
        pytest.param(
            "SecretRead",
            SecretRead,
            {"name": "shop_key", "at": ""},
            id="a-secret-at-the-whole-configuration",
        ),
        pytest.param(
            "SecretRead",
            SecretRead,
            {"name": "shop_key", "at": "/a~2"},
            id="a-secret-at-no-pointer",
        ),
    ],
)
def test_a_place_or_a_kind_that_is_not_written_so_is_refused(
    defined: str, model_type: type[Model], value: JsonValue
) -> None:
    """A violation's kind is one of seven and its place a pointer, and a secret's place is inside.

    Scenario: a violation whose kind is `integer`, which is no kind of value, one whose place has
    no slash first, a read of a secret at the empty pointer, and one at an escape of no form are
    validated against their definitions and read by the models.

    Expected behavior:
    - the schema has a complaint about each;
    - the models refuse each, as pydantic's `ValidationError`.
    """
    assert complaint(defined, value) is not None
    with pytest.raises(ValidationError):
        model_type.model_validate(value)


def test_each_kind_found_is_its_word() -> None:
    """A violation's kind is read and written as its word, each of the seven.

    Scenario: a violation is read with each of the seven words as its kind, and written again.

    Expected behavior:
    - each passes the definition and is read as the member of `Found` of that word;
    - each is written back with that word.
    """
    for word in ["null", "boolean", "number", "string", "array", "object", "missing"]:
        value: JsonValue = {"at": "", "expected": "text", "found": word}
        assert complaint("Violation", value) is None
        read = Violation.model_validate(value)
        assert read.found is calls.Found(word)
        assert json.loads(read.written())["found"] == word


def test_a_wait_that_is_not_finite_is_refused() -> None:
    """A failure cannot be made with a wait that JSON does not write.

    Scenario: a failure is made with a wait of NaN seconds, and of infinitely many.

    Expected behavior:
    - each is refused, at the wait.
    """
    for wait in (float("nan"), float("inf")):
        with pytest.raises(ValidationError) as refused:
            Failure(type="attempt.crashed", message="", retryable=True, retry_after_seconds=wait)

        assert [error["loc"] for error in refused.value.errors()] == [("retry_after_seconds",)]


@pytest.mark.parametrize(
    ("defined", "model", "body"),
    [
        pytest.param(
            "Take",
            Take,
            {
                "protocol": 1,
                "name": "refunds-1",
                "build": "4fc4313",
                "kinds": ["shop.refund@1\n"],
                "max_jobs": 1,
            },
            id="a-kind",
        ),
        pytest.param(
            "SettleFailure",
            SettleFailure,
            {
                "protocol": 1,
                "key": KEY,
                "attempt": 1,
                "failure": {"type": "shop.busy\n", "message": "", "retryable": True},
            },
            id="an-error-type",
        ),
    ],
)
def test_a_line_feed_after_what_a_pattern_ends_with_is_refused(
    defined: str, model: type[Model], body: JsonValue
) -> None:
    """A text that a pattern ends with, and then a line feed, is refused, as the engine refuses it.

    Scenario: a body of `take` whose kind, and one of `settle` whose error type, ends with a line
    feed is read by its model, judged by its definition through the tests' judge, and judged by
    the schema library alone.

    Expected behavior:
    - the model refuses it;
    - the tests' judge refuses it, at the pattern;
    - the library alone takes it, as Python's `re.search` finds `$` before a final line feed.
    """
    with pytest.raises(ValidationError):
        model.model_validate(body)
    assert "does not match" in (complaint(defined, body) or "")
    # The library alone raises nothing.
    jsonschema.validate(body, definition("worker.v1.json", defined))


def test_the_replies_are_read_and_read_past_a_member_more() -> None:
    """A reply is read past a member that the models lack, and `violated` needs its violation.

    Scenario: what `beat` and `settle` reply are read with a member more, `settle`'s reply
    `violated` is read without its violation, and validated against `SettleReply`, and `accepted`
    is read beside a violation.

    Expected behavior:
    - the replies' verdicts are `stop` and `violated`, with the violation's position;
    - `accepted` beside a violation reads as the verdict's form, as only `violated` is the other;
    - `violated` with no violation is refused by the models and by the schema.
    """
    beaten = BeatReply.model_validate_json('{"verdict":"stop","note":1}')
    settled = SETTLE_REPLY.validate_json(
        '{"verdict":"violated","violation":{"at":"/refund","expected":"text","found":"number"},'
        '"note":1}'
    )

    assert beaten.verdict is BeatVerdict.stop
    assert isinstance(settled, SettleReplyViolated)
    assert settled.violation.at == "/refund"
    assert SETTLE_REPLY.validate_json('{"verdict":"ended"}') == SettleReplyVerdict(
        verdict=SettleVerdict.ended
    )
    assert SETTLE_REPLY.validate_json(
        '{"verdict":"accepted","violation":{"at":"/refund","expected":"text","found":"number"}}'
    ) == SettleReplyVerdict(verdict=SettleVerdict.accepted)
    with pytest.raises(ValidationError):
        SETTLE_REPLY.validate_json('{"verdict":"violated"}')
    assert complaint("SettleReply", {"verdict": "violated"}) is not None


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    tag: str\n", "", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed model with the worker's profile, first
    as it is, then with a field taken out.

    Expected behavior:
    - the copy as it is passes;
    - the other fails, and the check leaves it as it was.
    """
    assert checked(tmp_path, MODEL, "worker", there, planted) == Checked(exits=exits, left=True)


@pytest.mark.parametrize(
    ("at", "expected"),
    [
        pytest.param(datetime(2026, 12, 21, 9, 30, tzinfo=UTC), "2026-12-21T09:30:00Z", id="whole"),
        pytest.param(
            datetime(2026, 12, 21, 9, 30, 1, 123456, tzinfo=UTC),
            "2026-12-21T09:30:01.123456Z",
            id="fraction",
        ),
        pytest.param(
            datetime(2026, 12, 21, 9, 30, 1, 123450, tzinfo=UTC),
            "2026-12-21T09:30:01.12345Z",
            id="closing-zero",
        ),
        pytest.param(
            datetime(2026, 12, 21, 9, 30, 1, 100000, tzinfo=UTC),
            "2026-12-21T09:30:01.1Z",
            id="closing-zeros",
        ),
        pytest.param(
            datetime(2026, 12, 21, 10, 30, 1, 500000, tzinfo=timezone(timedelta(hours=1))),
            "2026-12-21T09:30:01.5Z",
            id="another-offset",
        ),
    ],
)
def test_the_tests_write_a_deadline_as_the_engine_writes_an_instant(
    at: datetime, expected: str
) -> None:
    """The tests write a job's deadline in the one form in which the engine writes an instant.

    Scenario: fixed instants, as the clock gives them one time in ten: a whole second, a fraction,
    fractions whose microseconds end in zeros, and one at another offset.

    Expected behavior:
    - each is written in UTC with `Z`, with no fraction where there is none, and with no `0` at
      the end of the fraction.
    """
    assert engine_instant(at) == expected
