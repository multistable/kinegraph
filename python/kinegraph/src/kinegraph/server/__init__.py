# SPDX-License-Identifier: Apache-2.0
"""How a worker or a client reaches its server: what it is told, each call, and when to ask again.

`kinegraph.server.reached` holds the way to a server, what it is told and its call,
`kinegraph.server.received` how a reply is read from the connection, `kinegraph.server.asking`
how long a refused call waits before it is asked again, and for how long a client asks, and
`kinegraph.server.refusals` what a client raises for a refused call.
"""

from kinegraph.server.asking import ASKING_SECONDS, waited
from kinegraph.server.reached import (
    Answered,
    Made,
    NotStarted,
    Refused,
    Server,
    Unstarted,
    unread,
    written,
)

__all__ = [
    "ASKING_SECONDS",
    "Answered",
    "Made",
    "NotStarted",
    "Refused",
    "Server",
    "Unstarted",
    "unread",
    "waited",
    "written",
]
