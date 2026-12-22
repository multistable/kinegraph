# SPDX-License-Identifier: Apache-2.0
"""How a kind's manifest is worked out of a handler's models, and of what is given beside it.

`kinegraph.handlers` is the package's one surface for a handler, and imports what this module
works out: the schemas of a configuration and of an output, the examples, a kind's text and its
connection, the reasons for what no manifest can state, and the place where a configuration
that its model refuses is at. No name here is the package's own, but `NotAnEffect`, which
`kinegraph.handlers` gives.

A violation keeps pydantic's message only where all that the message puts in comes from the
type. A kind's code that raises one of pydantic's own error types with a context of its own making
puts that context into pydantic's message, and the library cannot tell it from pydantic's own.
"""

import json
from collections.abc import Callable, Sequence
from typing import Protocol, get_args, get_type_hints

from pydantic import BaseModel, JsonValue, TypeAdapter, ValidationError
from pydantic.errors import PydanticInvalidForJsonSchema
from pydantic.json_schema import GenerateJsonSchema, JsonSchemaMode
from pydantic_core import ErrorDetails
from pydantic_core.core_schema import ErrorType

from kinegraph.graphs import manifest
from kinegraph.runs.calls import Found, Violation


class NotAnEffect(TypeError):  # noqa: N818 -- named as the package names a text of no form, `NotASpace`
    """A handler from which no manifest of an effect can be worked out, with the reason."""


# What pydantic's own messages put in that the type gives, such as a bound or the type's name.
# Its message is kept where every key of an error's context is one of these: the other keys that
# its templates put in, `ERROR_KEYS`, carry text that a parser or a kind's code made of the input,
# or the input's own, which a violation never carries (errors §1).
TYPE_KEYS = frozenset({
    "attribute", "class", "class_name", "decimal_places", "discriminator", "encoding",
    "expected", "expected_plural", "expected_schemes", "expected_tags", "expected_version",
    "field_type", "ge", "gt", "le", "lt", "max_digits", "max_length", "method_name",
    "min_length", "multiple_of", "pattern", "tz_expected", "whole_digits",
})  # fmt: skip

# The keys of pydantic's own templates that are refused, each said in the library's own words.
ERROR_KEYS = frozenset({"actual_length", "encoding_error", "error", "tag", "tz_actual"})

# The types of error that pydantic-core states in words of its own.
_PYDANTIC_TYPES: frozenset[str] = frozenset(get_args(ErrorType))

# What a violation expects where pydantic's message is not kept: the Rust library's words.
OWN_READER = "a value that the type's own reader takes"

# Where a name that an annotation reads is to be, for the library to read it.
_AT_THE_TOP = "at the top of its module, outside `if TYPE_CHECKING:`"


def hints_of(handler: Callable[..., object]) -> dict[str, object]:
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


# Why a kind is refused whose text is not written as a node writes one.
_KIND = (
    "a kind is written as a node writes it, its namespace, its name and its version, as in "
    "`shop.refund@1` (document §2)"
)


def kind_named(kind: str) -> tuple[str, str]:
    """Returns a kind's name and version, or refuses a kind with no namespace.

    The rest of the form is the schema's to judge, where the manifest is made.
    """
    name, _, version = kind.rpartition("@")
    if "." not in name:
        why = f"{kind}: {_KIND}"
        raise NotAnEffect(why)
    return name, version


def connection_of(kind: str, connection: object) -> manifest.ConnectionField | None:
    """Returns whether a node of the kind names a connection, or refuses a value of no meaning."""
    if connection is None:
        return None
    named = {field.value: field for field in manifest.ConnectionField}
    if not isinstance(connection, str) or connection not in named:
        why = f"{kind}: `connection` is {' or '.join(f'`{value}`' for value in named)}"
        raise NotAnEffect(why)
    return named[connection]


def _pointer(steps: Sequence[str | int]) -> str:
    """Returns the JSON Pointer of the steps of a place, each escaped."""
    return "".join("/" + str(step).replace("~", "~0").replace("/", "~1") for step in steps)


def refusal(kind: str, error: ValidationError) -> str:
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


class _Example(Protocol):
    """An example as an author gives it: a configuration, and what the kind gives for it."""

    @property
    def config(self) -> BaseModel:
        """A configuration, as a node writes one with its reads resolved."""
        ...

    @property
    def output(self) -> BaseModel:
        """What the kind gives for it."""
        ...


def examples_of(
    examples: Sequence[_Example],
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
            # Where the model says the fault is, as pydantic writes its location in its own error:
            # its steps, keys and the labels of union members among them, joined by `.`.
            first = error.errors()[0]
            where = ".".join(str(step) for step in first["loc"])
            why = (
                f"an example's configuration, as the manifest writes it, is not read by "
                f"`{config.__qualname__}`, which pydantic refuses at its location `{where}`: "
                f"{first['msg']}. A model may write what it does not read, such as a computed "
                "field or a field whose two aliases differ"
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


def schema_of(model: type[BaseModel], mode: JsonSchemaMode) -> dict[str, JsonValue]:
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


def violation_of(error: ValidationError, given: JsonValue) -> Violation:
    """Returns the first place where a configuration does not pass its model, as a violation.

    `at` is the place of each reading of pydantic's `loc` against the configuration that holds
    the value that pydantic refused, as JSON writes it, or one past it where a member is missing,
    and where more than one place is left, or none, the deepest place that they share. So `at` is
    the fault's place where the value refused is the fault's own and no other reading's place
    holds one equal to it, and one above the fault where another does. Where the value refused is
    not the fault's own, such as a value that the model made or the text of a key that it
    refuses, `at` is the whole configuration where no place holds one equal to it, and can be
    beside the fault where one does, as pydantic's `input` does not say whose the value is.
    `expected` is said by `expected_of`, and `found` is the kind of what `at` holds, or `missing`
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
    found = _kind(reached[at]) if at in reached else Found.missing
    return Violation(at=_pointer(at), expected=expected_of(first), found=found)


def expected_of(error: ErrorDetails) -> str:
    """Returns what a violation says was expected: pydantic's message, or the library's words.

    pydantic's message is kept where its type is one of pydantic's own and all that it puts in
    is given by the type; a bound of a length that the input's length would be put beside is said
    without it; anything else is `OWN_READER`.
    """
    context = error.get("ctx", {})
    if error["type"] not in _PYDANTIC_TYPES:
        return OWN_READER
    if set(context) <= TYPE_KEYS:
        return error["msg"]
    bounds = {"too_short": ("least", "min_length"), "too_long": ("most", "max_length")}
    if error["type"] in bounds:
        side, key = bounds[error["type"]]
        if {"field_type", key} <= set(context) <= {*TYPE_KEYS, "actual_length"}:
            bound = f"{context[key]} {'item' if context[key] == 1 else 'items'}"
            return f"{context['field_type']} should have at {side} {bound} after validation"
    return OWN_READER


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
