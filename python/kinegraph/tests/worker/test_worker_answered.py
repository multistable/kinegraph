# SPDX-License-Identifier: Apache-2.0
"""How a worker reads what the server answers its calls at the edge of their form.

An attempt numbered at the most of its number, and one past it. How a worker takes jobs, beats for
them and settles them is in `test_worker_served.py`; how it reads a job of another form in
`test_worker.py`. Each worker here ends where the test server refuses a `take` for good, or where
it cannot read a reply.
"""

import pytest
from desk import ACCEPTED, Desk, unjudged
from jobs import ENDING, by_call, calls, job, jobs, take
from shop import ORDER

from kinegraph import NotServed, Worker

# The most of an attempt's number.
MOST = 4294967295


@pytest.fixture(autouse=True)
def started(monkeypatch: pytest.MonkeyPatch) -> None:
    """Starts each worker's program with no argument."""
    monkeypatch.setattr("sys.argv", ["worker"])


def test_a_job_numbered_at_the_most_is_done_and_one_past_it_ends_the_worker(desk: Desk) -> None:
    """A job numbered at the most of an attempt's number is done, and one past it is not read.

    Scenario: a worker that carries `shop.order@1` is handed the job `k1` at the attempt
    4294967295, whose settlement is answered `accepted`, and the next `take` is refused for good;
    then another worker is handed it at the attempt 4294967296, which the schema of `take`'s reply
    refuses, so the test server serves that reply unjudged.

    Expected behavior:
    - the first settles the attempt at 4294967295 with what the handler gave, and takes again;
    - the second ends with `NotServed`, as a reply that is not read, whose status is 200, and
      settles nothing.
    """
    desk.replies += by_call(take=[jobs({**job("k1"), "attempt": MOST}), ENDING], settle=[ACCEPTED])

    with pytest.raises(NotServed) as ended:
        Worker([ORDER], server=desk.address, space="shop").run()

    assert ended.value.reason == "malformed"
    result = {"protocol": 1, "key": "k1", "attempt": MOST, "result": {"slip_id": "k1o1"}}
    assert calls(desk) == [take(), ("settle", result), take()]

    desk.asked.clear()
    desk.replies += by_call(take=[unjudged(jobs({**job("k1"), "attempt": MOST + 1}))])

    with pytest.raises(NotServed) as ended:
        Worker([ORDER], server=desk.address, space="shop").run()

    assert (ended.value.code, ended.value.reason) == ("generic", "reply_unread")
    assert ended.value.details == {"status": 200}
    assert [name for name, _ in calls(desk)] == ["take"]
