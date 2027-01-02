# SPDX-License-Identifier: Apache-2.0
"""What a client of a space gives: its names, beside the exceptions of a refused call."""

from typing import get_args

from kinegraph import client
from kinegraph.client import refusals
from kinegraph.client.refusals import CLASSES


def test_the_client_gives_each_exception_of_a_refusal_beside_runs_and_its_replies() -> None:
    """`kinegraph.client` gives `Refusal`, each class's exception and each reason's, and no other.

    Scenario: the names that `kinegraph.client` gives are read beside the exceptions that
    `kinegraph.client.refusals` holds.

    Expected behavior:
    - `kinegraph.client` gives `Refusal`, the six classes' exceptions and each reason's, under the
      names that they bear, and beside them only the client, `Runs`, and the models of what it
      answers: `Started`, `Record`, and `MessageReply`, with each class that it is a sum of.
    """
    exceptions = {
        exception.__name__
        for of_class in CLASSES
        for exception in (of_class, *of_class.__subclasses__())
    }

    answers = {answer.__name__ for answer in get_args(client.MessageReply)}
    replies = {"Started", "Record", "MessageReply", *answers}

    assert set(client.__all__) == {"Refusal", *exceptions, "Runs", *replies}
    assert all(
        getattr(client, name) is getattr(refusals, name) for name in ["Refusal", *exceptions]
    )
