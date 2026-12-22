# SPDX-License-Identifier: Apache-2.0
"""The place of a configuration that pydantic's error names, read by walking the model's schema.

The walk reads `pydantic_core`'s core schema along the error's `loc`, which tells a step that
names a place of the configuration from one that names a member of a union. A node, a step or a
member that it does not know ends it at the nearest place above, so a later pydantic-core that
brings a node of a new type makes the place shorter and never wrong, and the pinned cases fail;
no bound on pydantic's version is needed for the place to be right. Below a function that runs
before its schema, which can move or drop what it is given, a place is kept only where the
configuration holds there what pydantic judged; else the walk names the function's own place.
"""

import json
from collections.abc import Sequence

from pydantic import JsonValue
from pydantic_core import CoreSchema, ErrorDetails, SchemaError, SchemaValidator
from pydantic_core.core_schema import CoreConfig, TupleSchema


def place_of(schema: CoreSchema, error: ErrorDetails, given: JsonValue) -> tuple[str | int, ...]:
    """Returns the place of the configuration that an error of its model's names, as its steps.

    It is the place that the error names where the walk takes each step of its `loc`, and the
    nearest place above it where the walk ends before: a key that the model refuses names the
    mapping that holds it, and a key that the model forbids names itself.
    """
    walk = _Walk(given, error)
    node: CoreSchema | None = schema
    while node is not None:
        node = walk.through(node)
    place = tuple(walk.place)
    if walk.reshaped is None or len(place) <= walk.reshaped:
        return place
    judged = place[:-1] if error["type"] == "missing" else place
    depth, value = reached(given, judged)
    return (
        place if depth == len(judged) and _same(value, error["input"]) else place[: walk.reshaped]
    )


def reached(given: JsonValue, steps: Sequence[str | int]) -> tuple[int, JsonValue]:
    """Returns how many of a place's first steps the configuration holds, and the value there."""
    value = given
    for depth, step in enumerate(steps):
        if isinstance(value, list) and isinstance(step, int) and 0 <= step < len(value):
            value = value[step]
            continue
        if not (isinstance(value, dict) and isinstance(step, str) and step in value):
            return depth, value
        value = value[step]
    return len(steps), value


def _same(value: JsonValue, judged: object) -> bool:
    """Returns whether a value of the configuration is, as JSON, what pydantic judged."""
    try:
        return json.dumps(value, sort_keys=True) == json.dumps(judged, sort_keys=True)
    except (TypeError, ValueError):
        return False


class _Walk:
    """A walk along an error's `loc`: the steps left, the place reached and the value there."""

    def __init__(self, given: JsonValue, error: ErrorDetails) -> None:
        self.steps: list[str | int] = list(error["loc"])
        self.place: list[str | int] = []
        self.value: JsonValue = given
        self.forbidden = error["type"] == "extra_forbidden"
        self.definitions: dict[str, CoreSchema] = {}
        # The settings of the model, the dataclass or the typed dictionary that the walk is in.
        self.config: CoreConfig = {}
        # How deep the place was where the walk first passed a function that runs before its
        # schema, if it has.
        self.reshaped: int | None = None

    def through(self, node: CoreSchema) -> CoreSchema | None:
        """Returns the node that the walk goes on to from one, taking the steps that it reads.

        A node's type is told by `if`, since a later pydantic-core can bring one of no line here.
        """
        if node["type"] == "definitions":
            for each in node["definitions"]:
                if "ref" in each:
                    self.definitions[each["ref"]] = each
            return node["schema"]
        if node["type"] == "definition-ref":
            return self.definitions.get(node["schema_ref"])
        if node["type"] == "model" or node["type"] == "dataclass":
            self.config = node.get("config", {})
            return node["schema"]
        if node["type"] == "function-before" or node["type"] == "function-wrap":
            self.reshaped = len(self.place) if self.reshaped is None else self.reshaped
            return node["schema"]
        if (
            node["type"] == "default"
            or node["type"] == "nullable"
            or node["type"] == "function-after"
        ):
            return node["schema"]
        return self._stepped(node) if self.steps else None

    def _stepped(self, node: CoreSchema) -> CoreSchema | None:  # noqa: PLR0911 -- a return for each type of node that takes a step
        """Returns the node that the walk goes on to past the next step, or none where it ends."""
        if node["type"] == "model-fields":
            fields = {
                name: (field["schema"], field.get("validation_alias"))
                for name, field in node["fields"].items()
            }
            return self._field(node.get("extras_schema"), fields)
        if node["type"] == "typed-dict":
            self.config = node.get("config", {})
            fields = {
                name: (field["schema"], field.get("validation_alias"))
                for name, field in node["fields"].items()
            }
            return self._field(None, fields)
        if node["type"] == "dataclass-args":
            fields = {
                field["name"]: (field["schema"], field.get("validation_alias"))
                for field in node["fields"]
            }
            return self._field(None, fields)
        if node["type"] == "list" or node["type"] == "set" or node["type"] == "frozenset":
            return self._item(node.get("items_schema", {"type": "any"}))
        if node["type"] == "tuple":
            return self._item(self._of_tuple(node))
        if node["type"] == "dict":
            if self.steps[1:2] == ["[key]"]:
                return None
            return self._key(self.steps.pop(0), node.get("values_schema", {"type": "any"}))
        if node["type"] == "tagged-union":
            return node["choices"].get(self.steps.pop(0))
        if node["type"] == "union":
            return _member(node["choices"], self.steps.pop(0))
        return None

    def _field(
        self,
        extras: CoreSchema | None,
        fields: dict[str, tuple[CoreSchema, str | list[str | int] | list[list[str | int]] | None]],
    ) -> CoreSchema | None:
        """Returns the schema of the field that the next step names, taking its key as written.

        `loc` names the key that pydantic read, unless the model sets `loc_by_alias` off, where it
        names the field, so the key is then the alias where the configuration holds it under that
        and the model reads by alias. A key that the model forbids is its own place. A field read
        from a path may read a key that no field names, so such a key ends the walk at the object.
        """
        step = self.steps[0]
        by_alias = self.config.get("validate_by_alias", True)
        by_name = self.config.get("validate_by_name", False) or not by_alias
        if self.config.get("loc_by_alias", True):
            read = [schema for _, (schema, alias) in fields.items() if by_alias and alias == step]
            read += [
                schema
                for name, (schema, alias) in fields.items()
                if name == step and (alias is None or by_name)
            ]
            if read:
                self.steps.pop(0)
                return self._key(step, read[0])
        elif step in fields:
            schema, alias = fields[step]
            self.steps.pop(0)
            if by_alias and isinstance(alias, str) and isinstance(self.value, dict):
                return self._key(alias if alias in self.value else step, schema)
            return self._key(step, schema)
        if self.forbidden and self.steps == [step]:
            self._key(self.steps.pop(0), {"type": "any"})
            return None
        if extras is None or any(isinstance(alias, list) for _, alias in fields.values()):
            return None
        return self._key(self.steps.pop(0), extras)

    def _item(self, schema: CoreSchema | None) -> CoreSchema | None:
        """Returns the schema of the item that the next step indexes, taking its index."""
        step = self.steps[0]
        if not isinstance(step, int) or schema is None:
            return None
        self.steps.pop(0)
        self.place.append(step)
        within = isinstance(self.value, list) and 0 <= step < len(self.value)
        self.value = self.value[step] if isinstance(self.value, list) and within else None
        return schema

    def _of_tuple(self, node: TupleSchema) -> CoreSchema | None:
        """Returns the schema of the tuple's item that the next step indexes, where one is said.

        pydantic-core counts an item after the items of any count by its place among the schemas,
        not in the tuple, so such a step says no item.
        """
        step, items = self.steps[0], node["items_schema"]
        variadic = node.get("variadic_item_index")
        if not isinstance(step, int) or step < 0:
            return None
        if variadic is None or step < variadic:
            return items[step] if step < len(items) else None
        return items[variadic] if variadic == len(items) - 1 else None

    def _key(self, key: str | int, schema: CoreSchema) -> CoreSchema:
        """Takes the step of a member's key, and returns the schema of its value."""
        self.place.append(key)
        self.value = self.value.get(str(key)) if isinstance(self.value, dict) else None
        return schema


def _member(
    choices: list[CoreSchema | tuple[CoreSchema, str]], label: str | int
) -> CoreSchema | None:
    """Returns the one member of a union that pydantic labels as a step does, or none.

    A member that cannot be built alone, as one that reads a definition held elsewhere, has no
    label to be read, so no member is said.
    """
    labelled: list[CoreSchema] = []
    for choice in choices:
        member, said = choice if isinstance(choice, tuple) else (choice, None)
        if said is None:
            try:
                said = SchemaValidator(member).title
            except SchemaError:
                return None
        if said == label:
            labelled.append(member)
    return labelled[0] if len(labelled) == 1 else None
