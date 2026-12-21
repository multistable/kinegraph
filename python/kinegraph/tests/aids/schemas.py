# SPDX-License-Identifier: Apache-2.0
"""The schemas that the tests judge a value by, and their judge, which judges as the engine does.

The schema library finds a `pattern` with Python's `re.search`, whose `$` is also found before a
final line feed. The engine finds one with the `regex` crate, whose `$` is found at the text's end
alone, and so do the models, as pydantic reads a pattern with that crate. So the judge here finds
a pattern as pydantic does, and judges each other keyword as the library does.
"""

import json
from collections.abc import Iterator, Mapping
from functools import cache
from pathlib import Path
from typing import Annotated

import jsonschema
import jsonschema.validators
from jsonschema.exceptions import best_match
from jsonschema.protocols import Validator
from pydantic import JsonValue, StringConstraints, TypeAdapter, ValidationError

# The folder of the schemas.
SCHEMAS = Path(__file__).parents[4] / "contracts/schemas"


def schema(name: str) -> dict[str, JsonValue]:
    """Returns the schema of `contracts/schemas/` that is named, such as `worker.v1.json`."""
    return json.loads((SCHEMAS / name).read_text("utf-8"))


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


# The library leaves `extend` untyped, and says that it makes a validator's class.
_JUDGE: type[Validator] = jsonschema.validators.extend(  # pyright: ignore[reportUnknownMemberType, reportUnknownVariableType] -- untyped
    jsonschema.Draft202012Validator, {"pattern": _pattern}
)


def validate(value: object, schema: Mapping[str, object]) -> None:
    """Judges a value by a schema as the library does, and each pattern as the engine does.

    As `jsonschema.validate` does, it refuses a schema that its dialect refuses, and raises the
    library's `ValidationError` for the fault that the library judges the best.
    """
    _JUDGE.check_schema(schema)
    refused = best_match(_JUDGE(schema).iter_errors(value))
    if refused is not None:
        raise refused
