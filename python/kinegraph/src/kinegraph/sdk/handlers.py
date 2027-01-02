# SPDX-License-Identifier: Apache-2.0
"""What an author writes a kind's handler with: `effect`, and what a handler states and is given.

`effect` makes a kind whose work is done in attempts and settles once, and works out its manifest
from the handler's code, never by hand (manifest §5): its configuration from the model that the
handler takes, its port `main` from the model that it gives, its description from its docstring,
and its failures from the classes that state them. What the library cannot work out of the code is
refused where the handler is decorated, with its reason.

`Effect.attempt` does one attempt at a job as a worker is handed it, with its secrets in, and
returns the body that the worker settles it with, each secret's value withheld where it stands as
it was given: the result, or the failure that the kind's code or the library made (worker §2 to
§4, errors §3.1).
"""

import inspect
import json
import traceback
from collections.abc import Awaitable, Callable, Sequence
from dataclasses import dataclass
from enum import Enum
from pathlib import Path
from typing import ClassVar, Generic, Literal, TypeVar

from pydantic import BaseModel, GetJsonSchemaHandler, JsonValue, ValidationError
from pydantic.json_schema import JsonSchemaValue
from pydantic_core import CoreSchema, SchemaValidator

from kinegraph.formats.graphs import manifest
from kinegraph.formats.runs.calls import EffectJob, Failure, SettleFailure, SettleResult
from kinegraph.sdk.manifested import (
    NotAnEffect,
    connection_of,
    examples_of,
    hints_of,
    kind_named,
    refusal,
    schema_of,
    violation_of,
)
from kinegraph.sdk.secret import NotInForm, filled, withheld


@dataclass(frozen=True, kw_only=True)
class Job:
    """The job of which a handler does one attempt.

    A test makes one as `Job(key=...)`.
    """

    key: str
    """The text that is the same for every attempt of the job (machine §4), by which a handler
    makes its effect safe to repeat."""
    trace: str | None = None
    """The trace under which the runner asked for the attempt, as the W3C's Trace Context writes
    it in `traceparent` (worker §2), which the handler's own spans and calls may join; none in a
    job that a test makes without one."""


class Takes(Enum):
    """What a position of a configuration takes, which its schema says with `x-takes`.

    A field marks its position by holding a member in its `Annotated`, as in
    `Annotated[str, Takes.expression]`, and the mark covers every position inside it. A position
    that no mark covers takes a literal alone.

    The check takes a mark at some positions alone (manifest §7, 4), so:

    - a mark stands outside the `| None`, as in `Annotated[str | None, Takes.expression]`;
    - a text with `Takes.template` or `Takes.secret` is never `| None`: one that a node may leave
      out has a default, as in `Annotated[str, Takes.template] = ""`;
    - a mark on a field of a model within the configuration is refused. The configuration's own
      field says `Takes.expression`, as in `Annotated[Address, Takes.expression]`, and covers the
      model; a text that takes a template or a secret is a field of the configuration itself.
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


class StatedFailure(Exception):  # noqa: N818 -- the word of errors §4 for what a kind states
    """The base of a kind's stated failures, each what it states of one error type (errors §4).

    A class that derives from it is one, and `effect` lists it among the kind's `failures`:
    `error_type` names it, and opens with the kind's namespace; the class's docstring is its
    description; and the model `Details`, where the error holds details, gives their schema.
    An instance that the handler itself raises is an attempt's failure of that error type, and so is
    one that the work of a mounted process raises. One inside an exception group is not looked for:
    the group fails an effect's attempt as crashed, and of a mounted process it is a fault of its
    code (`kinegraph.sdk.temporal.mounted`).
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
            message: Text for a person. Nothing decides by it. It holds no secret: that rule is
                the code's to keep, and withholding is the net under it (worker §2).
            retryable: False where another attempt could not help.
            details: The error's details, a `Details`, where it holds any.
            retry_after_seconds: How long to wait before another attempt, where the code knows,
                from 0 to 9,007,199,254,740,991 (types §2.6); a wait outside that crashes the
                attempt.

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
        # Reads a configuration as JSON by the model's schema, which carries how the model reads,
        # with the JSON reader's cache of strings off, which would hold a secret's value past its
        # attempt. It does not take what the model sets for the text of its errors, its title and
        # `hide_input_in_errors`: the library reads an error's details, never its text.
        self._reader = SchemaValidator(config.__pydantic_core_schema__, {"cache_strings": False})

    def manifest(self) -> str:
        """Returns the kind's manifest, as JSON text."""
        return self._stated.written()

    async def __call__(self, job: Job, config: ConfigT) -> OutputT:
        """Does the handler's work for an attempt at a job, as a test or a worker asks for it."""
        return await self._handler(job, config)

    async def attempt(
        self, handed: EffectJob, *, secrets: Path | None = None
    ) -> dict[str, JsonValue]:
        """Does one attempt at a job as a worker is handed it, and returns the body it settles with.

        `secrets` is the folder of secrets, as `KINEGRAPH_SECRETS` names it. Each secret that the
        configuration reads is found in its file there, now, and put at its position; the first
        that is not found fails the attempt with `secret.not_found`, and the kind's code is not
        run (worker §2). The configuration with its secrets in is read as JSON, as it arrives, by
        the model that the handler takes, and none of its texts is kept in the JSON reader's cache
        of strings. One that the model refuses fails the attempt with `given.violated`, whose
        details are the first violation that the model found, its place counted from `given`,
        which another attempt may mend. What the handler gives is the result, as the port's
        schema writes it. A `StatedFailure` that the handler raises fails the attempt with its own
        error type. Any other error fails it with `attempt.crashed`, which another attempt may
        mend (errors §3.1): an error of the kind's code, and one of a body that the library's
        models refuse or cannot write, such as a raised failure whose wait is negative or past
        the most that a failure states, or a result that holds `inf`. So every error gives a body.
        A cancel is not caught: where the worker asked for it, the attempt settles nothing, and
        where it did not, as a handler that raises `CancelledError` itself does, the worker fails
        the attempt as `attempt.crashed`.

        The body is given back as the JSON object that the worker writes: written by its model,
        which judges it, and read back, and then each secret's value that the attempt was given is
        withheld from its texts and its keys, where it stands as it was given; one that a text
        holds escaped or cut, as an error's text may, is not found (worker §2). It is not judged
        again: once a value was withheld,
        it may no longer be in its model's form, as where an error type held one, and the engine
        judges it, as it judges every body.

        Raises:
            NotInForm: Where a read of a secret names no position of the configuration that holds
                null, which is not a job as worker §2 writes one: nothing is filled, and the
                kind's code is not run. A `NotInForm` that the kind's code raises crashes the
                attempt, as any other error does.

        """
        try:
            made = filled(handed, secrets)
        except NotInForm:
            raise
        except Exception as error:  # noqa: BLE001 -- every error fails the attempt, as it says
            return withheld(crashed(handed, said(error)), ())
        values = () if isinstance(made, Failure) else made.values
        try:
            if isinstance(made, Failure):
                body = SettleFailure(
                    protocol=1, key=handed.key, attempt=handed.attempt, failure=made
                )
            else:
                body = await self._attempted(handed, made.config)
            settled = withheld(body, values)
        except Exception as error:  # noqa: BLE001 -- every error fails the attempt, as it says
            settled = withheld(crashed(handed, said(error)), values)
        return settled

    async def _attempted(self, handed: EffectJob, given: JsonValue) -> SettleResult | SettleFailure:
        """Does one attempt with its configuration given, and returns what it settles with.

        It raises where no body holds what happened.
        """
        try:
            config: BaseModel = self._reader.validate_json(json.dumps(given))
        except ValidationError as error:
            failure = given_violated(f"{self.kind}@{self.version}", error, given, self.config)
            return SettleFailure(
                protocol=1, key=handed.key, attempt=handed.attempt, failure=failure
            )
        try:
            # `config` is of the model that the handler's annotation names, as `effect` read it
            # there: the type that the handler states for it is not known before it runs.
            output = await self._handler(Job(key=handed.key, trace=handed.trace), config)  # pyright: ignore[reportArgumentType] -- read from the annotation
        except StatedFailure as stated:
            return SettleFailure(
                protocol=1, key=handed.key, attempt=handed.attempt, failure=failure_of(stated)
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

    The handler puts no secret in what it gives back, and lets no error that holds one leave it:
    that rule is the code's to keep, and withholding is the net under it (worker §2).

    Args:
        kind: The kind and its version, as a node writes them, such as `shop.refund@1`.
        examples: What the kind gives for what it is given, one at least.
        failures: The classes that state the failures of the kind's own code.
        retry: What a node of the kind takes where it leaves `retry` out.
        timeout_seconds: What a node of the kind takes where it leaves `timeout_seconds` out.
        connection: Whether a node of the kind names a connection. Left out, it names none. This
            build does not tell the handler which connection a node names.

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


def given_violated(
    kind: str, error: ValidationError, given: JsonValue, config: type[BaseModel]
) -> Failure:
    """Returns the failure of a configuration that the model of its kind refuses (errors §3.1).

    `kind` is written as a node writes it, and the violation's place is counted from `given`.
    """
    read = violation_of(error, given, config.__pydantic_core_schema__)
    violation = read.model_copy(update={"at": "/config" + read.at})
    message = (
        f"The configuration is refused by the model of `{kind}`: {violation.expected}, "
        f"at `{violation.at}`."
    )
    details = violation.model_dump(mode="json", by_alias=True)
    return Failure(type="given.violated", message=message, details=details, retryable=True)


def failure_of(stated: StatedFailure) -> Failure:
    """Returns the failure that the kind's code gave, or raises where its form holds none."""
    details = stated.details
    return Failure(
        type=stated.error_type,
        message=stated.message,
        details=None if details is None else details.model_dump(mode="json", by_alias=True),
        retryable=stated.retryable,
        retry_after_seconds=stated.retry_after_seconds,
    )


def crash(message: str) -> Failure:
    """Returns the failure `attempt.crashed`, with the message given, which has no bound.

    It is one that the model cannot refuse: its type is a constant, and it holds no details and no
    wait.
    """
    return Failure(type="attempt.crashed", message=message, retryable=True)


def crashed(handed: EffectJob, message: str) -> SettleFailure:
    """Returns the body that fails an attempt as `attempt.crashed`, as `crash` gives it."""
    return SettleFailure(protocol=1, key=handed.key, attempt=handed.attempt, failure=crash(message))


def said(error: BaseException) -> str:
    """Returns an error as Python says it in a traceback, as text that UTF-8 can always write.

    The standard library says `<exception str() failed>` for a text that cannot be read, and a lone
    surrogate is written as its escape. Only the line feed that closes what it says is dropped, so
    an error's own text is kept whole. A secret's value that stands in it as it was given is found
    and withheld; one that the error's text holds escaped, as a `KeyError` writes its key, or cut,
    as the model library writes a long input, is not (worker §2).
    """
    said = "".join(traceback.format_exception_only(error)).removesuffix("\n")
    return said.encode("utf-8", "backslashreplace").decode("utf-8")
