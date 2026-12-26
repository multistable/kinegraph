# SPDX-License-Identifier: Apache-2.0
"""What a worker for the Temporal runner is told, judged where it is made (worker §5).

It is told Temporal as a server is (settings §2): by the variables of the rows for Temporal's
address, the Temporal namespace, TLS, the file of certificates and the file of the API key, each
with its row's default where the variable says nothing. What the code that makes it names wins
over the variable, which is then not read. It is not made where settings §4 would refuse a server
of the Temporal runner that is told the same, and `NotStarted` says why by the command line's own
reason (command line §5), in the order that `kinegraph.server` keeps: `invalid_variable`, then
`invalid_argument`, then `no_space`, then `credential_unusable`. It reads no variable of a server's
address or of a credential of kinegraph's.

It asks on the queue of each namespace of the kinds that it carries: the namespace's own name,
unless the code names another, as `runner.temporal.queues` names one for a server. A name that
holds `{space}` stands for the space's name there, and only then is a space read: from the code,
or else from `KINEGRAPH_SPACE`, as `kinegraph.formats.access.space` writes one.
"""

import ipaddress
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Literal, NoReturn, TypedDict

from temporalio.service import TLSConfig

from kinegraph.formats.access import space as spaces
from kinegraph.server import NotStarted, UnusableError, credential_of

# What `runner.temporal.queues` writes for the job's space in a queue's name.
_SPACE = "{space}"

# The Temporal namespace that a worker works in unless it is told another (settings §2).
_DEFAULT_NAMESPACE = "default"

# The longest host's name, and the longest of its labels, as the settings read them.
_LONGEST_HOST = 253
_LONGEST_LABEL = 63

# The last port that a host has.
_LAST_PORT = 65535

# What each row takes, said in each refusal of it, in the settings' words (settings §2).
_HOST_AND_PORT = "a host and a port, as `127.0.0.1:7233`"
_TEXT = "a text of one character or more"
_BOOLEAN = "`true` or `false`"
_PATH = "a path"
_CERTIFICATES = "a file of certificates that this machine reads"
_NAMESPACE = "a namespace of kinds: a lower-case letter, then lower-case letters, digits and `_`"
_QUEUE = (
    "a queue's name: a text of one character or more that holds no `{` or `}` but in `{space}`, "
    "which stands for the job's space"
)
_OFF = "no file where TLS is `false`"


class Named(TypedDict, total=False):
    """What the code that makes a worker for the Temporal runner names, each none where it is not.

    `queues` maps a namespace of kinds to its queue's name, and `space` is the space that stands
    for `{space}` in one.
    """

    address: str | None
    temporal_namespace: str | None
    tls: bool | None
    ca: Path | None
    api_key_file: Path | None
    queues: Mapping[str, str] | None
    space: str | None


@dataclass(frozen=True)
class _Row:
    """A row of settings §2 that a worker reads: its variable, its argument and what it takes."""

    variable: str
    argument: str
    takes: str
    form: Callable[[str], bool]


# Where what a row holds came from: what the code names, or the row's variable.
Came = Literal["argument", "variable"]


@dataclass(frozen=True)
class _Source:
    """A file that a row names, and whether the code or the variable named it."""

    path: Path
    row: _Row
    came: Came


@dataclass(frozen=True)
class Told:
    """What a worker for the Temporal runner is told, judged: how it reaches Temporal, and where.

    `queues` holds each queue that it asks on, once, with the space's name in place of `{space}`.
    """

    address: str
    temporal_namespace: str
    tls: bool | TLSConfig
    api_key: str | None
    queues: tuple[str, ...]

    @classmethod
    def read(cls, named: Named, namespaces: set[str], environ: Mapping[str, str]) -> "Told":
        """Returns what a worker that carries kinds of the namespaces given is told, judged.

        Raises:
            NotStarted: Where settings §4 would refuse a server that is told the same, of the
                five rows or of the queues, or where a queue's name needs a space and none is
                told, or what is told is no space's name.

        """
        queued = {
            namespace: (named.get("queues") or {}).get(namespace, namespace)
            for namespace in namespaces
        }
        spaced = any(_SPACE in queue for queue in queued.values())
        given: dict[str, object] = {
            "address": named.get("address"),
            "temporal_namespace": named.get("temporal_namespace"),
            "tls": named.get("tls"),
            "ca": named.get("ca"),
            "api_key_file": named.get("api_key_file"),
        }
        read = {
            row.argument: _variable(environ, row) for row in _ROWS if given[row.argument] is None
        }
        if (
            spaced
            and named.get("space") is None
            and (told := environ.get("KINEGRAPH_SPACE")) is not None
        ):
            _judged_space(told, "variable")
        named_tls = named.get("tls")
        tls = named_tls if named_tls is not None else read.get("tls") == "true"
        came: Came = "argument" if named_tls is not None else "variable"
        files = [
            source
            for source in (
                _file(named.get("ca"), read.get("ca"), _CA),
                _file(named.get("api_key_file"), read.get("api_key_file"), _KEY),
            )
            if source is not None
        ]
        certificates = None
        for source in (source for source in files if source.came == "variable"):
            certificates = _held(source, tls=tls, tls_came=came) or certificates
        _arguments(named)
        for source in (source for source in files if source.came == "argument"):
            certificates = _held(source, tls=tls, tls_came=came) or certificates
        address = named.get("address")
        address = address if address is not None else read.get("address")
        if address is None:
            why = (
                "no address of Temporal is told: name `address` where the worker is made, or set "
                f"{_ROWS[0].variable} to {_HOST_AND_PORT}"
            )
            details = {"argument": "address", "expected": _HOST_AND_PORT}
            raise NotStarted(why, reason="invalid_argument", details=details)
        space = _space(named, environ) if spaced else ""
        key = next((_key(source) for source in files if source.row is _KEY), None)
        return cls(
            address=address,
            temporal_namespace=(
                named.get("temporal_namespace")
                or read.get("temporal_namespace")
                or _DEFAULT_NAMESPACE
            ),
            tls=tls if certificates is None else TLSConfig(server_root_ca_cert=certificates),
            api_key=key,
            queues=tuple(sorted({queue.replace(_SPACE, space) for queue in queued.values()})),
        )


def _variable(environ: Mapping[str, str], row: _Row) -> str | None:
    """Returns what a row's variable holds, or none where it is not set.

    Raises:
        NotStarted: As `invalid_variable`, where it holds what the row does not take.

    """
    text = environ.get(row.variable)
    if text is None:
        return None
    if not _utf8(text) or not row.form(text):
        why = f"{row.variable} holds what it does not take: set it to {row.takes}, or unset it"
        details = {"variable": row.variable, "expected": row.takes}
        raise NotStarted(why, reason="invalid_variable", details=details)
    return text


def _file(argument: Path | None, variable: str | None, row: _Row) -> _Source | None:
    """Returns the file that a row names, from the code or else from its variable, or none."""
    if argument is not None:
        return _Source(argument, row, "argument")
    if variable is not None:
        return _Source(Path(variable), row, "variable")
    return None


def _held(source: _Source, *, tls: bool, tls_came: Came) -> bytes | None:
    """Refuses a file where TLS is `false`, and returns the certificates where it holds them.

    `tls_came` says whether the code named TLS, or its variable or the row's default said it, so
    that the fix of a file named by its variable names what turns TLS on.

    Raises:
        NotStarted: As `invalid_variable` where the variable named the file, and
            `invalid_argument` where the code did, for a file named where TLS is `false`, or a
            file of certificates that cannot be read (settings §4).

    """
    row = source.row
    if not tls:
        if source.came == "variable":
            on = (
                "name `tls` as `True`"
                if tls_came == "argument"
                else f"set {_TLS.variable} to `true`"
            )
            fix = f"unset {row.variable}, or {on}"
            why = f"{fix}: {_OFF_WHY[row.argument]}"
            details = {"variable": row.variable, "expected": _OFF}
            raise NotStarted(why, reason="invalid_variable", details=details)
        why = f"drop `{row.argument}`, or name `tls` as `True`: {_OFF_WHY[row.argument]}"
        details = {"argument": row.argument, "expected": _OFF}
        raise NotStarted(why, reason="invalid_argument", details=details)
    if row is not _CA:
        return None
    try:
        return source.path.read_bytes()
    except OSError as error:
        said = error.strerror or str(error)
        if source.came == "variable":
            why = f"the file that {row.variable} names cannot be read: {said}"
            details = {"variable": row.variable, "expected": _CERTIFICATES}
            raise NotStarted(why, reason="invalid_variable", details=details) from error
        why = f"the file that `{row.argument}` names cannot be read: {said}"
        details = {"argument": row.argument, "expected": _CERTIFICATES}
        raise NotStarted(why, reason="invalid_argument", details=details) from error


def _arguments(named: Named) -> None:
    """Refuses what the code names that its row, or the queues, do not take.

    Raises:
        NotStarted: As `invalid_argument`, naming the argument.

    """
    address, namespace = named.get("address"), named.get("temporal_namespace")
    if address is not None and not _host_and_port(address):
        _refused("address", _HOST_AND_PORT)
    if namespace is not None and not _text(namespace):
        _refused("temporal_namespace", _TEXT)
    for keyed, queue in (named.get("queues") or {}).items():
        if not _namespace(keyed):
            _refused("queues", _NAMESPACE)
        if not queue or "{" in queue.replace(_SPACE, "") or "}" in queue.replace(_SPACE, ""):
            _refused("queues", _QUEUE)


def _refused(argument: str, expected: str) -> NoReturn:
    """Refuses an argument of the code that is not what it takes, as `invalid_argument`.

    Raises:
        NotStarted: Always.

    """
    why = f"`{argument}` is not what it takes: name {expected}"
    details = {"argument": argument, "expected": expected}
    raise NotStarted(why, reason="invalid_argument", details=details)


def _space(named: Named, environ: Mapping[str, str]) -> str:
    """Returns the space that a queue's name stands for, from the code or else its variable.

    Raises:
        NotStarted: As `invalid_argument` where the code names what is no space's name, and as
            `no_space` where neither names one.

    """
    space = named.get("space")
    if space is not None:
        return _judged_space(space, "argument")
    told = environ.get("KINEGRAPH_SPACE")
    if told is None:
        why = (
            "no space is named, and a queue's name holds `{space}`: set KINEGRAPH_SPACE to the "
            "space whose jobs the worker takes, or name it where the worker is made"
        )
        raise NotStarted(why, reason="no_space", details={})
    return told


def _judged_space(told: str, came: str) -> str:
    """Returns a space's name, or refuses one that `kinegraph.formats.access.space` does not write.

    Raises:
        NotStarted: As `invalid_variable` of `KINEGRAPH_SPACE` where the variable told it, and
            `invalid_argument` of `space` where the code did.

    """
    if spaces.is_a_space(told):
        return told
    if came == "variable":
        why = f"KINEGRAPH_SPACE holds no space's name: set it to {spaces.SAID}"
        details = {"variable": "KINEGRAPH_SPACE", "expected": spaces.SAID}
        raise NotStarted(why, reason="invalid_variable", details=details)
    why = f"the space that the code names is no space's name: name {spaces.SAID}"
    details = {"argument": "space", "expected": spaces.SAID}
    raise NotStarted(why, reason="invalid_argument", details=details)


def _key(given: _Source | None) -> str | None:
    """Returns the API key that its file holds, read once, or none where no file is named.

    Raises:
        NotStarted: As `credential_unusable`, where the file cannot be read, or holds no
            credential by the form of `kinegraph.server`.

    """
    if given is None:
        return None
    try:
        return credential_of(given.path)
    except UnusableError as error:
        why = f"the file of the API key {error}: name a file that holds the API key alone"
        details = {"source": "file", "why": str(error)}
        raise NotStarted(why, reason="credential_unusable", details=details) from error


def _host_and_port(text: str) -> bool:
    """Returns whether a text is a host and a port, as the settings read Temporal's address.

    The host is a host's name, an IPv4 address or an IPv6 address in brackets with no zone, and
    the port is from 1 to 65535, in digits with no leading zero.
    """
    if text.startswith("["):
        inside, _, after = text[1:].partition("]")
        try:
            zone = ipaddress.IPv6Address(inside).scope_id
        except ValueError:
            return False
        if zone is not None:
            return False
        named, port = after.startswith(":"), after[1:]
    else:
        host, colon, port = text.partition(":")
        named = bool(colon) and len(host) <= _LONGEST_HOST and all(map(_label, host.split(".")))
    return (
        named
        and port.isascii()
        and port.isdigit()
        and not port.startswith("0")
        and int(port) <= _LAST_PORT
    )


def _label(label: str) -> bool:
    """Returns whether a text is a label of a host's name: of letters, digits and inner hyphens."""
    return (
        0 < len(label) <= _LONGEST_LABEL
        and label.isascii()
        and label.replace("-", "a").isalnum()
        and not label.startswith("-")
        and not label.endswith("-")
    )


def _namespace(text: str) -> bool:
    """Returns whether a text is a namespace of kinds: a lower-case letter, then the rest."""
    return (
        text[:1].isascii()
        and text[:1].islower()
        and all(c.isascii() and (c.islower() or c.isdigit() or c == "_") for c in text[1:])
    )


def _text(text: str) -> bool:
    """Returns whether a text is one of one character or more."""
    return bool(text)


def _boolean(text: str) -> bool:
    """Returns whether a text is `true` or `false`."""
    return text in {"true", "false"}


def _utf8(text: str) -> bool:
    """Returns whether UTF-8 writes a text, where a variable holds each byte that is not as one."""
    try:
        text.encode()
    except UnicodeEncodeError:
        return False
    return True


# The rows of settings §2 that a worker reads, in their order there.
_ROWS = (
    _Row("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", "address", _HOST_AND_PORT, _host_and_port),
    _Row("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", "temporal_namespace", _TEXT, _text),
    _Row("KINEGRAPH_RUNNER_TEMPORAL_TLS", "tls", _BOOLEAN, _boolean),
    _Row("KINEGRAPH_RUNNER_TEMPORAL_CA", "ca", _PATH, _text),
    _Row("KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE", "api_key_file", _PATH, _text),
)

# The row of TLS, and the two rows that name a file.
_TLS = _ROWS[2]
_CA = _ROWS[3]
_KEY = _ROWS[4]

# Why a file is refused where TLS is `false`, by its row's argument (settings §4).
_OFF_WHY = {
    "ca": (
        "the file of certificates verifies Temporal's certificate over TLS, which this worker "
        "does not speak to Temporal"
    ),
    "api_key_file": (
        "the API key is sent to Temporal over TLS alone, which this worker does not speak to "
        "Temporal"
    ),
}
