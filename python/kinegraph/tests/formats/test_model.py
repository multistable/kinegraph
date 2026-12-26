# SPDX-License-Identifier: Apache-2.0
"""`Model`, the one writer of the models written from a schema, and `bounds`, their bounds."""

import json
import math
from collections.abc import Callable
from dataclasses import dataclass
from typing import Annotated

import pytest
from pydantic import Field, JsonValue, ValidationError

from kinegraph.formats.model import Model, bounds
from kinegraph.formats.runs.calls import Take
from kinegraph.formats.runs.read import Read


class Sample(Model):
    """A value with three members.

    One may be left out, one holds any JSON value, and one's name in the schema is a word that
    Python keeps for itself.
    """

    wait_seconds: float | None = None
    result: JsonValue
    with_: Annotated[int | None, Field(alias="with")] = None


def test_each_member_is_judged_and_written_by_its_name_in_the_schema() -> None:
    """A member whose name in the schema is not its name in Python is written by the schema's.

    Scenario: a value read with `with`, a word that Python keeps, is written.

    Expected behavior:
    - it is written with `with`, as it was read, and not as `with_`, nor left out.
    """
    sample = Sample.model_validate({"with": 3, "result": 0})

    assert json.loads(sample.written()) == {"with": 3, "result": 0}


@pytest.mark.parametrize(
    ("sample", "written"),
    [
        (Sample(wait_seconds=None, result=None), {"result": None}),
        (
            Sample(wait_seconds=1.5, result={"note": None}),
            {"wait_seconds": 1.5, "result": {"note": None}},
        ),
    ],
)
def test_the_writer_leaves_out_what_holds_nothing_and_writes_a_null_given_as_a_value(
    sample: Sample, written: JsonValue
) -> None:
    """A member that may be left out is left out where it holds nothing, even when it was given.

    Scenario: a value is written with its wait given as None and its result null, and another
    with a wait of 1.5 seconds and a result that holds a null.

    Expected behavior:
    - the first holds its null result alone;
    - the second holds both members, with the null inside the result.
    """
    assert json.loads(sample.written()) == written


def test_a_value_set_after_the_model_was_made_is_written_as_it_is_read() -> None:
    """The writer writes what it judged, so a value set after making takes its schema's form.

    Scenario: a value whose wait is set to the text `1.5` after it was made is written, as a
    number read from an environment variable arrives as text.

    Expected behavior:
    - the wait is written as the number 1.5, and no warning is given.
    """
    sample = Sample(result=0)
    sample.wait_seconds = "1.5"  # pyright: ignore[reportAttributeAccessIssue] -- what is judged

    assert json.loads(sample.written()) == {"wait_seconds": 1.5, "result": 0}


def set_after() -> Sample:
    """Returns a value whose wait is set to infinitely many seconds after it was made."""
    sample = Sample(result=0)
    sample.wait_seconds = math.inf
    return sample


def read_from_text() -> Sample:
    """Returns a value whose result is read from a text that writes `Infinity`."""
    return Sample.model_validate_json('{"result": Infinity}')


@pytest.mark.parametrize(
    ("made", "at"), [(set_after, ("wait_seconds",)), (read_from_text, ("result", "float"))]
)
def test_a_number_that_is_not_finite_is_refused_where_it_is_written(
    made: Callable[[], Sample], at: tuple[str, ...]
) -> None:
    """The writer judges what it writes, as JSON writes no number that is not finite.

    Scenario: a value whose wait was set to infinitely many seconds after it was made, and a value
    whose result was read from a text that writes `Infinity`, are written.

    Expected behavior:
    - each is refused at the number, where pydantic alone would write a null.
    """
    sample = made()

    with pytest.raises(ValidationError) as refused:
        sample.written()

    assert [error["loc"] for error in refused.value.errors()] == [at]


@dataclass(frozen=True)
class Interval:
    """A field's bound in the form of an interval, as pydantic may hold one, a side unset."""

    ge: int | None = None
    le: float | None = None


@pytest.mark.parametrize(
    ("field", "metadata"),
    [
        pytest.param("build", None, id="no-bound"),
        pytest.param("max_jobs", [Interval(ge=1)], id="least-alone"),
        pytest.param("max_jobs", [Interval(ge=1), Interval(le=1.5)], id="most-not-whole"),
    ],
)
def test_a_field_with_no_whole_least_and_most_is_refused_where_its_bounds_are_read(
    field: str, metadata: list[Interval] | None, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A field whose model states no whole least and most fails where its bounds are read.

    Scenario: the bounds of a field of `take`'s body are read where the field has none, where its
    model holds an interval with no most, and where its most is not a whole number.

    Expected behavior:
    - a `TypeError` names the field, and no bound is given back.
    """
    if metadata is not None:
        monkeypatch.setattr(Take.model_fields[field], "metadata", metadata)

    with pytest.raises(TypeError) as refused:
        bounds(Take, field)

    assert str(refused.value) == f"`Take.{field}` states no whole least and most, as `ge` and `le`"


@pytest.mark.parametrize(
    ("model", "field", "expected"),
    [
        pytest.param(Take, "max_jobs", (1, 100), id="take-max-jobs"),
        pytest.param(Take, "wait_seconds", (0, 60), id="take-wait-seconds"),
        pytest.param(Read, "wait_seconds", (0, 60), id="read-wait-seconds"),
    ],
)
def test_the_bounds_of_a_field_are_the_least_and_the_most_that_its_model_states(
    model: type[Model], field: str, expected: tuple[int, int]
) -> None:
    """A field's bounds are read from the `ge` and `le` that its generated model states.

    Scenario: the bounds are read of `take`'s `max_jobs` and `wait_seconds`, and of `read`'s
    `wait_seconds`.

    Expected behavior:
    - each is the least and the most that the field's schema states.
    """
    assert bounds(model, field) == expected
