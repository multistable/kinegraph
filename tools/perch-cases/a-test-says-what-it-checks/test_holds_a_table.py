# SPDX-License-Identifier: Apache-2.0
# A case of the perch rule `a-test-says-what-it-checks`: holds.
# Why: one loop over a table asserts all three items, each on every row.
# No package holds this file: perch reads it, and nothing runs it.


def spelled(version: str) -> str:
    """A version as PyPI spells it."""
    for word, short in (("-alpha.", "a"), ("-beta.", "b"), ("-rc.", "rc")):
        version = version.replace(word, short)
    return version


def test_each_pre_release_is_spelled_as_pypi_spells_it() -> None:
    """Each kind of pre-release is spelled as PyPI spells it.

    Scenario: an alpha, a beta and a release candidate of 1.2.3, each spelled.

    Expected behavior:
    - an alpha ends in `a` and its number;
    - a beta ends in `b` and its number;
    - a release candidate ends in `rc` and its number.
    """
    table = [("1.2.3-alpha.1", "1.2.3a1"), ("1.2.3-beta.1", "1.2.3b1"), ("1.2.3-rc.1", "1.2.3rc1")]
    for version, expected in table:
        assert spelled(version) == expected, version
