# SPDX-License-Identifier: Apache-2.0
"""The tests of a space's name, in the one form that principals §1 admits."""

import pytest
from schemas import schema

from kinegraph.formats.access import space


@pytest.mark.parametrize(
    ("text", "admitted"),
    [
        ("shop", True),
        ("team-a_2", True),
        ("0", True),
        ("a" * 63, True),
        ("", False),
        ("Shop", False),
        ("a--b", False),
        ("a-_b", False),
        ("-a", False),
        ("a_", False),
        ("a b", False),
        ("a" * 64, False),
        ("shop\n", False),
        ("café", False),
    ],
)
def test_a_space_s_name_is_groups_joined_by_single_hyphens_or_underscores(
    text: str, *, admitted: bool
) -> None:
    """A space's name is groups of lower-case letters and digits, joined by single separators.

    Scenario: texts are judged as a space's name: one group, groups joined by a hyphen and by an
    underscore, a digit alone, and 63 characters; and none, an upper-case letter, two separators
    together, a separator at either end, a space, 64 characters, a final line feed and a letter
    outside ASCII.

    Expected behavior:
    - each of the first is a space's name, and none of the others is.
    """
    assert space.is_a_space(text) is admitted


def test_the_form_is_the_one_that_the_schemas_state() -> None:
    """The form is the pattern and the length that the schemas state for a space's name.

    Scenario: the form, and how a refusal says it, are read beside the definition `Space` of
    `worker.v1.json`.

    Expected behavior:
    - the pattern is the definition's, and the most characters its `maxLength`;
    - what a refusal says of the form, from "groups of" to "at most", stands in the definition's
      description.
    """
    defined = schema("worker.v1.json")["$defs"]

    assert isinstance(defined, dict)
    stated = defined["Space"]
    assert isinstance(stated, dict)
    assert (stated["pattern"], stated["maxLength"]) == (space.PATTERN, space.LONGEST)
    described = stated["description"]
    assert isinstance(described, str)
    assert space.SAID[space.SAID.index("groups of") :] in described
