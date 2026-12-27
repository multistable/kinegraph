# SPDX-License-Identifier: Apache-2.0
"""The tests of what crosses of an attempt given a secret: its value withheld (worker §2).

Each runs the activity in Temporal's test environment, through `tests/aids/temporal.py`, and none
starts a server.
"""

from pathlib import Path

import pytest
from jobs import NAMED, job
from shop import INVENTED, Busy, Keyed, Slip
from temporal import activity, argument, attempted, value
from temporalio.common import RawValue
from temporalio.exceptions import FailureError

from kinegraph import Example, Job, effect

# The examples of the kinds that take the desk's key.
KEYED = [Example(Keyed(order_id="o1", key=INVENTED), Slip(slip_id="o1"))]


@effect("shop.echo@1", examples=KEYED)
async def echoes(_job: Job, config: Keyed) -> Slip:
    """Give the desk's key back."""
    return Slip(slip_id=config.key)


@effect("shop.refuse@1", examples=KEYED, failures=[Busy])
async def refuses(_job: Job, config: Keyed) -> Slip:
    """Fail as busy, saying the desk's key."""
    message = f"the desk {config.key} is busy"
    raise Busy(message, retryable=True)


def keyed(tmp_path: Path, kind: str) -> RawValue:
    """Returns the argument of a job of a kind whose configuration's key is the desk's secret.

    The secret's file stands under the folder given, and holds the invented key.
    """
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "desk").write_text(INVENTED, encoding="utf-8")
    return argument(
        job("k1", kind, config={"order_id": "o1", "key": None}, reads=[("desk", "/key")])
    )


def test_a_secret_s_value_is_withheld_from_the_result_that_crosses(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """A secret's value that an attempt was given crosses in its result withheld (worker §2).

    Scenario: the desk's key is read from the folder of secrets into a job of a kind that gives
    it back as its result.

    Expected behavior:
    - the result holds `[withheld]` where the key stood.
    """
    made = activity(monkeypatch, "shop.echo@1")

    given = attempted(made, [echoes], keyed(tmp_path, "shop.echo@1"), secrets=tmp_path)

    assert value(given) == {"slip_id": "[withheld]"}


def test_a_secret_s_value_is_withheld_from_the_failure_that_crosses(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """A secret's value that an attempt was given crosses in its failure withheld (worker §2).

    Scenario: the desk's key is read from the folder of secrets into a job of a kind that says it
    in the message of its failure.

    Expected behavior:
    - the failure's message holds `[withheld]` where the key stood, and the key nowhere;
    - the failure's text, which Temporal's library writes in its log, is the attempt's run, node
      and tag's SHA-256 alone.
    """
    made = activity(monkeypatch, "shop.refuse@1")

    with pytest.raises(FailureError) as failed:
        attempted(made, [refuses], keyed(tmp_path, "shop.refuse@1"), secrets=tmp_path)

    assert failed.value.failure is not None
    assert failed.value.failure.message == "the desk [withheld] is busy"
    assert INVENTED not in str(failed.value.failure)
    assert str(failed.value) == NAMED
