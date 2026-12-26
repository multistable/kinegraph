# SPDX-License-Identifier: Apache-2.0
"""Withholding, case by case: each value replaced in each text and key of a settlement's body.

How a value is found and put at its position is in `test_secret.py`, and law 17's suite over
generated values and bodies in `test_secret_withheld.py`.
"""

import json
import re

import pytest
from pydantic import JsonValue
from shop import INVENTED

from kinegraph.formats.runs.calls import Failure, SettleFailure, SettleResult
from kinegraph.runs.secret import withheld


def body(part: str, settled: JsonValue, key: str = "k1") -> SettleResult | SettleFailure:
    """Returns a body of `settle` that settles with what is given, as its part."""
    if part == "result":
        return SettleResult(protocol=1, key=key, attempt=1, result=settled)
    failure = Failure.model_validate(settled)
    return SettleFailure(protocol=1, key=key, attempt=1, failure=failure)


def test_withholding_replaces_each_value_in_every_text_and_key_of_a_result() -> None:
    """Withholding replaces each value of four characters or more in each text and key of a result.

    Scenario: a value is in a text, in a key, deep in an array, and twice in one text; a value of
    three characters and one of four are in a text; numbers and booleans are beside them.

    Expected behavior:
    - each value of four characters or more is `[withheld]`, wherever it stands, the one of four
      too;
    - the value of three characters, the numbers and the booleans are as they were.
    """
    result: JsonValue = {
        "said": f"the key {INVENTED} and {INVENTED}",
        INVENTED: [1, True, None, [f"x{INVENTED}y"]],
        "short": "abc and abcd",
        "number": 2.5,
    }

    left = withheld(body("result", result), [INVENTED, "abc", "abcd", "invented-too"])

    assert left == {
        "protocol": 1,
        "key": "k1",
        "attempt": 1,
        "result": {
            "said": "the key [withheld] and [withheld]",
            "[withheld]": [1, True, None, ["x[withheld]y"]],
            "short": "abc and [withheld]",
            "number": 2.5,
        },
    }


def test_withholding_reads_every_text_of_a_failure_and_nothing_else_of_the_body() -> None:
    """Withholding reads the failure's type, message and details, and not the job's key.

    Scenario: a failure holds a value in its type, its message and its details, and the job's
    key holds it too.

    Expected behavior:
    - the failure's texts hold `[withheld]`, though its type no longer passes, as it is not
      judged again;
    - the key and the attempt's number are as they were.
    """
    failure: JsonValue = {
        "type": "shop.invented",
        "message": "no invented thing",
        "details": {"invented": ["invented"]},
        "retryable": False,
    }

    left = withheld(body("failure", failure, "k-invented"), ["invented"])

    assert left == {
        "protocol": 1,
        "key": "k-invented",
        "attempt": 1,
        "failure": {
            "type": "shop.[withheld]",
            "message": "no [withheld] thing",
            "details": {"[withheld]": ["[withheld]"]},
            "retryable": False,
        },
    }


@pytest.mark.parametrize(
    ("text", "values", "left"),
    [
        pytest.param(
            "inv1-invented-secret-long",
            ["inv1-", "-invented-secret-long"],
            "[withheld]",
            id="the-shorter-begins-first",
        ),
        pytest.param(
            "first-invented-AB-second-invented-value-much-longer",
            ["first-invented-AB", "AB-second-invented-value-much-longer"],
            "[withheld]",
            id="the-first-ends-inside-the-second",
        ),
        pytest.param(
            "invented-key-long, invented-key",
            ["invented-key", "invented-key-long"],
            "[withheld], [withheld]",
            id="one-inside-another",
        ),
        pytest.param("x aaaaaa x", ["aaaa"], "x [withheld] x", id="a-value-over-itself"),
        pytest.param("abcdwxyz", ["abcd", "wxyz"], "[withheld][withheld]", id="two-that-touch"),
        pytest.param(
            "x invented-abc x", ["invented-abc", "held]"], "x [withheld] x", id="nothing-read-again"
        ),
    ],
)
def test_values_that_overlap_are_withheld_as_one(text: str, values: list[str], left: str) -> None:
    """Where values overlap in a text, all that they cover is withheld as one (worker §2).

    Scenario: two values overlap, the shorter beginning first, or the first ending inside the
    second; one value is inside another; a value overlaps itself; two values only touch; and a
    value is a part of what is put in.

    Expected behavior:
    - each stretch that overlapping values cover is one `[withheld]`, whatever the order of the
      values given;
    - values that only touch are withheld each, and what is put in is not read again.
    """
    assert withheld(body("result", text), values)["result"] == left
    assert withheld(body("result", text), values[::-1])["result"] == left


def test_withholding_leaves_no_pattern_of_a_value_in_the_regular_expressions_cache() -> None:
    """A value withheld is kept by no module after: the `re` module's cache holds none.

    Scenario: a value of letters alone, which a pattern would hold as it is, is withheld from a
    result.

    Expected behavior:
    - it is withheld, and no cache of the `re` module holds it once withholding is done.
    """
    left = withheld(body("result", "the key inventedletters"), ["inventedletters"])

    caches = [repr(held) for name, held in vars(re).items() if name.startswith("_cache")]
    assert left["result"] == "the key [withheld]"
    assert caches
    assert not [cache for cache in caches if "inventedletters" in cache]


def test_two_keys_withheld_into_one_keep_the_later() -> None:
    """Two keys of one object that are one once withheld keep the later in the object's order.

    Scenario: an object holds two keys, each one of two values, in that order.

    Expected behavior:
    - the object holds one key, `[withheld]`, with the later key's value.
    """
    values = ["first-invented", "second-invented"]
    result: JsonValue = {"first-invented": 1, "second-invented": 2}

    left = withheld(body("result", result), values)

    assert left["result"] == {"[withheld]": 2}


def test_withholding_with_no_value_long_enough_gives_what_the_model_writes() -> None:
    """With no value of four characters or more, what leaves is the body as its model writes it.

    Scenario: the values given are none, and one of three characters.

    Expected behavior:
    - the object given back is the one that the body's model writes, each time.
    """
    given = body("result", {"abc": "abc"})

    assert withheld(given, []) == json.loads(given.written())
    assert withheld(given, ["abc"]) == json.loads(given.written())
