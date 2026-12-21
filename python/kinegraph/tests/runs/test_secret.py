# SPDX-License-Identifier: Apache-2.0
"""A secret's value: found in its file at each attempt, put at its position, and withheld."""

import json
import re
from collections.abc import Generator
from contextlib import contextmanager
from pathlib import Path

import pytest
from pydantic import JsonValue, ValidationError
from shop import handed

from kinegraph.runs.calls import EffectJob, Failure, SecretRead, SettleFailure, SettleResult
from kinegraph.runs.secret import Filled, NotInForm, filled, withheld

# A value that a test writes in a secret's file, invented for the tests.
INVENTED = "an-invented-key"


def secrets(tmp_path: Path, files: dict[str, bytes]) -> Path:
    """Returns a folder of secrets that holds the files given, each by its path under it."""
    folder = tmp_path / "secrets"
    for path, text in files.items():
        (folder / path).parent.mkdir(parents=True, exist_ok=True)
        (folder / path).write_bytes(text)
    return folder


def value(handed: EffectJob, folder: Path | None) -> JsonValue:
    """Returns what the configuration holds at `/key` once its secrets are in."""
    made = filled(handed, folder)
    assert isinstance(made, Filled)
    assert isinstance(made.config, dict)
    return made.config["key"]


def missing(handed: EffectJob, folder: Path | None) -> Failure:
    """Returns the failure of an attempt whose secret is not found."""
    made = filled(handed, folder)
    assert isinstance(made, Failure)
    return made


@contextmanager
def mode(path: Path, bits: int) -> Generator[None]:
    """Gives a path the permissions given while the test reads it, and its own back after."""
    held = path.stat().st_mode
    path.chmod(bits)
    try:
        yield
    finally:
        path.chmod(held)


# A configuration whose field `key` takes a secret, and a job that reads `shop_key` there.
KEYED = handed({"order_id": "o1", "key": None}, ("shop_key", "/key"))


@pytest.mark.parametrize(
    ("written", "read"),
    [
        pytest.param(b"k\r\n", "k", id="one-crlf"),
        pytest.param(b"k\n", "k", id="one-lf"),
        pytest.param(b"k\n\n", "k\n\n", id="two-lf"),
        pytest.param(b"a\nb\n", "a\nb\n", id="lines"),
        pytest.param(b"a\r\nb\r\n", "a\r\nb\r\n", id="crlf-lines"),
        pytest.param(b"k\r", "k\r", id="cr"),
        pytest.param(b"k\r\r\n", "k\r", id="cr-crlf"),
        pytest.param(b"\n", "", id="lf-alone"),
        pytest.param(b"", "", id="empty"),
        pytest.param(b"\xef\xbb\xbf k \n", "\ufeff k ", id="bom-and-spaces"),
        pytest.param(b"\n" + INVENTED.encode(), "\n" + INVENTED, id="leading-lf"),
    ],
)
def test_a_value_is_its_file_text_less_one_closing_line_ending_alone(
    tmp_path: Path, written: bytes, read: str
) -> None:
    """A secret's value is its file's text, less a closing line ending where it holds no other.

    Scenario: the secret's file holds each text given.

    Expected behavior:
    - a file with one line feed, at its end, loses that ending, a carriage return before it too;
    - any other file gives all that it holds, a lone carriage return, a byte-order mark and the
      spaces at either end among it.
    """
    folder = secrets(tmp_path, {"shop/shop_key": written})

    assert value(KEYED, folder) == read


def test_a_value_is_read_from_its_file_at_each_attempt(tmp_path: Path) -> None:
    """Each attempt reads its value from the file anew, and keeps none from the one before.

    Scenario: one attempt reads the file, the file is written again, a second reads it, and the
    file is removed before a third.

    Expected behavior:
    - each attempt gives what the file held then, and the third finds no file.
    """
    folder = secrets(tmp_path, {"shop/shop_key": b"first-invented-key"})
    first = value(KEYED, folder)
    (folder / "shop" / "shop_key").write_bytes(b"second-invented-key\n")
    second = value(KEYED, folder)
    (folder / "shop" / "shop_key").unlink()

    assert (first, second) == ("first-invented-key", "second-invented-key")
    assert missing(KEYED, folder).details == {"name": "shop_key", "what": "file"}


def test_a_value_is_found_through_a_link_and_with_no_folder_listed(tmp_path: Path) -> None:
    """A link is followed, and a folder that cannot be listed still gives its files.

    Scenario: the space's folder is a link to another folder in the test's own, its file is a
    link to a file there, and the folders of secrets and of the space may be entered but not
    listed.

    Expected behavior:
    - the value is the linked file's text.
    """
    (tmp_path / "held").mkdir()
    (tmp_path / "held" / "key").write_bytes(INVENTED.encode())
    (tmp_path / "linked").mkdir()
    (tmp_path / "linked" / "shop_key").symlink_to(tmp_path / "held" / "key")
    folder = tmp_path / "secrets"
    folder.mkdir()
    (folder / "shop").symlink_to(tmp_path / "linked")

    with mode(folder, 0o311), mode(tmp_path / "linked", 0o311):
        read = value(KEYED, folder)

    assert read == INVENTED


@pytest.mark.parametrize(
    ("files", "what"),
    [
        pytest.param({"other/shop_key": b"k"}, "space", id="another-space-alone"),
        pytest.param({"shop": b"k"}, "space", id="space-a-file"),
        pytest.param({"shop/other_key": b"k"}, "file", id="no-file"),
        pytest.param({"shop/shop_key/inside": b"k"}, "file", id="file-a-folder"),
        pytest.param({"shop/shop_key": b"\xff invented"}, "text", id="not-utf-8"),
        pytest.param({"shop/shop_key": b"\xed\xa0\x80"}, "text", id="surrogate"),
    ],
)
def test_a_secret_with_no_value_fails_its_attempt_with_what_was_not_found(
    tmp_path: Path, files: dict[str, bytes], what: str
) -> None:
    """A secret whose value is not found fails the attempt with `secret.not_found`.

    Scenario: the folder of secrets holds the files given, and the job of the space `shop` reads
    `shop_key`.

    Expected behavior:
    - the failure is `secret.not_found`, which another attempt may not mend, and its details
      name the secret and say what was not found;
    - its message names the secret, and no path.
    """
    folder = secrets(tmp_path, files)

    failure = missing(KEYED, folder)

    assert (failure.type, failure.retryable) == ("secret.not_found", False)
    assert failure.details == {"name": "shop_key", "what": what}
    assert "`shop_key`" in failure.message
    assert str(tmp_path) not in failure.message
    assert "shop/" not in failure.message


def test_a_folder_that_is_not_named_or_cannot_be_entered_is_said_as_the_folder(
    tmp_path: Path,
) -> None:
    """Where nothing names a folder, or what is named is no folder to enter, it says `folder`.

    Scenario: no folder is named; one that does not exist; a file; and a folder that may not be
    entered, which holds the file.

    Expected behavior:
    - each fails as `secret.not_found`, saying `folder`, with the message of the folder.
    """
    folder = secrets(tmp_path, {"shop/shop_key": INVENTED.encode()})
    (tmp_path / "a-file").write_bytes(b"k")

    failures = [missing(KEYED, None), missing(KEYED, tmp_path / "none")]
    failures.append(missing(KEYED, tmp_path / "a-file"))
    with mode(folder, 0o600):
        failures.append(missing(KEYED, folder))

    message = (
        "No value of the secret `shop_key` is found: nothing names a folder of secrets, or what "
        "is named is no folder to enter."
    )
    assert {(failure.message, str(failure.details)) for failure in failures} == {
        (message, str({"name": "shop_key", "what": "folder"}))
    }


def test_a_file_that_cannot_be_read_is_said_as_the_file(tmp_path: Path) -> None:
    """A file that the library may not read fails as `secret.not_found`, saying `file`.

    Scenario: the secret's file may not be read, and the space's folder may not be entered.

    Expected behavior:
    - the first says `file`, and the second `space`.
    """
    folder = secrets(tmp_path, {"shop/shop_key": INVENTED.encode()})

    with mode(folder / "shop" / "shop_key", 0o000):
        unread = missing(KEYED, folder)
    with mode(folder / "shop", 0o600):
        unentered = missing(KEYED, folder)

    assert [unread.details, unentered.details] == [
        {"name": "shop_key", "what": "file"},
        {"name": "shop_key", "what": "space"},
    ]


def test_the_first_secret_not_found_in_the_jobs_order_is_the_failure(tmp_path: Path) -> None:
    """Of several secrets, the first in the order of the job's `secrets` that is missing fails.

    Scenario: a job reads `a_key`, which is found, then `b_key` and `c_key`, which are not.

    Expected behavior:
    - the failure names `b_key`.
    """
    folder = secrets(tmp_path, {"shop/a_key": INVENTED.encode()})
    job = handed(
        {"a": None, "b": None, "c": None}, ("a_key", "/a"), ("b_key", "/b"), ("c_key", "/c")
    )

    assert missing(job, folder).details == {"name": "b_key", "what": "file"}


def test_each_value_is_put_at_its_position_and_the_job_keeps_its_null(tmp_path: Path) -> None:
    """Each value is put at the position that its read names, in a copy of the configuration.

    Scenario: the reads name a field of the whole, a member of an array inside an object, and
    keys that hold `/` and `~`, which a pointer escapes; one secret is read twice.

    Expected behavior:
    - each position holds its secret's value, and every other value is as it was;
    - the values are given in the order of the reads;
    - the job's own configuration still holds null at each position.
    """
    folder = secrets(tmp_path, {"shop/a_key": b"invented-a\n", "shop/b_key": b"invented-b"})
    config: dict[str, JsonValue] = {
        "a": None,
        "list": [1, {"inner": None}, None],
        "a/b": {"m~n": None},
        "kept": "text",
    }
    job = handed(
        config,
        ("a_key", "/a"),
        ("b_key", "/list/1/inner"),
        ("b_key", "/list/2"),
        ("a_key", "/a~1b/m~0n"),
    )

    made = filled(job, folder)

    assert made == Filled(
        config={
            "a": "invented-a",
            "list": [1, {"inner": "invented-b"}, "invented-b"],
            "a/b": {"m~n": "invented-a"},
            "kept": "text",
        },
        values=("invented-a", "invented-b", "invented-b", "invented-a"),
    )
    assert job.given.config == config


@pytest.mark.parametrize(
    "at",
    [
        pytest.param("/none", id="no-member"),
        pytest.param("/kept", id="not-null"),
        pytest.param("/list/2", id="past-the-end"),
        pytest.param("/list/01", id="leading-zero"),
        pytest.param("/list/-", id="dash"),
        pytest.param("/kept/0", id="inside-text"),
        pytest.param("/key/inner", id="inside-null"),
    ],
)
def test_a_read_that_names_no_null_position_is_a_job_not_in_form(tmp_path: Path, at: str) -> None:
    """A read whose position is not in the configuration, or does not hold null, is not in form.

    Scenario: the read names each position given; its secret's file is there.

    Expected behavior:
    - `NotInForm` is raised, which names no position, and nothing is filled.
    """
    folder = secrets(tmp_path, {"shop/shop_key": INVENTED.encode()})
    config: dict[str, JsonValue] = {"key": None, "kept": "text", "list": [None, None]}
    job = handed(config, ("shop_key", "/key"), ("shop_key", at))

    with pytest.raises(NotInForm) as raised:
        filled(job, folder)

    assert str(raised.value) == (
        "a read of a secret names no position of the job's configuration that holds null"
    )
    assert job.given.config == config


def test_a_job_not_in_form_is_judged_before_any_file_is_read(tmp_path: Path) -> None:
    """Every position is judged before any value is looked for.

    Scenario: no folder of secrets is named, and the one read names no position; then the first
    of two reads names a good position whose file is missing, and the second names no position.

    Expected behavior:
    - `NotInForm` is raised each time, and not the failure of a missing folder or file.
    """
    with pytest.raises(NotInForm):
        filled(handed({"key": 1}, ("shop_key", "/key")), None)
    two = handed({"order_id": "o1", "key": None}, ("none_key", "/key"), ("shop_key", "/order_id"))
    with pytest.raises(NotInForm):
        filled(two, tmp_path)


@pytest.mark.parametrize("name", ["a/b", "..", "a.b", "Shop_key", "-a", "a" * 64])
def test_a_secret_name_out_of_form_is_refused_by_the_model(name: str) -> None:
    """A secret's name that is not written as a space's name is refused where the job is read.

    Scenario: a read names each name given.

    Expected behavior:
    - the model of a read refuses it, so no path is made of it.
    """
    with pytest.raises(ValidationError):
        SecretRead.model_validate({"name": name, "at": "/key"})


def body(part: str, settled: JsonValue, key: str = "k1") -> SettleResult | SettleFailure:
    """Returns a body of `settle` that settles with what is given, as its part."""
    if part == "result":
        return SettleResult(protocol=1, key=key, attempt=1, result=settled)
    failure = Failure.model_validate(settled)
    return SettleFailure(protocol=1, key=key, attempt=1, failure=failure)


def test_withholding_replaces_each_value_in_every_text_and_key_of_a_result() -> None:
    """Withholding replaces each value of four characters or more in each text and key of a result.

    Scenario: a value is in a text, in a key, deep in an array, and twice in one text; a value of
    three characters and one of four are in a text; numbers and booleans are beside them.

    Expected behavior:
    - each value of four characters or more is `[withheld]`, wherever it stands, the one of four
      too;
    - the value of three characters, the numbers and the booleans are as they were.
    """
    result: JsonValue = {
        "said": f"the key {INVENTED} and {INVENTED}",
        INVENTED: [1, True, None, [f"x{INVENTED}y"]],
        "short": "abc and abcd",
        "number": 2.5,
    }

    left = withheld(body("result", result), [INVENTED, "abc", "abcd", "invented-too"])

    assert left == {
        "protocol": 1,
        "key": "k1",
        "attempt": 1,
        "result": {
            "said": "the key [withheld] and [withheld]",
            "[withheld]": [1, True, None, ["x[withheld]y"]],
            "short": "abc and [withheld]",
            "number": 2.5,
        },
    }


def test_withholding_reads_every_text_of_a_failure_and_nothing_else_of_the_body() -> None:
    """Withholding reads the failure's type, message and details, and not the job's key.

    Scenario: a failure holds a value in its type, its message and its details, and the job's
    key holds it too.

    Expected behavior:
    - the failure's texts hold `[withheld]`, though its type no longer passes, as it is not
      judged again;
    - the key and the attempt's number are as they were.
    """
    failure: JsonValue = {
        "type": "shop.invented",
        "message": "no invented thing",
        "details": {"invented": ["invented"]},
        "retryable": False,
    }

    left = withheld(body("failure", failure, "k-invented"), ["invented"])

    assert left == {
        "protocol": 1,
        "key": "k-invented",
        "attempt": 1,
        "failure": {
            "type": "shop.[withheld]",
            "message": "no [withheld] thing",
            "details": {"[withheld]": ["[withheld]"]},
            "retryable": False,
        },
    }


@pytest.mark.parametrize(
    ("text", "values", "left"),
    [
        pytest.param(
            "inv1-invented-secret-long",
            ["inv1-", "-invented-secret-long"],
            "[withheld]",
            id="the-shorter-begins-first",
        ),
        pytest.param(
            "first-invented-AB-second-invented-value-much-longer",
            ["first-invented-AB", "AB-second-invented-value-much-longer"],
            "[withheld]",
            id="the-first-ends-inside-the-second",
        ),
        pytest.param(
            "invented-key-long, invented-key",
            ["invented-key", "invented-key-long"],
            "[withheld], [withheld]",
            id="one-inside-another",
        ),
        pytest.param("x aaaaaa x", ["aaaa"], "x [withheld] x", id="a-value-over-itself"),
        pytest.param("abcdwxyz", ["abcd", "wxyz"], "[withheld][withheld]", id="two-that-touch"),
        pytest.param(
            "x invented-abc x", ["invented-abc", "held]"], "x [withheld] x", id="nothing-read-again"
        ),
    ],
)
def test_values_that_overlap_are_withheld_as_one(text: str, values: list[str], left: str) -> None:
    """Where values overlap in a text, all that they cover is withheld as one (worker §2).

    Scenario: two values overlap, the shorter beginning first, or the first ending inside the
    second; one value is inside another; a value overlaps itself; two values only touch; and a
    value is a part of what is put in.

    Expected behavior:
    - each stretch that overlapping values cover is one `[withheld]`, whatever the order of the
      values given;
    - values that only touch are withheld each, and what is put in is not read again.
    """
    assert withheld(body("result", text), values)["result"] == left
    assert withheld(body("result", text), values[::-1])["result"] == left


def test_withholding_leaves_no_pattern_of_a_value_in_the_regular_expressions_cache() -> None:
    """A value withheld is kept by no module after: the `re` module's cache holds none.

    Scenario: a value of letters alone, which a pattern would hold as it is, is withheld from a
    result.

    Expected behavior:
    - it is withheld, and no cache of the `re` module holds it once withholding is done.
    """
    left = withheld(body("result", "the key inventedletters"), ["inventedletters"])

    caches = [repr(held) for name, held in vars(re).items() if name.startswith("_cache")]
    assert left["result"] == "the key [withheld]"
    assert caches
    assert not [cache for cache in caches if "inventedletters" in cache]


def test_two_keys_withheld_into_one_keep_the_later() -> None:
    """Two keys of one object that are one once withheld keep the later in the object's order.

    Scenario: an object holds two keys, each one of two values, in that order.

    Expected behavior:
    - the object holds one key, `[withheld]`, with the later key's value.
    """
    values = ["first-invented", "second-invented"]
    result: JsonValue = {"first-invented": 1, "second-invented": 2}

    left = withheld(body("result", result), values)

    assert left["result"] == {"[withheld]": 2}


def test_withholding_with_no_value_long_enough_gives_what_the_model_writes() -> None:
    """With no value of four characters or more, what leaves is the body as its model writes it.

    Scenario: the values given are none, and one of three characters.

    Expected behavior:
    - the object given back is the one that the body's model writes, each time.
    """
    given = body("result", {"abc": "abc"})

    assert withheld(given, []) == json.loads(given.written())
    assert withheld(given, ["abc"]) == json.loads(given.written())
