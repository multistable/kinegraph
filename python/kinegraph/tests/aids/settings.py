# SPDX-License-Identifier: Apache-2.0
"""How the tests tell a worker for the Temporal runner its settings, by variables or by its code."""

from kinegraph.sdk.temporal.told import Named, Told

# The variables of the rows that a worker reads (settings §2).
ADDRESS = "KINEGRAPH_RUNNER_TEMPORAL_ADDRESS"
NAMESPACE = "KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE"
TLS = "KINEGRAPH_RUNNER_TEMPORAL_TLS"
CA = "KINEGRAPH_RUNNER_TEMPORAL_CA"
KEY = "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE"

# What a refusal says that Temporal's address is to be.
HOST_AND_PORT = "a host and a port, as `127.0.0.1:7233`"


def told(
    named: Named | None = None,
    environ: dict[str, str] | None = None,
    namespaces: tuple[str, ...] = ("shop",),
) -> Told:
    """Returns what a worker that carries kinds of the namespaces given is told.

    It is told no variable but those given.
    """
    return Told.read(named or Named(), set(namespaces), environ or {})
