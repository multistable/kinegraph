# SPDX-License-Identifier: Apache-2.0
"""What a client raises for a call that is refused: an exception for each class, and each reason.

A refusal carries the problem's members under the problem's own names (API §4): `code`, `reason`,
`title`, `details` and `fix`, and `retry_after_seconds` where the reply's `Retry-After` gave a wait;
`str()` of one is its title. Under `Refusal` stands one exception for each of the six classes, a
closed set, named as the class's code in CapWords, and under each class one for each reason of
`contracts/reasons.json` of that class, named as the reason in CapWords. A reason that has its
class's name, as `not_found`, has no exception of its own: its class's is raised. The program's own
three reasons, which a call meets where no problem came (command line §5), stand so too.

A reason that this build does not know is raised as its class's exception, with `reason` its text
(API §9, versions §2): the class is closed, and says what the caller may do. So is a reason that
this build knows given with a class that is not its own, since the class is what a caller acts on.

The docstring of a reason's exception names the reason on its first line, and says its title after
it, word for word: the title that `contracts/reasons.json` gives it, or that `kinegraph.server`
gives one of the program's own.

Written by hand, and held to `contracts/reasons.json` and to those titles both ways by
`tests/client/test_refusals.py`.
"""

import re
from typing import ClassVar, assert_never

from kinegraph.formats.problem import Class
from kinegraph.server import Met


class Refusal(Exception):  # noqa: N818 -- the word that API §4 gives what a refused call meets
    """A call that the server refused, or that may not have been done, as its problem says it."""

    code: ClassVar[Class]
    """The refusal's class, which says what the caller may do."""

    def __init__(self, met: Met) -> None:
        """Holds what the call met, under the problem's names."""
        super().__init__(met.message)
        self.reason = met.reason
        """The fixed name of why."""
        self.title = met.message
        """The reason's sentence, which is the same each time."""
        self.details = met.details
        """What this refusal says beyond its reason, under the keys that the reason states."""
        self.fix = met.fix
        """What to do next, the same each time for a reason."""
        self.retry_after_seconds = met.retry_after_seconds
        """The wait that the reply's `Retry-After` header gives in seconds, where it gives one."""

    def __str__(self) -> str:
        """Returns the refusal's title."""
        return self.title


class Unauthenticated(Refusal):
    """The class `unauthenticated`: the caller presents a credential, or a good one (API §4)."""

    code = Class.unauthenticated


class NotFound(Refusal):
    """The class `not_found`: the caller named something that is not there for it (API §4)."""

    code = Class.not_found


class InvalidInput(Refusal):
    """The class `invalid_input`: the request is not written as the server takes it (API §4)."""

    code = Class.invalid_input


class Refused(Refusal):
    """The class `refused`: the request asked for what may not be done as things stand (API §4)."""

    code = Class.refused


class Transient(Refusal):
    """The class `transient`: the caller may make the same request again (API §4, §8)."""

    code = Class.transient


class Generic(Refusal):
    """The class `generic`: the request met a fault of the server's own (API §4)."""

    code = Class.generic


class CredentialRefused(Unauthenticated):
    """The reason `credential_refused`.

    The request's credential fails a check.
    """


class SenderUnproven(Unauthenticated):
    """The reason `sender_unproven`.

    The request does not prove its sender as its trigger asks.
    """


class UnknownRoute(NotFound):
    """The reason `unknown_route`.

    The request's method and address name no route.
    """


class UnsupportedMediaType(InvalidInput):
    """The reason `unsupported_media_type`.

    The request names a media type that is not JSON.
    """


class TooLarge(InvalidInput):
    """The reason `too_large`.

    The request's body is longer than its route takes.
    """


class Malformed(InvalidInput):
    """The reason `malformed`.

    The request's body is not a JSON object that holds what its route takes and nothing else.
    """


class VersionUnspoken(InvalidInput):
    """The reason `version_unspoken`.

    The request's protocol is a version that the server does not speak.
    """


class MethodNotAllowed(InvalidInput):
    """The reason `method_not_allowed`.

    The trigger takes no request of this method.
    """


class ForeignOrigin(Refused):
    """The reason `foreign_origin`.

    The request's origin is not the server's own address, and its principal does not come from its
    Authorization header.
    """


class Forbidden(Refused):
    """The reason `forbidden`.

    The principal's role does not hold the permission that the request needs, or the request needs a
    credential for every space and its credential is for some.
    """


class StartRefused(Refused):
    """The reason `start_refused`.

    The start is refused, and no run was made.
    """


class DeploymentRefused(Refused):
    """The reason `deployment_refused`.

    The deployment is refused, and was not made.
    """


class RunLive(Refused):
    """The reason `run_live`.

    The run is live, so its record cannot be deleted.
    """


class NotOpen(Refused):
    """The reason `not_open`.

    The request names no open approval or held firing, or gives what it names an answer that is not
    one of its own.
    """


class AnswerRefused(Refused):
    """The reason `answer_refused`.

    The value given to the question does not pass the question's answer schema.
    """


class ServerUnverified(Refused):
    """The program's own reason `server_unverified`.

    The server's certificate is not verified by this machine's certificates.
    """


class KeysUnavailable(Transient):
    """The reason `keys_unavailable`.

    The server cannot read the identity provider's keys, so it cannot check the credential.
    """


class Unavailable(Transient):
    """The reason `unavailable`.

    The server could not finish what was asked, which may or may not have been done, or it holds as
    many requests open as it may.
    """


class ServerUnreachable(Transient):
    """The program's own reason `server_unreachable`.

    No reply came from the server.
    """


class InternalError(Generic):
    """The reason `internal_error`.

    The server met a fault of its own.
    """


class ReplyUnread(Generic):
    """The program's own reason `reply_unread`.

    The server's reply is neither what the call answers nor a problem.
    """


CLASSES: tuple[type[Refusal], ...] = (
    Unauthenticated,
    NotFound,
    InvalidInput,
    Refused,
    Transient,
    Generic,
)
"""The exception of each of the six classes, in the order of API §4's table."""


def reason_of(exception: type[Refusal]) -> str:
    """Returns the reason that an exception of a reason is named for: its name in snake case."""
    return re.sub(r"(?<!^)(?=[A-Z])", "_", exception.__name__).lower()


# The exception of each reason that this build knows, by the reason.
_REASONS: dict[str, type[Refusal]] = {
    reason_of(exception): exception
    for of_class in CLASSES
    for exception in of_class.__subclasses__()
}


def raised(met: Met) -> Refusal:
    """Returns the exception that a client raises for what a call met: its reason's, or its class's.

    The class's is raised where this build knows no exception of the reason, or knows one of
    another class.
    """
    exception = _REASONS.get(met.reason)
    if exception is None or exception.code is not met.code:
        exception = _of_class(met.code)
    return exception(met)


def _of_class(code: Class) -> type[Refusal]:
    """Returns the exception of a class."""
    match code:
        case Class.unauthenticated:
            return Unauthenticated
        case Class.not_found:
            return NotFound
        case Class.invalid_input:
            return InvalidInput
        case Class.refused:
            return Refused
        case Class.transient:
            return Transient
        case Class.generic:
            return Generic
        case _:
            assert_never(code)
