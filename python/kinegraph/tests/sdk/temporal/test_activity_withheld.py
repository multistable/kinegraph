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
    """Fail as busy, saying the desk's key, with a wait of five seconds."""
    message = f"the desk {config.key} is busy"
    raise Busy(message, retryable=True, retry_after_seconds=5)


def keyed(tmp_path: Path, kind: str, secret: str = INVENTED) -> RawValue:
    """Returns the argument of a job of a kind whose configuration's key is the desk's secret.

    The secret's file stands under the folder given, and holds the secret given.
    """
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "desk").write_text(secret, encoding="utf-8")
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


@pytest.mark.parametrize(
    ("secret", "retryable"),
    [
        pytest.param("etryable", False, id="a-needed-key"),
        pytest.param("_after_s", True, id="a-key-left-out"),
    ],
)
def test_a_failure_whose_key_a_withheld_secret_changed_crosses_as_one_not_read(
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    caplog: pytest.LogCaptureFixture,
    secret: str,
    *,
    retryable: bool,
) -> None:
    """A failure in which a withheld secret's value changed a key crosses as one not read.

    Scenario: the desk's key is read from the folder of secrets into a job of a kind that says it
    in the message of its failure, which is retryable and waits; the key is `etryable`, which
    stands inside `retryable`, a key that a failure needs, or `_after_s`, inside
    `retry_after_seconds`, a key that a failure may leave out.

    Expected behavior:
    - the activity fails with an application failure whose type is empty, which the runner reads
      as `failure.violated`, with no detail and no delay;
    - it is to be tried again where the failure's `retryable` stands whole and says `true`, and
      not where that key is changed;
    - its message, and its text in Temporal's log, are the attempt's run, node and tag's SHA-256
      alone, and it chains no error;
    - nothing of the failure's message reaches it or a line of the log.
    """
    made = activity(monkeypatch, "shop.refuse@1")

    with pytest.raises(FailureError) as failed:
        attempted(made, [refuses], keyed(tmp_path, "shop.refuse@1", secret), secrets=tmp_path)

    proto = failed.value.failure
    assert proto is not None
    info = proto.application_failure_info
    assert (info.type, info.non_retryable) == ("", not retryable)
    assert (info.HasField("details"), info.HasField("next_retry_delay")) == (False, False)
    assert (proto.message, str(failed.value)) == (NAMED, NAMED)
    assert (failed.value.__cause__, failed.value.__context__) == (None, None)
    assert "is busy" not in f"{proto}{caplog.text}"
