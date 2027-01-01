# SPDX-License-Identifier: Apache-2.0
"""The tests of what the program of a mounted process emits, and where it goes (temporal §6).

Each runs the program of `packing.py` over a history that the test writes, with no server, as
`histories.py` says, and reads each signal that the program sends.
"""

from typing import TYPE_CHECKING

import pytest
from histories import ENDS, KEY, SAYS, History, Work, asked, emission, ended, said
from packing import (
    VALUES,
    at_once,
    packs,
    persists,
    places,
    repeats,
    spoils,
    tells,
    twice,
    writes,
)
from shop import same
from temporalio.contrib.pydantic import pydantic_data_converter
from temporalio.converter import (
    CompositePayloadConverter,
    DataConverter,
    JSONPlainPayloadConverter,
)

if TYPE_CHECKING:
    from pydantic import JsonValue


def test_an_emission_goes_to_the_run_s_program_with_its_id_and_then_the_end_does() -> None:
    """A program says each emission, and then that it ended, to the program of its run.

    Scenario: the work emits a model on `packed`, one field of which has another name in JSON, and
    returns. Temporal says that it has each of the two signals, and the program ends. Its start
    names another program as its parent.

    Expected behavior:
    - the first signal is `kinegraph.emission`, and carries the job's key, the emission's id, the
      port and the payload, as the model writes it in JSON, and nothing more;
    - the id is the list of the job's key, as a list, and 1;
    - the second is `kinegraph.ended`, and carries the job's key alone;
    - each goes to the program whose id is the argument's space, `/` and its run, and not to the
      parent.
    """
    history = History(asked(packs)).says(2).task(ENDS)

    job: JsonValue = {
        "job": '["r1",["restock",[]]]',
        "id": '[["r1",["restock",[]]],1]',
        "port": "packed",
        "payload": {"boxCount": 3},
    }
    assert said(history) == [
        ("kinegraph.emission", "shop/r1", job),
        ("kinegraph.ended", "shop/r1", {"job": '["r1",["restock",[]]]'}),
    ]


def test_the_work_is_handed_the_job_and_its_configuration_read_by_its_model() -> None:
    """The work is handed the job's key, its trace, and the configuration as the author's model.

    Scenario: the work emits the key and the trace of its job, the order of its configuration, and
    the year of the configuration's instant, which a strict model takes as JSON alone.

    Expected behavior:
    - the key and the trace are the argument's;
    - the order is the configuration's, and the instant is read as one.
    """
    history = History(asked(tells)).says(2).task(ENDS)

    handed: JsonValue = {
        "key": KEY,
        "trace": f"00-{'1' * 32}-{'2' * 16}-01",
        "order": {"order_id": "o1", "year": 2027},
    }
    assert said(history) == [emission(1, handed), ended()]


def test_the_work_is_handed_the_space_the_run_and_the_node_that_it_is_for() -> None:
    """The work is handed the space, the run and the node of the program's argument.

    Scenario: the argument names the space `shop`, the run `r1` and the node `restock`, and the work
    emits the three of its job.

    Expected behavior:
    - each is the argument's, under its own name.
    """
    history = History(asked(places)).says(2).task(ENDS)

    handed: JsonValue = {"space": "shop", "run": "r1", "node": "restock"}
    assert said(history) == [emission(1, handed), ended()]


def test_a_model_crosses_as_it_is_written_in_json() -> None:
    """A model that is emitted crosses as it writes itself in JSON, and not as Python holds it.

    Scenario: the work emits a model that holds an instant, which Python holds as an object of its
    own and the model writes in JSON as a text.

    Expected behavior:
    - the payload holds the instant as the text of its date and its time.
    """
    history = History(asked(repeats)).says(2).task(ENDS)

    written: JsonValue = {"order_id": "o1", "due": "2027-01-01T10:00:00Z", "work": "repeats"}
    assert said(history) == [emission(1, written), ended()]


@pytest.mark.parametrize("work", [twice, at_once])
def test_an_emission_waits_for_temporal_s_answer_to_the_one_before(work: Work) -> None:
    """A second emission is not sent before Temporal has answered the first.

    Scenario: the work emits two things, one after the other or both at once. In one history
    Temporal has not answered the first; in another it has answered each signal.

    Expected behavior:
    - of the first history, the program sends the first emission alone;
    - of the second, it sends the two in their order, each with its number in its id, and then the
      end.
    """
    unanswered = History(asked(work)).task(SAYS)
    answered = History(asked(work)).says(3).task(ENDS)

    assert said(unanswered) == [emission(1, 1)]
    assert said(answered) == [emission(1, 1), emission(2, 2), ended()]


def test_a_program_carried_on_from_its_history_says_the_same_again() -> None:
    """A program that is carried on from its history sends the same signals, with the same ids.

    Scenario: the work emits two things. The program is run over the whole of its history, and over
    the history as it stands after its first task, and after its second.

    Expected behavior:
    - over the whole, the program sends the two emissions and its end;
    - over each of the other two it sends the first of those, one for each task.
    """
    whole = said(History(asked(twice)).says(3).task(ENDS))

    over = [said(History(asked(twice)).says(times).task(SAYS)) for times in range(2)]
    assert [name for name, _, _ in whole] == [*["kinegraph.emission"] * 2, "kinegraph.ended"]
    assert over == [whole[:1], whole[:2]]


def test_a_value_crosses_as_json_and_reads_as_it_was_emitted() -> None:
    """A payload crosses as one JSON text that reads as the value emitted (temporal §10).

    Scenario: the work emits a value of a whole number with a fraction, a large, a small and a long
    number, and texts of more than ASCII, each of which the canonical form of JSON writes otherwise
    than Python does.

    Expected behavior:
    - the payload that crosses is the value emitted, each number of its type and each text whole.
    """
    [(_, _, carried), _] = said(History(asked(writes)).says(2).task(ENDS))

    assert isinstance(carried, dict)
    assert same(carried["payload"], VALUES)


def test_a_key_of_any_characters_stands_in_the_id_as_the_machine_wrote_it() -> None:
    """An emission's id holds the job's key as the text that the machine wrote of it.

    Scenario: the run's id holds a quotation mark and a letter that is not ASCII's, and the
    argument's key is the canonical form of its parts.

    Expected behavior:
    - the emission's job is the key, and its id is that text inside a list, with the number 1;
    - the signal goes to the program of that run.
    """
    key = '["r\\"é",["restock",[]]]'
    history = History(asked(twice, key=key, run='r"é')).task(SAYS)

    carried: JsonValue = {"job": key, "id": f"[{key},1]", "port": "packed", "payload": 1}
    assert said(history) == [("kinegraph.emission", 'shop/r"é', carried)]


def test_what_is_no_json_value_is_refused_where_it_is_emitted_and_takes_no_number() -> None:
    """A payload that JSON does not write is refused in the work, and its number is the next one's.

    Scenario: the work emits a number that is not finite, then a text that UTF-8 does not write,
    and then the names of the errors that the two met.

    Expected behavior:
    - neither of the two is sent, and each raises in the work, as the model library raises it;
    - the third is the emission of number 1.
    """
    history = History(asked(spoils)).says(2).task(ENDS)

    refused: JsonValue = ["ValidationError", "PydanticSerializationError"]
    assert said(history) == [emission(1, refused), ended()]


def test_an_emission_that_temporal_refuses_raises_in_the_work() -> None:
    """Where Temporal refuses an emission, the work hears it, and the next has the next number.

    Scenario: Temporal finds no program of the run to take the first emission. The work hears the
    error of Temporal's library, and emits what it says.

    Expected behavior:
    - the second emission holds what Temporal's library says of the refusal, and has the number 2.
    """
    history = History(asked(persists)).task(SAYS).refused().says(2).task(ENDS)

    why = "Unable to signal external workflow because it was not found"
    assert said(history) == [emission(1, 1), emission(2, why), ended()]


class Shouted(JSONPlainPayloadConverter):
    """A converter that writes JSON under a name of its own, and reads no plain JSON."""

    @property
    def encoding(self) -> str:
        """The name under which it writes."""
        return "json/shouted"


class Shouting(CompositePayloadConverter):
    """A worker's converter of values that knows plain JSON not at all."""

    def __init__(self) -> None:
        """Holds the one converter."""
        super().__init__(Shouted())


@pytest.mark.parametrize(
    "converter",
    [
        pytest.param(pydantic_data_converter, id="of-pydantic-s"),
        pytest.param(DataConverter(payload_converter_class=Shouting), id="of-no-plain-json"),
    ],
)
def test_the_values_cross_as_plain_json_whatever_payload_converter_the_worker_has(
    converter: DataConverter,
) -> None:
    """The argument is read, and each signal written, as plain JSON under any payload converter.

    Scenario: the program's worker has the payload converter of Temporal's library for pydantic, or
    one of its own that neither writes nor reads plain JSON, and it has no payload codec.

    Expected behavior:
    - the program reads its argument, and sends its emission and its end, each in plain JSON, as
      it does under Temporal's own converter.
    """
    history = History(asked(packs)).says(2).task(ENDS)

    assert said(history, converter) == [emission(1, {"boxCount": 3}), ended()]
