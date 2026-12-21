# SPDX-License-Identifier: Apache-2.0
"""The models of the worker's calls: what they read and what they write."""

import json

import pytest
from pydantic import ValidationError

from kinegraph.runs.calls import (
    Beat,
    BeatReply,
    BeatVerdict,
    Failure,
    SettleFailure,
    SettleReply,
    SettleResult,
    SettleVerdict,
    Take,
    TakeReply,
)

# The key of the job that the values name, as the machine writes it.
KEY = '["run-1","refund",[]]'

# What `take` answers, with one attempt at an effect's work that reads one secret.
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


def test_an_attempt_is_read_as_the_engine_writes_it() -> None:
    """The models hold all that an attempt at an effect's work says, its key and tag as their texts.

    Scenario: what `take` answers with one attempt that names a connection and reads one secret is
    read, and written again.

    Expected behavior:
    - the key and the tag are the texts that the answer gives, and the attempt's number is 1;
    - the configuration holds null where the secret goes, and the secret names that position;
    - what is written is the answer, byte for byte.
    """
    taken = TakeReply.model_validate_json(TAKEN)

    job = taken.jobs[0].root
    assert (job.key, job.tag, job.attempt) == (KEY, "[]", 1)
    assert job.given.config["key"] is None
    assert [(secret.name, secret.at) for secret in job.secrets] == [("shop_key", "/key")]
    assert taken.model_dump_json(exclude_none=True) == TAKEN


def test_the_bodies_write_what_the_worker_says() -> None:
    """Each body writes the protocol's version and its members, and leaves out what it lacks.

    Scenario: a `take` that waits for no job, a `beat`, and a `settle` with a result and with a
    failure are written with what is not given left out.

    Expected behavior:
    - the `take` holds no `wait_seconds`, and every body holds the protocol `1`;
    - the failure holds `type`, `message` and `retryable` alone.
    """
    take = Take(protocol=1, name="refunds-1", build="4fc4313", kinds=["shop.refund@1"], max_jobs=1)
    beat = Beat(protocol=1, key=KEY, attempt=1)
    result = SettleResult(protocol=1, key=KEY, attempt=1, result={"refund": "R-9"})
    crashed = Failure(type="attempt.crashed", message="the code ended", retryable=True)
    failure = SettleFailure(protocol=1, key=KEY, attempt=1, failure=crashed)

    assert json.loads(take.model_dump_json(exclude_none=True)) == {
        "protocol": 1,
        "name": "refunds-1",
        "build": "4fc4313",
        "kinds": ["shop.refund@1"],
        "max_jobs": 1,
    }
    assert json.loads(beat.model_dump_json()) == {"protocol": 1, "key": KEY, "attempt": 1}
    assert json.loads(result.model_dump_json())["result"] == {"refund": "R-9"}
    assert json.loads(failure.model_dump_json(exclude_none=True))["failure"] == {
        "type": "attempt.crashed",
        "message": "the code ended",
        "retryable": True,
    }


def test_the_answers_are_read_and_read_past_a_member_more() -> None:
    """An answer is read with a member that the models do not know, and a body is not.

    Scenario: what `beat` and `settle` answer are read with a member more, and a `beat` is read
    with one.

    Expected behavior:
    - the answers' verdicts are `stop` and `violated`, with the violation's position;
    - the `beat` is refused, at the member more.
    """
    beaten = BeatReply.model_validate_json('{"verdict":"stop","note":1}')
    settled = SettleReply.model_validate_json(
        '{"verdict":"violated","violation":{"at":"/refund","expected":"text","found":"number"},'
        '"note":1}'
    )

    assert beaten.verdict is BeatVerdict.stop
    assert settled.verdict is SettleVerdict.violated
    assert settled.violation is not None
    assert settled.violation.at == "/refund"
    with pytest.raises(ValidationError) as refused:
        Beat.model_validate_json(f'{{"protocol":1,"key":{json.dumps(KEY)},"attempt":1,"note":1}}')
    assert [error["loc"] for error in refused.value.errors()] == [("note",)]
