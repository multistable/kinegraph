# SPDX-License-Identifier: Apache-2.0
"""A secret's value, as a worker's library finds it, puts it at its position and withholds it.

A job carries each read of a secret as a name and a position, and its configuration holds null
at that position (worker §2). `filled` finds each value in its file, at every attempt, and gives
the configuration with the values in; `withheld` gives the body of `settle` that leaves the worker
with each value replaced by `[withheld]`.

Laws:
- a value is the text of the file `<folder>/<space>/<name>`, opened by that path at every attempt
  and read whole; no folder is listed, and no value is kept from one attempt to the next, in
  the library or in a module that it calls;
- a file that ends with a carriage return and a line feed, or else with a line feed, and holds
  no other line feed, gives the text before that ending, and any other file everything that it
  holds, a byte-order mark and a space at either end among it;
- no refusal and no failure that the library makes here holds a value, or a path under the folder;
- every value of four characters or more is withheld from each text of what leaves the worker,
  where it stands as it was given; one that a text holds escaped or cut is not found (worker §2).

The reads are synchronous, on the worker's one event loop, as a handler's code that is not `async`
is: a file that is slow to read holds the beats of every attempt for as long.
"""

import copy
import functools
import os
import re
import stat
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from enum import Enum
from pathlib import Path
from typing import assert_never

from pydantic import ConfigDict, JsonValue, TypeAdapter

from kinegraph.model import Model
from kinegraph.runs.calls import EffectJob, Failure

# The text that stands in for a value in what leaves a worker.
_WITHHELD = "[withheld]"

# Reads the text that a body of `settle` is written as, an object, as the JSON that it is, and
# keeps none of its texts in the JSON reader's cache of strings.
_BODY = TypeAdapter(dict[str, JsonValue], config=ConfigDict(cache_strings=False))

# The fewest characters that a value has for withholding to find it (worker §2).
_SHORTEST = 4

# A step of a pointer that names an index of an array (RFC 6901).
_INDEX = re.compile("0|[1-9][0-9]*")

# Why a job is not one as worker §2 writes it, which names no position, since its steps can be
# keys of the configuration, which are the run's content (security §4).
_UNFORMED = "a read of a secret names no position of the job's configuration that holds null"


class NotInForm(Exception):  # noqa: N818 -- named as the package names a refusal, `NotServed`
    """A job whose read of a secret names no position of its configuration that holds null.

    Such a job is not one as worker §2 writes it, and nothing of it is filled.
    """


@dataclass(frozen=True)
class Filled:
    """A job's configuration with each secret's value at its position, and the values put in."""

    config: JsonValue
    """The configuration, a copy of the job's, which itself still holds null at each position."""
    values: tuple[str, ...]
    """Each value put in, in the order of the job's `secrets`, which `withheld` takes."""


class _What(Enum):
    """What the library did not find of a secret, as `secret.not_found` says it (errors §3.1)."""

    folder = "folder"
    """Nothing names a folder of secrets, or what is named is no folder that it can enter."""
    space = "space"
    """The folder of secrets holds no folder of the job's space that it can enter."""
    file = "file"
    """The space's folder holds no file of the secret's name that it can read."""
    text = "text"
    """The secret's file is not UTF-8."""


def filled(handed: EffectJob, folder: Path | None) -> Filled | Failure:
    """Returns a job's configuration with its secrets' values in, or the failure of a missing one.

    `folder` is the folder of secrets, as `KINEGRAPH_SECRETS` names it, or none where nothing
    names one. Every position is judged before any file is opened. The values are then read in
    the order of the job's `secrets`, and the first that is not found is the failure,
    `secret.not_found`, and no other file is read.

    Raises:
        NotInForm: Where a read names no position of the configuration that holds null.

    """
    config = copy.deepcopy(handed.given.config)
    puts = [_place(config, read.at) for read in handed.secrets]
    values: list[str] = []
    for read in handed.secrets:
        value = _value(folder, handed.space, read.name)
        if isinstance(value, _What):
            return _missing(read.name, value)
        values.append(value)
    for put, value in zip(puts, values, strict=True):
        put(value)
    return Filled(config=config, values=tuple(values))


def withheld(body: Model, values: Sequence[str]) -> dict[str, JsonValue]:
    """Returns a body of `settle` as the JSON object that leaves the worker, each value withheld.

    The body is written by its model, which judges it, and read back as the object that it wrote.
    Then every text of its `result` or its `failure` is read, each key of an object among them,
    and each value given of four characters or more is found where it stands as it was given and
    replaced by `[withheld]`. Where values overlap in a text, all that they cover is withheld as
    one, and values that only touch are withheld each (worker §2); what is put in is not read
    again. Where two keys of one object are one once withheld, the one that is later in the
    object's order stays, with its value. The rest of the body, the job's key and the attempt's
    number, is as it was. What is given back is not judged again: once a value was withheld, it
    may no longer be in its model's form, and the engine judges it, as it judges every body.
    """
    read = _BODY.validate_json(body.written())
    found = [value for value in dict.fromkeys(values) if len(value) >= _SHORTEST]
    if not found:
        return read

    def kept(value: JsonValue) -> JsonValue:
        if isinstance(value, str):
            return _hidden(value, found)
        if isinstance(value, list):
            return [kept(item) for item in value]
        if isinstance(value, dict):
            return {_hidden(key, found): kept(item) for key, item in value.items()}
        return value

    for settled in ("result", "failure"):
        if settled in read:
            read[settled] = kept(read[settled])
    return read


def _hidden(text: str, found: Sequence[str]) -> str:
    """Returns a text with each stretch that the values given cover in it replaced by one stand-in.

    Every place where a value stands in the text is found, those of one value that overlap each
    other too, and the places that overlap are one stretch, which is one `[withheld]`; places
    that only touch are a stretch each. So the order of the values does not matter, and what is
    put in is not read. No regular expression is built: the `re` module keeps each pattern that
    it compiles, which would keep the values that it holds.
    """
    covered: list[tuple[int, int]] = []
    for value in found:
        at = text.find(value)
        while at != -1:
            covered.append((at, at + len(value)))
            at = text.find(value, at + 1)
    if not covered:
        return text
    covered.sort()
    kept: list[str] = []
    written = 0
    start, end = covered[0]
    for begins, ends in covered[1:]:
        if begins < end:
            end = max(end, ends)
        else:
            kept += [text[written:start], _WITHHELD]
            written, (start, end) = end, (begins, ends)
    kept += [text[written:start], _WITHHELD, text[end:]]
    return "".join(kept)


def _place(config: JsonValue, at: str) -> Callable[[str], None]:
    """Returns what puts a value at a read's position in the configuration.

    Raises:
        NotInForm: Where the pointer names no position that holds null.

    """
    put: Callable[[str], None] | None = None
    held = config
    for written in at.split("/")[1:]:
        key = written.replace("~1", "/").replace("~0", "~")
        if isinstance(held, dict) and key in held:
            put, held = functools.partial(held.__setitem__, key), held[key]
        elif isinstance(held, list) and _INDEX.fullmatch(key) and int(key) < len(held):
            put, held = functools.partial(held.__setitem__, int(key)), held[int(key)]
        else:
            raise NotInForm(_UNFORMED)
    if put is None or held is not None:
        raise NotInForm(_UNFORMED)
    return put


def _value(folder: Path | None, space: str, name: str) -> str | _What:
    """Returns a secret's value, read from its file now, or what the library did not find."""
    if folder is None:
        return _What.folder
    try:
        with (folder / space / name).open("rb") as file:
            read = file.read()
    except OSError:
        if not _entered(folder):
            return _What.folder
        return _What.file if _entered(folder / space) else _What.space
    try:
        # Strict, and not `utf-8-sig`: a byte-order mark is part of the value.
        text = read.decode("utf-8")
    except UnicodeDecodeError:
        return _What.text
    if text.count("\n") == 1 and text.endswith("\n"):
        return text.removesuffix("\n").removesuffix("\r")
    return text


def _entered(path: Path) -> bool:
    """Returns whether a path is a folder that the library can enter, read by its status alone."""
    try:
        status = path.stat()
    except OSError:
        return False
    return stat.S_ISDIR(status.st_mode) and os.access(path, os.X_OK)


def _missing(name: str, what: _What) -> Failure:
    """Returns the failure of a secret whose value is not found, which holds no path."""
    match what:
        case _What.folder:
            said = "nothing names a folder of secrets, or what is named is no folder to enter"
        case _What.space:
            said = "the folder of secrets holds no folder of the job's space to enter"
        case _What.file:
            said = "the space's folder holds no file of its name to read"
        case _What.text:
            said = "its file is not UTF-8"
        case _:
            assert_never(what)
    return Failure(
        type="secret.not_found",
        message=f"No value of the secret `{name}` is found: {said}.",
        details={"name": name, "what": what.value},
        retryable=False,
    )
