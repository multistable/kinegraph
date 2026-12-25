# SPDX-License-Identifier: Apache-2.0
"""The schemas that the tests judge by, and their judge, which finds `pattern` as the engine does.

The schema library finds a `pattern` with Python's `re.search`, whose `$` is also found before a
final line feed. The engine finds one with the `regex` crate, whose `$` is found at the text's end
alone, and so do the models, as pydantic reads a pattern with that crate. So the judge here finds
the `pattern` keyword as pydantic does, and judges each other keyword as the library does.

It does not cover a key under `patternProperties`, nor the test that `additionalProperties` makes
of one: those are still found the library's way. The models refuse such a key before the package
writes it, so no body that the package writes is judged wrongly; the judge grows where a test
needs such a key judged as the engine does.
"""

import json
from collections.abc import Iterator, Mapping
from functools import cache
from pathlib import Path
from typing import Annotated

import jsonschema
import jsonschema.validators
from jsonschema.protocols import Validator
from pydantic import JsonValue, StringConstraints, TypeAdapter, ValidationError

# The folder of the schemas.
SCHEMAS = Path(__file__).parents[4] / "contracts/schemas"


def schema(name: str) -> dict[str, JsonValue]:
    """Returns the schema of `contracts/schemas/` that is named, such as `worker.v1.json`."""
    return json.loads((SCHEMAS / name).read_text("utf-8"))


def definition(name: str, defined: str) -> dict[str, JsonValue]:
    """Returns one definition of a schema of `contracts/schemas/`, to be read alone.

    It holds the schema's dialect and its definitions, and refers to the one named, so that no
    keyword of the schema's root judges what it reads.
    """
    whole = schema(name)
    return {"$schema": whole["$schema"], "$defs": whole["$defs"], "$ref": f"#/$defs/{defined}"}


@cache
def _found(pattern: str) -> TypeAdapter[str]:
    """Returns pydantic's reader of a text that `pattern` is found in."""
    return TypeAdapter(Annotated[str, StringConstraints(pattern=pattern)])


def _pattern(
    _validator: Validator, pattern: str, instance: object, _schema: Mapping[str, object]
) -> Iterator[jsonschema.ValidationError]:
    """Yields the refusal of a text that `pattern` is not found in, in the library's words."""
    if not isinstance(instance, str):
        return
    try:
        _found(pattern).validate_python(instance)
    except ValidationError:
        yield jsonschema.ValidationError(f"{instance!r} does not match {pattern!r}")


# The library leaves `extend` untyped. It makes a new class, of the library's interface of a
# validator, which is no subclass of the 2020-12 validator that it starts from.
_JUDGE: type[Validator] = jsonschema.validators.extend(  # pyright: ignore[reportUnknownMemberType, reportUnknownVariableType] -- untyped
    jsonschema.Draft202012Validator, {"pattern": _pattern}
)


def validate(value: object, schema: Mapping[str, object]) -> None:
    """Judges a value by a schema as the library does, and each `pattern` as the engine does.

    It raises the library's `ValidationError` for the fault that the library judges the best.
    """
    # The stubs ask for a class that exists in them alone; the library takes any class of its
    # interface of a validator, as its documentation says.
    jsonschema.validate(value, schema, cls=_JUDGE)  # pyright: ignore[reportArgumentType] -- the stubs' class


def complaint(name: str, defined: str, value: JsonValue) -> str | None:
    """Returns the judge's complaint of one definition of a schema about a value, or none.

    The definition is read alone, as `definition` gives it, and judged as `validate` judges.
    """
    try:
        validate(value, definition(name, defined))
    except jsonschema.ValidationError as refused:
        return refused.message
    return None
