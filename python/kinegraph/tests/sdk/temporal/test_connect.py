# SPDX-License-Identifier: Apache-2.0
"""The tests of how a worker for the Temporal runner reaches Temporal: its tries and its waits.

Temporal's client is stood in for, so that no test connects to anything, and so is the wait between
two tries, which is recorded and ends at once. Where a try meets its limit, the event loop's clock
is stood in for in place of that wait, so that neither the limit nor the wait takes any time. What a
signal does to a worker that has not reached Temporal, `test_temporal.py` holds.
"""

import asyncio
import logging
import selectors
from collections.abc import Callable, Coroutine
from datetime import timedelta
from pathlib import Path

import pytest
import temporalio.client
from shop import INVENTED
from temporalio.service import TLSConfig

from kinegraph.sdk.temporal import connect
from kinegraph.sdk.temporal.activity import RAW
from kinegraph.sdk.temporal.connect import TRY_LIMIT, Unreached, keyed, reached, tried_again_after
from kinegraph.sdk.temporal.told import Told

# What Temporal's library says where it cannot connect, which holds the address.
LIBRARY = "Failed client connect: Server connection error: t.example:7233 is not there"


class Waited:
    """The connect module's `asyncio`, which records each wait between two tries and ends it.

    Each other name is `asyncio`'s own. What `between` does is done at each wait.
    """

    def __init__(self, between: Callable[[int], None]) -> None:
        """Makes the module, with no wait recorded."""
        self.waits: list[float] = []
        self._between = between

    def __getattr__(self, name: str) -> object:
        """Returns `asyncio`'s own name."""
        return getattr(asyncio, name)

    async def sleep(self, wait: float) -> None:
        """Records a wait, and does what is done between two tries."""
        self.waits.append(wait)
        self._between(len(self.waits))


class Tried:
    """Temporal's own way to connect, stood in for: it fails as many times as is said, and records.

    `handed` holds what each try handed Temporal's library, and `waited` each wait between two.
    """

    def __init__(
        self,
        monkeypatch: pytest.MonkeyPatch,
        fails: int,
        between: Callable[[int], None] = lambda _waits: None,
        raised: Exception | None = None,
    ) -> None:
        """Stands in for the client's `connect` and for the wait between two tries."""
        self.handed: list[tuple[str, dict[str, object]]] = []
        self.client = object()
        self.waited = Waited(between)
        error = raised or RuntimeError(LIBRARY)

        async def connected(address: str, **given: object) -> object:
            self.handed.append((address, given))
            if len(self.handed) <= fails:
                raise error
            return self.client

        monkeypatch.setattr(temporalio.client.Client, "connect", connected)
        monkeypatch.setattr(connect, "asyncio", self.waited)

    def reached(self, *, ca: Path | None = None, key: Path | None = None) -> object:
        """Returns what a worker that is never stopped reaches, told the files given."""
        return asyncio.run(until(asyncio.Event(), ca=ca, key=key))


async def until(
    stopped: asyncio.Event, *, ca: Path | None = None, key: Path | None = None
) -> object:
    """Returns what a worker that is stopped once `stopped` is set reaches, told the files given."""
    tls = ca is not None or key is not None
    told = Told("t.example:7233", "prod", tls=tls, ca=ca, api_key_file=key, queues=("shop",))
    stopping = asyncio.create_task(stopped.wait())
    try:
        return await reached(told, stopping)
    finally:
        stopping.cancel()


class Still(selectors.DefaultSelector):
    """What an event loop waits with, and its clock, which stands still while the loop has work.

    Where the loop has none, the clock moves at once to the end of the loop's next wait, so that no
    wait takes any time. Where the loop has no wait that ends either, it waits for good.
    """

    def __init__(self) -> None:
        """Makes the clock, which stands at 0 seconds."""
        super().__init__()
        self.now = 0.0

    def select(self, timeout: float | None = None) -> list[tuple[selectors.SelectorKey, int]]:
        """Moves the clock by the time that the loop would wait, and waits for none of it."""
        if timeout is None:
            return super().select()
        self.now += timeout
        return super().select(0)

    def ran(
        self, monkeypatch: pytest.MonkeyPatch, work: Coroutine[object, object, object]
    ) -> object:
        """Returns what the work gives, done in an event loop of this clock."""

        def made() -> asyncio.AbstractEventLoop:
            loop = asyncio.SelectorEventLoop(self)
            monkeypatch.setattr(loop, "time", lambda: self.now)
            return loop

        with asyncio.Runner(loop_factory=made) as runner:
            return runner.run(work)


def test_each_wait_between_tries_doubles_from_one_second_up_to_a_minute() -> None:
    """Each wait between two tries doubles, and stops at a minute.

    Scenario: the wait after each wait of 1, 2, 4, 8, 16, 32 and 60 seconds.

    Expected behavior:
    - 2, 4, 8, 16, 32, 60 and 60 seconds.
    """
    waits = [tried_again_after(wait) for wait in (1, 2, 4, 8, 16, 32, 60)]

    assert waits == [2, 4, 8, 16, 32, 60, 60]


def test_the_tries_wait_one_second_doubling(monkeypatch: pytest.MonkeyPatch) -> None:
    """The worker waits 1 second after the first try that fails, and twice as long after each next.

    Scenario: Temporal's library cannot connect eight times, and then connects.

    Expected behavior:
    - the eight waits are 1, 2, 4, 8, 16, 32, 60 and 60 seconds;
    - each try hands the library the address, the Temporal namespace, no key, no TLS, the limit of
      a try and the converter that hands every value raw;
    - the worker is given the client of the ninth.
    """
    tried = Tried(monkeypatch, fails=8)

    client = tried.reached()

    assert tried.waited.waits == [1, 2, 4, 8, 16, 32, 60, 60]
    given = {
        "namespace": "prod",
        "api_key": None,
        "tls": False,
        "connect_timeout": TRY_LIMIT,
        "data_converter": RAW,
    }
    assert tried.handed == [("t.example:7233", given)] * 9
    assert timedelta(seconds=10) == TRY_LIMIT
    assert client is tried.client


def test_a_try_that_does_not_reach_temporal_is_said_in_fixed_words(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A try that has not reached Temporal is said at warning, in fixed words (security §4).

    Scenario: Temporal's library cannot connect twice, saying the address, and then connects.

    Expected behavior:
    - the worker says each at warning, with when it tries again, and nothing of the address or of
      the library's text;
    - it says nothing of the third.
    """
    tried = Tried(monkeypatch, fails=2)

    tried.reached()

    said = "Temporal is not reached: no connection was made; it is tried again in"
    assert [(each.levelno, each.getMessage(), each.exc_info) for each in caplog.records] == [
        (logging.WARNING, f"{said} 1 s", None),
        (logging.WARNING, f"{said} 2 s", None),
    ]


def test_each_try_reads_the_files_again(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, caplog: pytest.LogCaptureFixture
) -> None:
    """Each try reads the two files again, and hands over what it read then (worker §5).

    Scenario: the first try hands over the certificates and the key, and fails; the files are
    changed before the second, which fails; the file of certificates is gone at the third, and the
    file of the API key at the fourth, where the other is back; the key's file holds a line ending
    alone at the fifth, and a byte-order mark at the sixth; at the seventh both are whole.

    Expected behavior:
    - Temporal's library is asked three times: with what the files held first, with what they held
      once changed, and with what they hold last;
    - each try between says which file it could not use, and why, and nothing is connected.
    """
    ca, key = tmp_path / "ca.pem", tmp_path / "key"
    ca.write_bytes(b"first")
    key.write_bytes(b"first-key\n")

    def both_change() -> None:
        ca.write_bytes(b"second")
        key.write_bytes(b"second-key\n")

    def key_goes() -> None:
        ca.write_bytes(b"last")
        key.unlink()

    changes = [
        both_change,
        ca.unlink,
        key_goes,
        lambda: key.write_bytes(b"\n"),
        lambda: key.write_bytes(b"\xef\xbb\xbfkey"),
        lambda: key.write_text(INVENTED, encoding="utf-8"),
    ]

    def changed(waits: int) -> None:
        changes[waits - 1]()

    tried = Tried(monkeypatch, fails=2, between=changed)

    client = tried.reached(ca=ca, key=key)

    assert client is tried.client
    assert [(given["tls"], given["api_key"]) for _, given in tried.handed] == [
        (TLSConfig(server_root_ca_cert=b"first"), "first-key"),
        (TLSConfig(server_root_ca_cert=b"second"), "second-key"),
        (TLSConfig(server_root_ca_cert=b"last"), INVENTED),
    ]
    assert [each.getMessage().split("; ")[0] for each in caplog.records] == [
        "Temporal is not reached: no connection was made",
        "Temporal is not reached: no connection was made",
        "Temporal is not reached: the CA's file cannot be read",
        "Temporal is not reached: the API key's file cannot be read",
        "Temporal is not reached: the API key's file holds no text",
        "Temporal is not reached: the API key is no text that a request's header may hold",
    ]


def test_tls_with_a_key_and_no_file_of_certificates_is_the_system_s(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """With TLS on and no file of certificates, Temporal is verified by this machine's own.

    Scenario: the file of the API key alone is told, with TLS on, and the first try connects.

    Expected behavior:
    - the library is handed TLS with nothing in place of the system's certificates, and the key.
    """
    key = tmp_path / "key"
    key.write_text(f"{INVENTED}\n", encoding="utf-8")
    tried = Tried(monkeypatch, fails=0)

    tried.reached(key=key)

    [(_, given)] = tried.handed
    assert (given["tls"], given["api_key"]) == (True, INVENTED)


def test_a_stop_cancels_the_try_in_hand(monkeypatch: pytest.MonkeyPatch) -> None:
    """A stop cancels the try in hand, and waits for it to end.

    Scenario: Temporal's library does not answer the first try, and the worker is stopped once the
    try has begun.

    Expected behavior:
    - no client is reached;
    - the try has ended cancelled when that is said.
    """
    ended: list[str] = []

    async def stopped() -> tuple[object, list[str]]:
        begun = asyncio.Event()

        async def connected(_address: str, **_given: object) -> object:
            begun.set()
            try:
                return await asyncio.Event().wait()
            except asyncio.CancelledError:
                ended.append("cancelled")
                raise

        monkeypatch.setattr(temporalio.client.Client, "connect", connected)
        told = Told(
            "t.example:7233", "prod", tls=False, ca=None, api_key_file=None, queues=("shop",)
        )
        client = await reached(told, asyncio.create_task(begun.wait()))
        return client, list(ended)

    assert asyncio.run(stopped()) == (None, ["cancelled"])


def test_a_try_that_is_not_answered_is_given_up_at_the_limit(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A try that Temporal's library does not answer is given up at the limit of a try.

    Scenario: Temporal's library does not answer the first try, and connects at the second. The
    event loop's clock stands still, and moves to the next wait's end wherever nothing else is to
    be done.

    Expected behavior:
    - the connecting of the first try ends cancelled 10 seconds after its start, and not sooner or
      later;
    - the second try starts a second after that, and the worker is given its client;
    - the worker says at warning, in the fixed words of a connection that was not made, that it
      tries again in 1 second, and says nothing of the second try.
    """
    still = Still()
    client = object()
    happened: list[tuple[str, float]] = []

    async def connected(_address: str, **_given: object) -> object:
        happened.append(("tried", still.now))
        if len(happened) > 1:
            return client
        try:
            return await asyncio.Event().wait()
        except asyncio.CancelledError:
            happened.append(("cancelled", still.now))
            raise

    monkeypatch.setattr(temporalio.client.Client, "connect", connected)

    met = still.ran(monkeypatch, until(asyncio.Event()))

    assert happened == [("tried", 0), ("cancelled", 10), ("tried", 11)]
    assert met is client
    assert [(each.levelno, each.getMessage(), each.exc_info) for each in caplog.records] == [
        (
            logging.WARNING,
            "Temporal is not reached: no connection was made; it is tried again in 1 s",
            None,
        )
    ]


def test_a_stop_as_a_try_is_given_up_ends_it_as_a_stop(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A stop that comes while a try is being given up ends it as a stop, not as one to try again.

    Scenario: Temporal's library does not answer the first try, and connects at any other; the
    connecting of the first takes a second to end once it is cancelled at the limit, and the worker
    is stopped within that second. The event loop's clock stands still, and moves to the next
    wait's end wherever nothing else is to be done.

    Expected behavior:
    - no client is reached, after one try, whose connecting is cancelled again before its second is
      over;
    - the worker says nothing of the try.
    """
    stopped = asyncio.Event()
    happened: list[str] = []

    async def connected(_address: str, **_given: object) -> object:
        happened.append("tried")
        if len(happened) > 1:
            return object()
        try:
            return await asyncio.Event().wait()
        except asyncio.CancelledError:
            happened.append("cancelled")
            stopped.set()
            await asyncio.sleep(1)
            happened.append("ended by itself")
            raise

    monkeypatch.setattr(temporalio.client.Client, "connect", connected)

    met = Still().ran(monkeypatch, until(stopped))

    assert (met, happened) == (None, ["tried", "cancelled"])
    assert caplog.records == []


def test_an_error_that_is_no_failure_to_connect_is_raised(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """An error that Temporal's library raises of what it is handed is raised, and not tried again.

    Scenario: Temporal's library raises `ValueError`, as it does of an address of which it can
    write no URL.

    Expected behavior:
    - the error is raised as it came, after one try and no wait.
    """
    tried = Tried(monkeypatch, fails=1, raised=ValueError("invalid target URL"))

    with pytest.raises(ValueError, match="invalid target URL"):
        tried.reached()

    assert (len(tried.handed), tried.waited.waits) == (1, [])


@pytest.mark.parametrize("held", [b"", b"\n", b"\r\n\n"])
def test_a_key_s_file_that_holds_no_text_hands_no_key_over(held: bytes) -> None:
    r"""An API key's file that holds nothing but the line endings at its end holds no key.

    Scenario: the key is read from a file of no byte, of `\n`, and of `\r\n\n`; and from each
    with `key` before what it holds.

    Expected behavior:
    - the file holds no text;
    - with `key` before it, the key is `key`.
    """
    assert keyed(held) is Unreached.NO_TEXT
    assert keyed(b"key" + held) == "key"


@pytest.mark.parametrize(
    "held", [b"\xef\xbb\xbfkey\n", b"key\nmore\n", b"key\x7f", b"key\x1f", b"cl\xc3\xa9"]
)
def test_a_key_that_no_header_may_hold_is_refused(held: bytes) -> None:
    """An API key that holds a byte that no request's header may hold is not handed over.

    Scenario: the key is read from a file that opens with UTF-8's byte-order mark, from one whose
    key holds a second line, from two whose key holds the byte 127 and the byte 31, and from one
    whose key holds a letter that is not ASCII's.

    Expected behavior:
    - each is a key that no header may hold.
    """
    assert keyed(held) is Unreached.NO_HEADER


def test_a_key_that_holds_a_space_and_a_tab_is_handed_over_as_it_is() -> None:
    r"""An API key that holds a space and a tab, which a header may hold, is handed over as it is.

    Scenario: the key is read from a file of ` a b\tc~ \r\n`.

    Expected behavior:
    - the key is ` a b\tc~ `: nothing but the line ending is taken off.
    """
    assert keyed(b" a b\tc~ \r\n") == " a b\tc~ "


def test_a_file_that_cannot_be_read_is_said_without_its_path_or_the_system_s_words(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, caplog: pytest.LogCaptureFixture
) -> None:
    """A file that cannot be read is said by whose it is alone (security §4).

    Scenario: the file of certificates is told in a folder that is not there, so that the system's
    words are "No such file or directory", and stands there once the worker has waited.

    Expected behavior:
    - the worker says that the CA's file cannot be read and when it tries again, and nothing more.
    """
    ca = tmp_path / "gone" / "ca.pem"

    def made(_waits: int) -> None:
        ca.parent.mkdir()
        ca.write_bytes(b"held")

    Tried(monkeypatch, fails=0, between=made).reached(ca=ca)

    assert [each.getMessage() for each in caplog.records] == [
        "Temporal is not reached: the CA's file cannot be read; it is tried again in 1 s"
    ]
