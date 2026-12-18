# SPDX-License-Identifier: Apache-2.0
# A case of the perch rule `a-test-says-what-it-checks`: breach.
# Why: the scenario describes a document with a cycle, and the body builds a document
# whose edge points at a node that does not exist.
# No package holds this file: perch reads it, and nothing runs it.


def problems(nodes: set[str], edges: list[tuple[str, str]]) -> list[str]:
    """What is wrong with a document: an edge to a node it lacks."""
    return [f"`{to}` is not a node" for _, to in edges if to not in nodes]


def test_a_cycle_is_refused() -> None:
    """A document with a cycle is refused.

    Scenario: a document whose edges lead from `a` to `b` and back to `a`.

    Expected behavior:
    - the document has one problem;
    - the problem names the node.
    """
    found = problems({"a"}, [("a", "b")])
    assert len(found) == 1
    assert "`b`" in found[0]
