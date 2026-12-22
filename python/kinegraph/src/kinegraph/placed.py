# SPDX-License-Identifier: Apache-2.0
"""The place of a configuration that pydantic's error names, read by walking the model's schema.

The walk reads `pydantic_core`'s core schema along the error's `loc`, which tells a step that
names a place of the configuration from one that names a member of a union. A node, a step or a
member that it does not know ends it at the nearest place above, so a later pydantic-core that
brings a node of a new type makes the place shorter and never wrong, and the pinned cases fail.
"""

from pydantic import JsonValue
from pydantic_core import CoreSchema, ErrorDetails, SchemaError, SchemaValidator
from pydantic_core.core_schema import TupleSchema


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
    return tuple(walk.place)


class _Walk:
    """A walk along an error's `loc`: the steps left, the place reached and the value there."""

    def __init__(self, given: JsonValue, error: ErrorDetails) -> None:
        self.steps: list[str | int] = list(error["loc"])
        self.place: list[str | int] = []
        self.value: JsonValue = given
        self.forbidden = error["type"] == "extra_forbidden"
        self.definitions: dict[str, CoreSchema] = {}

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
        if (
            node["type"] == "model"
            or node["type"] == "dataclass"
            or node["type"] == "default"
            or node["type"] == "nullable"
            or node["type"] == "function-before"
            or node["type"] == "function-after"
            or node["type"] == "function-wrap"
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

        A key that the model forbids is its own place. A field read from a path may read a key
        that no field names, so where the model has one, such a key ends the walk at the object.
        """
        step = self.steps[0]
        for name, (schema, alias) in fields.items():
            if not isinstance(alias, list) and step in {name, alias}:
                self.steps.pop(0)
                held = self.value if isinstance(self.value, dict) else {}
                written = next(
                    (key for key in (alias, name) if key is not None and key in held), step
                )
                return self._key(written, schema)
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
