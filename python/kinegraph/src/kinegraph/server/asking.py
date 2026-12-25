# SPDX-License-Identifier: Apache-2.0
"""How long a refused call waits before it is asked again, and for how long a client asks.

Whether a call is asked again is its caller's to say: `kinegraph.serving` says the worker's, and
`kinegraph.runs` a client's. How long each try waits is said once, here, for both.

Laws:
- a refused call that is asked again waits as the refusal's `Retry-After` says, and where it says
  nothing, from a second, doubling to thirty;
- a client asks a call again only while `ASKING_SECONDS` have not passed since its first try; a
  worker asks with no such bound.
"""

from kinegraph.server.reached import Refused

# The first wait before a refused call is asked again, in seconds, and the longest.
_FIRST_WAIT = 1.0
_LAST_WAIT = 30.0

ASKING_SECONDS = 60.0
"""How long a client asks a refused call again, in seconds from the call's first try.

A client asks again only while a try made after its wait would still start before this has passed,
and then raises what the call last met. A caller that wants less cancels the call, as any `await`
is cancelled, and one that wants more calls again.
"""


def waited(refused: Refused, refusals: int) -> float:
    """Returns how long to wait, in seconds, before a refused call is asked again.

    It is the wait that the refusal's `Retry-After` gives, and where it gives none, the first wait
    doubled for each refusal of the call before this one, to the longest.
    """
    if refused.retry_after_seconds is not None:
        return refused.retry_after_seconds
    return min(_FIRST_WAIT * 2**refusals, _LAST_WAIT)
