# SPDX-License-Identifier: Apache-2.0
"""What an author writes a kind's handler with: `effect`, and what a handler states and is given.

`effect` makes a kind whose work is done in attempts and settles once, and works out its manifest
from the handler's code, never by hand (manifest §5): its configuration from the model that the
handler takes, its port `main` from the model that it gives, its description from its docstring,
and its failures from the classes that state them. What the library cannot work out of the code is
refused where the handler is decorated, with its reason.
"""

import inspect
import json
from collections.abc import Awaitable, Callable, Sequence
from dataclasses import dataclass
from enum import Enum
from typing import ClassVar, Generic, Literal, TypeVar, get_type_hints

from pydantic import BaseModel, GetJsonSchemaHandler, JsonValue, TypeAdapter, ValidationError
from pydantic.errors import PydanticInvalidForJsonSchema
from pydantic.json_schema import GenerateJsonSchema, JsonSchemaMode, JsonSchemaValue
from pydantic_core import CoreSchema

from kinegraph.graphs import manifest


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
    A raised one is an attempt's failure of that type.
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


class NotAnEffect(TypeError):  # noqa: N818 -- named as the package names a text of no form, `NotASpace`
    """A handler from which no manifest of an effect can be worked out, with the reason."""


@dataclass(frozen=True)
class Example(Generic[ConfigT, OutputT]):
    """What a kind gives for a configuration: what its port `main` gave (manifest §4).

    A set's members are written in no fixed order, so an example holds a list where its manifest
    is to read the same each time it is worked out. A field inside a given one that is left to a
    `default_factory` is written as that factory made it, so an example gives it.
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
        name, version = _named(kind)
        connected = _connected(kind, connection)
        try:
            stated = manifest.Effect(
                shape="effect",
                manifest=1,
                kind=name,
                version=version,
                description=_described(handler),
                config=_schema(config, "validation"),
                ports=manifest.EffectPorts(
                    main=manifest.EffectPort.model_validate(
                        {"schema": _schema(output, "serialization")}
                    )
                ),
                failures=_failures(failures) or None,
                retry=retry,
                timeout_seconds=timeout_seconds,
                connection=connected,
                examples=_examples(examples, config, output),
            )
        except ValidationError as error:
            raise NotAnEffect(_refused(kind, error)) from error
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
    hints = _hints(handler)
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


# Where a name that an annotation reads is to be, for the library to read it.
_AT_THE_TOP = "at the top of its module, outside `if TYPE_CHECKING:`"


def _hints(handler: Callable[..., object]) -> dict[str, object]:
    """Returns what a handler's annotations name, or refuses those that cannot be read."""
    try:
        return get_type_hints(handler)
    except NameError as error:
        why = (
            f"{handler.__qualname__}: its annotations name `{error.name}`, which is not a name of "
            f"its module where the handler is decorated: define or import it {_AT_THE_TOP}"
        )
        raise NotAnEffect(why) from error
    except AttributeError as error:
        holder = getattr(error.obj, "__name__", type(error.obj).__name__)
        why = (
            f"{handler.__qualname__}: its annotations read `{error.name}` of `{holder}`, and "
            f"`{holder}` has no `{error.name}` where the handler is decorated: correct the name, "
            f"or import the module that defines it {_AT_THE_TOP}"
        )
        raise NotAnEffect(why) from error
    except (SyntaxError, TypeError) as error:
        why = f"{handler.__qualname__}: its annotations cannot be read: {error}"
        raise NotAnEffect(why) from error


def _model(handler: Callable[..., object], role: str, hint: object) -> type[BaseModel]:
    """Returns the model that a handler's hint names, or refuses a hint that names none."""
    if not (isinstance(hint, type) and issubclass(hint, BaseModel)):
        why = f"{handler.__qualname__}: its {role} is not a pydantic model"
        raise NotAnEffect(why)
    return hint


# Why a kind is refused whose text is not written as a node writes one.
_KIND = (
    "a kind is written as a node writes it, its namespace, its name and its version, as in "
    "`shop.refund@1` (document §2)"
)


def _named(kind: str) -> tuple[str, str]:
    """Returns a kind's name and version, or refuses a kind with no namespace.

    The rest of the form is the schema's to judge, where the manifest is made.
    """
    name, _, version = kind.rpartition("@")
    if "." not in name:
        why = f"{kind}: {_KIND}"
        raise NotAnEffect(why)
    return name, version


def _connected(kind: str, connection: object) -> manifest.ConnectionField | None:
    """Returns whether a node of the kind names a connection, or refuses a value of no meaning."""
    if connection is None:
        return None
    named = {field.value: field for field in manifest.ConnectionField}
    if not isinstance(connection, str) or connection not in named:
        why = f"{kind}: `connection` is {' or '.join(f'`{value}`' for value in named)}"
        raise NotAnEffect(why)
    return named[connection]


def _refused(kind: str, error: ValidationError) -> str:
    """Returns why a manifest whose fields do not pass its schema is refused."""
    first = error.errors()[0]["loc"]
    if first[0] in {"kind", "version"}:
        return f"{kind}: {_KIND}"
    if first[0] == "timeout_seconds":
        return f"{kind}: `timeout_seconds` is a whole number of seconds, 1 at least"
    if first[0] == "failures":
        return (
            f"{first[1]}: an error type is two parts or more joined by dots, each a lower-case "
            "letter and then lower-case letters, digits and `_` (errors §2)"
        )
    return f"{kind}: the manifest does not pass its schema: {error}"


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
        details = None if failure.Details is None else _schema(failure.Details, "serialization")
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


def _examples(
    examples: Sequence[Example[ConfigT, OutputT]],
    config: type[BaseModel],
    output: type[BaseModel],
) -> list[manifest.Example]:
    """Returns the examples as a manifest holds them, one at least."""
    if not examples:
        why = "a kind of a handler's library holds one example at least (manifest §4)"
        raise NotAnEffect(why)
    held: list[manifest.Example] = []
    for example in examples:
        if not isinstance(example.config, config):
            why = f"an example's configuration is a `{config.__qualname__}`, as the handler takes"
            raise NotAnEffect(why)
        if not isinstance(example.output, output):
            why = f"an example's output is a `{output.__qualname__}`, as the handler gives"
            raise NotAnEffect(why)
        try:
            # The fields that were given, each written whole: a tag left to its default inside is
            # what a union is read by.
            unset = set(type(example.config).model_fields) - example.config.model_fields_set
            given = example.config.model_dump(mode="json", by_alias=True, exclude=unset)
            gave = example.output.model_dump(mode="json", by_alias=True)
        except ValueError as error:
            why = f"an example cannot be written as JSON: {error}"
            raise NotAnEffect(why) from error
        # Read as a node's configuration arrives: as JSON.
        try:
            config.model_validate_json(json.dumps(given))
        except ValidationError as error:
            first = error.errors()[0]
            at = "/".join(str(part) for part in first["loc"])
            why = (
                f"an example's configuration, as the manifest writes it, is not read by "
                f"`{config.__qualname__}` at `{at}`: {first['msg']}. A model may write what it "
                "does not read, such as a computed field or a field whose two aliases differ"
            )
            raise NotAnEffect(why) from error
        held.append(
            manifest.Example.model_validate({"with": given, "port": "main", "output": gave})
        )
    return held


class _Untitled(GenerateJsonSchema):
    """Writes a model's schema with no field's `title`, which no reader of a manifest reads."""

    def field_title_should_be_set(self, schema: object) -> bool:  # noqa: ARG002 -- pydantic's hook names it
        """Sets no field's title."""
        return False


# Reads the schema that pydantic gives as a mapping of anything, once, as the JSON that it is.
_JSON = TypeAdapter(dict[str, JsonValue])


def _schema(model: type[BaseModel], mode: JsonSchemaMode) -> dict[str, JsonValue]:
    """Returns a model's schema, whole on its own (types §2.1), with a description on each field.

    No model's `title` is written, the root's or one in `$defs`.
    """
    try:
        written = model.model_json_schema(schema_generator=_Untitled, mode=mode)
    except PydanticInvalidForJsonSchema as error:
        why = (
            f"{model.__qualname__}: a field's type has no JSON schema, so no manifest can state "
            f"it: {error.message}"
        )
        raise NotAnEffect(why) from error
    try:
        schema = _JSON.validate_python(written)
    except ValidationError as error:
        why = (
            f"{model.__qualname__}: its schema holds a value that is not JSON, such as one given "
            "in `json_schema_extra`, so no manifest can state it"
        )
        raise NotAnEffect(why) from error
    defined = schema.get("$defs", {})
    models = [schema, *(defined.values() if isinstance(defined, dict) else ())]
    for each in (one for one in models if isinstance(one, dict)):
        each.pop("title", None)
        properties = each.get("properties", {})
        for field, position in properties.items() if isinstance(properties, dict) else ():
            if not (isinstance(position, dict) and "description" in position):
                why = f"{model.__qualname__}: every field has a description, and `{field}` has none"
                raise NotAnEffect(why)
    return schema
