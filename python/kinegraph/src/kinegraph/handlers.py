# SPDX-License-Identifier: Apache-2.0
"""What an author writes a kind's handler with: `effect`, and what a handler states and is given.

`effect` makes a kind whose work is done in attempts and settles once, and works out its manifest
from the handler's code, never by hand (manifest §5): its configuration from the model that the
handler takes, its port `main` from the model that it gives, its description from its docstring,
and its failures from the classes that state them. What the library cannot work out of the code is
refused where the handler is decorated, with its reason.

`Effect.attempt` does one attempt at a job as a worker is handed it, and returns what the worker
settles it with: the result, or the failure that the kind's code or the library made (worker §2 to
§4, errors §3.1).
"""

import inspect
import json
import traceback
from collections.abc import Awaitable, Callable, Sequence
from dataclasses import dataclass
from enum import Enum
from typing import ClassVar, Generic, Literal, TypeVar

from pydantic import BaseModel, GetJsonSchemaHandler, JsonValue, ValidationError
from pydantic.json_schema import JsonSchemaValue
from pydantic_core import CoreSchema

from kinegraph.graphs import manifest
from kinegraph.manifested import (
    NotAnEffect,
    connection_of,
    examples_of,
    hints_of,
    kind_named,
    refusal,
    schema_of,
)
from kinegraph.runs.calls import EffectJob, Failure, Found, SettleFailure, SettleResult, Violation


@dataclass(frozen=True, kw_only=True)
class Job:
    """The job of which a handler does one attempt.

    A test makes one as `Job(key=...)`.
    """

    key: str
    """The text that is the same for every attempt of the job (machine §4), by which a handler
    makes its effect safe to repeat."""


class Takes(Enum):
    """What a position of a configuration takes, which its schema says with `x-takes`.

    A field marks its position by holding a member in its `Annotated`, as in
    `Annotated[str, Takes.expression]`, and the mark covers every position inside it. A position
    that no mark covers takes a literal alone.
    """

    expression = "expression"
    """A literal or an expression."""
    template = "template"
    """A literal, a template or an expression. A template gives text, so text fits the position."""
    secret = "secret"  # noqa: S105 -- the mark's own name, and no secret
    """The read of a secret, alone."""

    def __get_pydantic_json_schema__(
        self: object, core_schema: CoreSchema, handler: GetJsonSchemaHandler | None = None
    ) -> JsonSchemaValue:
        """Returns the position's schema, with the mark.

        Pydantic calls it on the class too, where the class stands in a field's `Annotated` in
        place of a member, and then with no `handler`.
        """
        if not isinstance(self, Takes) or handler is None:
            why = "a position is marked by a member of `Takes`, as in `Takes.expression`"
            raise NotAnEffect(why)
        schema = handler(core_schema)
        schema["x-takes"] = self.value
        return schema


class StatedFailure(Exception):  # noqa: N818 -- runs' word for what an attempt settles with
    """A failure of a kind's own code, of an error type that the kind states.

    A class that derives from it states one failure, and `effect` lists it among the kind's
    `failures`: `error_type` names it, and opens with the kind's namespace; the class's docstring
    is its description; and the model `Details`, where the error holds details, gives their schema.
    One that the handler itself raises is an attempt's failure of that type; one inside an
    exception group is not looked for, and the group fails the attempt as crashed.
    """

    error_type: ClassVar[str]
    """The error type, such as `shop.busy`."""
    Details: ClassVar[type[BaseModel] | None] = None
    """The model of the error's details, or none where the error holds none."""

    def __init__(
        self,
        message: str,
        *,
        retryable: bool,
        details: BaseModel | None = None,
        retry_after_seconds: float | None = None,
    ) -> None:
        """Makes the failure.

        Args:
            message: Text for a person. Nothing decides by it.
            retryable: False where another attempt could not help.
            details: The error's details, a `Details`, where it holds any.
            retry_after_seconds: How long to wait before another attempt, where the code knows.

        """
        super().__init__(message)
        self.message = message
        self.retryable = retryable
        self.details = details
        self.retry_after_seconds = retry_after_seconds


ConfigT = TypeVar("ConfigT", bound=BaseModel)
OutputT = TypeVar("OutputT", bound=BaseModel)


@dataclass(frozen=True)
class Example(Generic[ConfigT, OutputT]):
    """What a kind gives for a configuration: what its port `main` gave (manifest §4).

    A set's members are written in no fixed order, so an example holds a list where its manifest
    is to read the same each time it is worked out. A field of an output, or one inside a given
    field, that is left to a `default_factory` is written as that factory made it, so an example
    gives it.
    """

    config: ConfigT
    """A configuration, as a node writes one with its reads resolved."""
    output: OutputT
    """What the kind gives for it."""


class Effect(Generic[ConfigT, OutputT]):
    """A kind of shape `effect`: its handler, and the manifest worked out from its code."""

    def __init__(
        self,
        handler: Callable[[Job, ConfigT], Awaitable[OutputT]],
        config: type[BaseModel],
        output: type[BaseModel],
        stated: manifest.Effect,
    ) -> None:
        """Holds a handler that `effect` has read, with what it worked out."""
        self.kind = stated.kind
        """The kind's name, as a document writes it before the `@`."""
        self.version = stated.version
        """The kind's version, as a document writes it after the `@`."""
        self.config = config
        """The model of the configuration that the handler takes."""
        self.output = output
        """The model of what the handler gives on `main`."""
        self._handler = handler
        self._stated = stated

    def manifest(self) -> str:
        """Returns the kind's manifest, as JSON text."""
        return self._stated.written()

    async def __call__(self, job: Job, config: ConfigT) -> OutputT:
        """Does the handler's work for an attempt at a job, as a test or a worker asks for it."""
        return await self._handler(job, config)

    async def attempt(self, handed: EffectJob) -> SettleResult | SettleFailure:
        """Does one attempt at a job as a worker is handed it, and returns what it settles with.

        The configuration is read as JSON, as it arrives, by the model that the handler takes. One
        that the model refuses fails the attempt with `config.violated`, whose details are the
        first violation that the model found. What the handler gives is the result, as the port's
        schema writes it. A `StatedFailure` that the handler raises fails the attempt with its own
        error type. Any other error fails it with `attempt.crashed`, which another attempt may
        mend (errors §3.1): an error of the kind's code, and one of a body that the library's
        models refuse or cannot write, such as a stated failure whose wait is negative or a result
        that holds `inf`. So every error gives a body. A cancel is not caught: where the worker
        asked for it, the attempt settles nothing, and where it did not, as a handler that raises
        `CancelledError` itself does, the worker fails the attempt as `attempt.crashed`.
        """
        try:
            body = await self._attempted(handed)
            # The body is written once here, so that one that cannot be written fails its attempt
            # where the worker would fail to send it.
            body.written()
        except Exception as error:  # noqa: BLE001 -- every error fails the attempt, as it says
            return crashed(handed, _said(error))
        return body

    async def _attempted(self, handed: EffectJob) -> SettleResult | SettleFailure:
        """Does one attempt, and returns what it settles with, or raises where no body holds it."""
        given = handed.given.config
        try:
            config = self.config.model_validate_json(json.dumps(given))
        except ValidationError as error:
            violation = _violation(error, given)
            message = (
                f"The configuration is refused by the model of `{self.kind}@{self.version}`: "
                f"{violation.expected}, at `{violation.at}`."
            )
            failure = Failure(
                type="config.violated",
                message=message,
                details=violation.model_dump(),
                retryable=False,
            )
            return SettleFailure(
                protocol=1, key=handed.key, attempt=handed.attempt, failure=failure
            )
        try:
            # `config` is of the model that the handler's annotation names, as `effect` read it
            # there: the type that the handler states for it is not known before it runs.
            output = await self._handler(Job(key=handed.key), config)  # pyright: ignore[reportArgumentType] -- read from the annotation
        except StatedFailure as stated:
            details = stated.details
            failure = Failure(
                type=stated.error_type,
                message=stated.message,
                details=None if details is None else details.model_dump(mode="json", by_alias=True),
                retryable=stated.retryable,
                retry_after_seconds=stated.retry_after_seconds,
            )
            return SettleFailure(
                protocol=1, key=handed.key, attempt=handed.attempt, failure=failure
            )
        result = output.model_dump(mode="json", by_alias=True)
        return SettleResult(protocol=1, key=handed.key, attempt=handed.attempt, result=result)


def effect(  # noqa: PLR0913 -- a keyword for each field of a manifest that its code cannot say
    kind: str,
    *,
    examples: Sequence[Example[ConfigT, OutputT]],
    failures: Sequence[type[StatedFailure]] = (),
    retry: manifest.Retry | None = None,
    timeout_seconds: int | None = None,
    connection: Literal["required", "optional"] | None = None,
) -> Callable[[Callable[[Job, ConfigT], Awaitable[OutputT]]], Effect[ConfigT, OutputT]]:
    """Makes a kind of shape `effect` of a handler, and works out its manifest.

    The handler is an `async def` that takes the job and then its configuration, and gives what
    its port `main` emits, each a model whose every field has a description. Its docstring says
    what a node of the kind does:

        @effect("shop.refund@1", examples=[Example(Refund(order_id="o1", cents=500), ...)])
        async def refund(job: Job, config: Refund) -> Receipt: ...

    Args:
        kind: The kind and its version, as a node writes them, such as `shop.refund@1`.
        examples: What the kind gives for what it is given, one at least.
        failures: The classes that state the failures of the kind's own code.
        retry: What a node of the kind takes where it leaves `retry` out.
        timeout_seconds: What a node of the kind takes where it leaves `timeout_seconds` out.
        connection: Whether a node of the kind names a connection. Left out, it names none.

    Raises:
        NotAnEffect: Where the handler is not of that form, or what is given beside it is not
            what a manifest states, with the reason.

    """

    def made(handler: Callable[[Job, ConfigT], Awaitable[OutputT]]) -> Effect[ConfigT, OutputT]:
        config, output = _models_of(handler)
        name, version = kind_named(kind)
        connected = connection_of(kind, connection)
        try:
            stated = manifest.Effect(
                shape="effect",
                manifest=1,
                kind=name,
                version=version,
                description=_described(handler),
                config=schema_of(config, "validation"),
                ports=manifest.EffectPorts(
                    main=manifest.EffectPort.model_validate(
                        {"schema": schema_of(output, "serialization")}
                    )
                ),
                failures=_failures(failures) or None,
                retry=retry,
                timeout_seconds=timeout_seconds,
                connection=connected,
                examples=examples_of(examples, config, output),
            )
        except ValidationError as error:
            raise NotAnEffect(refusal(kind, error)) from error
        _namespaced(stated)
        return Effect(handler, config, output, stated)

    return made


# What a handler takes, in its order.
_PARAMETERS = ("the job", "its configuration")


# The kinds of a parameter that the library can pass the job and the configuration to.
_POSITIONAL = (inspect.Parameter.POSITIONAL_ONLY, inspect.Parameter.POSITIONAL_OR_KEYWORD)


def _models_of(handler: Callable[..., object]) -> tuple[type[BaseModel], type[BaseModel]]:
    """Returns the model that a handler takes and the one that it gives, or refuses its form."""
    if not inspect.isfunction(handler):
        why = (
            f"a `{type(handler).__qualname__}`: a handler is a function, written with `async def`, "
            "and not a partial, a method or another callable"
        )
        raise NotAnEffect(why)
    if not inspect.iscoroutinefunction(handler):
        why = f"{handler.__qualname__}: a handler is an `async def`"
        raise NotAnEffect(why)
    hints = hints_of(handler)
    parameters = list(inspect.signature(handler).parameters.values())
    if len(parameters) != len(_PARAMETERS):
        why = f"{handler.__qualname__}: a handler takes {' and then '.join(_PARAMETERS)}"
        raise NotAnEffect(why)
    for parameter in parameters:
        if parameter.kind not in _POSITIONAL:
            why = (
                f"{handler.__qualname__}: `{parameter.name}` is not a positional parameter, and "
                "the library passes the job and the configuration by position"
            )
            raise NotAnEffect(why)
    first, second = (parameter.name for parameter in parameters)
    if hints.get(first) is not Job:
        why = f"{handler.__qualname__}: its first parameter takes the `Job`"
        raise NotAnEffect(why)
    config = _model(handler, "configuration", hints.get(second))
    output = _model(handler, "output", hints.get("return"))
    if config.model_config.get("extra") != "forbid":
        why = (
            f"{config.__qualname__}: a configuration is an exact object, "
            'so its model says `extra="forbid"`'
        )
        raise NotAnEffect(why)
    return config, output


def _model(handler: Callable[..., object], role: str, hint: object) -> type[BaseModel]:
    """Returns the model that a handler's hint names, or refuses a hint that names none."""
    if not (isinstance(hint, type) and issubclass(hint, BaseModel)):
        why = f"{handler.__qualname__}: its {role} is not a pydantic model"
        raise NotAnEffect(why)
    return hint


def _described(handler: Callable[..., object]) -> str:
    """Returns what a node of the kind does, from the handler's docstring."""
    description = inspect.getdoc(handler)
    if not description:
        why = f"{handler.__qualname__}: a kind says what its node does, in its handler's docstring"
        raise NotAnEffect(why)
    return description


def _failures(failures: Sequence[object]) -> dict[str, manifest.StatedFailure]:
    """Returns what the kind states of each failure of its own code, by its error type.

    That each error type opens with the kind's namespace is judged once the kind is.
    """
    stated: dict[str, manifest.StatedFailure] = {}
    for failure in failures:
        if not (isinstance(failure, type) and issubclass(failure, StatedFailure)):
            why = (
                f"{failure!r}: a failure is stated by its class, which derives from `StatedFailure`"
            )
            raise NotAnEffect(why)
        error_type: object = getattr(failure, "error_type", None)
        if not isinstance(error_type, str):
            why = (
                f"{failure.__qualname__}: a failure names its error type in `error_type`, which "
                "opens with the kind's namespace"
            )
            raise NotAnEffect(why)
        if error_type in stated:
            why = (
                f"{failure.__qualname__}: `{error_type}` is stated twice, and a kind states it once"
            )
            raise NotAnEffect(why)
        # A class's own docstring, and not one that it takes from the class that it derives from.
        description = inspect.cleandoc(failure.__doc__ or "")
        if not description:
            why = f"{failure.__qualname__}: a failure is described by a docstring of its own"
            raise NotAnEffect(why)
        details = None if failure.Details is None else schema_of(failure.Details, "serialization")
        stated[error_type] = manifest.StatedFailure(description=description, details=details)
    return stated


def _namespaced(stated: manifest.Effect) -> None:
    """Refuses an error type that does not open with the kind's namespace (errors §2)."""
    namespace = stated.kind.split(".", 1)[0]
    for error_type in stated.failures or {}:
        if not error_type.startswith(f"{namespace}."):
            why = (
                f"{error_type}: a kind's error type opens with its namespace, `{namespace}.`, and "
                "this one does not"
            )
            raise NotAnEffect(why)


def crashed(handed: EffectJob, message: str) -> SettleFailure:
    """Returns the body that fails an attempt as `attempt.crashed`, with the message given.

    It is one that the models cannot refuse: its type is a constant, it holds no details and no
    wait, and `message` has no bound.
    """
    failure = Failure(type="attempt.crashed", message=message, retryable=True)
    return SettleFailure(protocol=1, key=handed.key, attempt=handed.attempt, failure=failure)


def _said(error: Exception) -> str:
    """Returns an error as Python says it in a traceback, as text that UTF-8 can always write.

    The standard library says `<exception str() failed>` for a text that cannot be read, and a lone
    surrogate is written as its escape.
    """
    said = "".join(traceback.format_exception_only(error)).rstrip("\n")
    return said.encode("utf-8", "backslashreplace").decode("utf-8")


def _violation(error: ValidationError, given: JsonValue) -> Violation:
    """Returns the first place where a configuration does not pass its model, as a violation.

    `at` is the place of each reading of pydantic's `loc` against the configuration that holds
    the value that pydantic refused, as JSON writes it, or one past it where a member is missing,
    and where more than one place is left, or none, the deepest place that they share. So `at` is
    the fault's place where the value refused is the fault's own and no other reading's place
    holds one equal to it, and one above the fault where another does. Where the value refused is
    not the fault's own, such as a value that the model made or the text of a key that it
    refuses, `at` is the whole configuration where no place holds one equal to it, and can be
    beside the fault where one does, as pydantic's `input` does not say whose the value is.
    `expected` is pydantic's message, and `found` the kind of what `at` holds, or `missing`
    (errors §1).
    """
    first = error.errors()[0]
    loc = list(first["loc"])
    reached = _reached(given, loc)
    try:
        refused = json.dumps(first["input"])
    except TypeError:
        # A value that the model made, such as a validator's, which is not JSON.
        refused = None
    held = [place for place, value in reached.items() if json.dumps(value) == refused]
    if first["type"] == "missing":
        # The value refused is the object or the array that lacks the member that `loc` ends with.
        held = [(*place, loc[-1]) for place in held]
    shared: list[str | int] = []
    for steps in zip(*held, strict=False):
        if any(step != steps[0] for step in steps):
            break
        shared.append(steps[0])
    at = tuple(shared)
    pointer = "".join("/" + str(step).replace("~", "~0").replace("/", "~1") for step in at)
    found = _kind(reached[at]) if at in reached else Found.missing
    return Violation(at=pointer, expected=first["msg"], found=found)


def _reached(
    given: JsonValue, steps: Sequence[str | int]
) -> dict[tuple[str | int, ...], JsonValue]:
    """Returns each place of a configuration that a reading of `steps` names, and what it holds.

    A step is read as a key of an object or an index of an array, where the value holds it, or as
    a label, such as the name of a union's member, which names no place.
    """
    reached: dict[tuple[str | int, ...], JsonValue] = {(): given}
    for step in steps:
        for place, value in list(reached.items()):
            if isinstance(value, dict) and isinstance(step, str) and step in value:
                reached[(*place, step)] = value[step]
            if isinstance(value, list) and isinstance(step, int) and step < len(value):
                reached[(*place, step)] = value[step]
    return reached


def _kind(value: object) -> Found:
    """Returns the kind of a JSON value, as a violation says what it found."""
    if value is None:
        return Found.null
    if isinstance(value, bool):
        return Found.boolean
    if isinstance(value, int | float):
        return Found.number
    if isinstance(value, str):
        return Found.string
    return Found.array if isinstance(value, list) else Found.object
