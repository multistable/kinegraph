# SPDX-License-Identifier: Apache-2.0
"""What the name of Temporal's address has a worker say of a try that has not reached Temporal.

Temporal's client, the wait between two tries and the system's resolver are stood in for (`Tried`
and `finds` of `tests/aids/temporal.py`), so that no test connects to anything or asks for a name.
"""

import asyncio
import logging
import socket
import threading

import pytest
from temporal import Clock, Clocked, Tried, finds, until

# How long a stood-in resolver that is slow takes to answer, in seconds, at most: less than the time
# that a test is given.
RESOLVER = 2.0


def test_a_name_that_is_not_found_is_said_as_the_cause(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A try whose address holds a name that is not found is said so, in fixed words (security §4).

    Scenario: the resolver finds no name, and Temporal's library cannot connect, saying the address,
    and then connects.

    Expected behavior:
    - the worker says at warning that the name is not found, with when it tries again, and nothing
      of the address, of the resolver's text or of the library's;
    - it is given the client of the second try, where the library connects, whatever the resolver
      answers.
    """

    def not_found(_host: str, _port: None) -> list[str]:
        raise socket.gaierror(socket.EAI_NONAME, "t.example is not known")

    monkeypatch.setattr(socket, "getaddrinfo", not_found)
    tried = Tried(monkeypatch, fails=1)

    client = tried.reached()

    assert [(each.levelno, each.getMessage(), each.exc_info) for each in caplog.records] == [
        (
            logging.WARNING,
            "Temporal is not reached: its name is not found; it is tried again in 1 s",
            None,
        )
    ]
    assert client is tried.client


@pytest.mark.parametrize(
    ("address", "asked"),
    [("t.example:7233", ["t.example"]), ("127.0.0.1:7233", []), ("[::1]:7233", [])],
)
def test_a_connection_that_is_not_made_to_an_address_that_is_found_keeps_its_words(
    monkeypatch: pytest.MonkeyPatch,
    caplog: pytest.LogCaptureFixture,
    address: str,
    asked: list[str],
) -> None:
    """A try that fails for another cause than its name says that no connection was made.

    Scenario: Temporal's library cannot connect, and then connects, at a name that the resolver
    finds, and at an address of IPv4 and one of IPv6.

    Expected behavior:
    - the worker says that no connection was made, and when it tries again;
    - the first try asks the resolver for the name alone, without the port, and nothing is asked of
      the resolver for an address that holds no name.
    """
    looked_up = finds(monkeypatch)
    Tried(monkeypatch, fails=1)

    asyncio.run(until(asyncio.Event(), address=address))

    assert [each.getMessage() for each in caplog.records] == [
        "Temporal is not reached: no connection was made; it is tried again in 1 s"
    ]
    assert looked_up[:1] == asked


def test_a_stop_waits_for_no_answer_of_the_resolver(monkeypatch: pytest.MonkeyPatch) -> None:
    """A worker that is stopped while its address's name is looked up ends without the answer.

    Scenario: Temporal's library cannot connect, the resolver has not answered, and the worker is
    stopped.

    Expected behavior:
    - no client is reached, and the event loop is closed, before the resolver answers;
    - the thread that asks the resolver is a daemon, which the program does not wait for as it ends.
    """
    answering = threading.Event()
    answered: list[str] = []
    daemons: list[bool] = []

    async def stopped() -> object:
        loop, asked = asyncio.get_running_loop(), asyncio.Event()

        def slow(host: str, _port: None) -> list[str]:
            daemons.append(threading.current_thread().daemon)
            loop.call_soon_threadsafe(asked.set)
            answering.wait(RESOLVER)
            answered.append(host)
            return ["an address"]

        monkeypatch.setattr(socket, "getaddrinfo", slow)
        return await until(asked)

    Tried(monkeypatch, fails=1)

    try:
        assert (asyncio.run(stopped()), answered, daemons) == (None, [], [True])
    finally:
        answering.set()


def test_an_answer_of_the_resolver_that_comes_after_the_try_s_limit_is_dropped(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A name that is found only once the try has ended changes nothing, and nothing is said of it.

    Scenario: Temporal's library cannot connect, and then connects, and the resolver has answered
    for neither try as its limit passes. Then it answers, while the event loop still runs. The
    loop's time moves to the end of each wait at once.

    Expected behavior:
    - the worker's line of the first try, that no connection was made, is all that is logged: the
      event loop logs no error of its own.
    """
    before = threading.enumerate()
    answering = threading.Event()

    def slow(_host: str, _port: None) -> list[str]:
        answering.wait(RESOLVER)
        return ["an address"]

    async def answered_late() -> None:
        await until(asyncio.Event())
        answering.set()
        for asking in set(threading.enumerate()).difference(before):
            asking.join()
        await asyncio.sleep(0)

    monkeypatch.setattr(socket, "getaddrinfo", slow)
    Tried(monkeypatch, fails=1)

    with asyncio.Runner(loop_factory=lambda: Clocked(Clock())) as runner:
        runner.run(answered_late())

    assert [(each.name, each.getMessage()) for each in caplog.records] == [
        (
            "kinegraph.sdk.temporal.connect",
            "Temporal is not reached: no connection was made; it is tried again in 1 s",
        )
    ]
