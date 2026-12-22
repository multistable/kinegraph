# SPDX-License-Identifier: Apache-2.0
"""The place of a configuration that pydantic's error names, as the walk of its schema reads it."""

import json
from dataclasses import dataclass
from typing import Annotated, Literal

import pytest
from pydantic import (
    AfterValidator,
    AliasPath,
    BaseModel,
    BeforeValidator,
    ConfigDict,
    Field,
    JsonValue,
    ValidationError,
    ValidatorFunctionWrapHandler,
    WrapValidator,
    field_validator,
)
from pydantic_core import CoreSchema, SchemaValidator, core_schema
from typing_extensions import TypedDict

from kinegraph.placed import place_of


class Pair(BaseModel):
    """A pair of counts."""

    first: int
    """The first."""


class Lone(BaseModel):
    """A count alone."""

    only: int
    """The count."""


class Tree(BaseModel):
    """A count with the trees under it, which reads itself by a reference."""

    count: int
    """The count."""
    under: list["Tree"] = Field(default_factory=list["Tree"])
    """The trees under it."""


class Sheet(BaseModel):
    """A sheet of a page."""

    page: int
    """Its page."""


class Elsewhere:
    """A namespace that holds models of the names of others."""

    class Tree(BaseModel):
        """Counts, under the name of the tree of counts."""

        count: list[int]
        """The counts."""

    class Sheet(BaseModel):
        """Sheets of pages, under the name of a sheet of a page."""

        pages: list[int]
        """Their pages."""


class Counts(TypedDict):
    """Counts, read as a typed dictionary."""

    count: int


@dataclass
class Counted:
    """A count, read as a dataclass."""

    count: int


class Email(BaseModel):
    """A notice sent by email."""

    type: Literal["email"]
    """The way that the notice is sent."""
    sent: list[int]
    """When it was sent."""


class Sms(BaseModel):
    """A notice sent by text message."""

    type: Literal["sms"]
    """The way that the notice is sent."""


def _same(value: object) -> object:
    """Gives back what it is given."""
    return value


def _no_blanks(value: JsonValue) -> JsonValue:
    """Drops the empty texts of a list, which moves each text after one."""
    return [each for each in value if each != ""] if isinstance(value, list) else value


def _reversed(value: JsonValue, read: ValidatorFunctionWrapHandler) -> object:
    """Reads a list in the reverse of its order, which moves each item but one in the middle."""
    return read(value[::-1] if isinstance(value, list) else value)


def _key(value: str) -> str:
    """Refuses a text that does not open with `k-`."""
    if not value.startswith("k-"):
        msg = "no key"
        raise ValueError(msg)
    return value


def _number(line: JsonValue) -> int:
    """Returns the number of a line as given, or 0 where it has none."""
    number = line.get("n") if isinstance(line, dict) else None
    return number if isinstance(number, int) else 0


class Line(BaseModel):
    """A line of an order."""

    n: int
    """Its number."""
    cents: int
    """Its amount."""


class Shapes(BaseModel):
    """A configuration of a field of each shape that the walk reads."""

    model_config = ConfigDict(extra="forbid", validate_by_name=True)

    count: int = 0
    """A count."""
    aka: int = Field(default=0, alias="Aka")
    """A count read under another key."""
    pathed: int = Field(default=0, validation_alias=AliasPath("deep", 0))
    """A count read from a path."""
    many: list[int] = Field(default_factory=list[int])
    """Counts in a list."""
    distinct: set[int] = Field(default_factory=set[int])
    """Counts in a set."""
    frozen: frozenset[int] = Field(default_factory=frozenset[int])
    """Counts in a frozen set."""
    pair: tuple[int, str] = (0, "")
    """A count and a text."""
    run: tuple[int, ...] = ()
    """Counts in a tuple of any length."""
    by_name: dict[int, int] = Field(default_factory=dict[int, int])
    """Counts by a number."""
    either: Pair | Lone | None = None
    """One of two shapes."""
    tree: Tree | None = None
    """A tree of counts."""
    tree_or_count: Tree | int = 0
    """A tree of counts, or a count."""
    sheets: Sheet | Elsewhere.Sheet | None = None
    """A sheet, or sheets under the same name, each built alone."""
    keys: Annotated[list[Annotated[str, AfterValidator(_key)]], BeforeValidator(_no_blanks)] = (
        Field(default_factory=list[str])
    )
    """Keys, of which empty texts are dropped before each is read."""
    lines: list[Line] = Field(default_factory=list[Line])
    """Lines, read in the order of their numbers."""
    backwards: Annotated[list[int], WrapValidator(_reversed)] = Field(default_factory=list[int])
    """Counts, read from the last."""
    trees: Tree | Elsewhere.Tree | None = None
    """A tree of counts, or counts under the same name."""
    counts: Counts | None = None
    """Counts in a typed dictionary."""
    counted: Counted | None = None
    """A count in a dataclass."""
    notice: Annotated[Email | Sms, Field(discriminator="type")] | None = None
    """How the buyer is told."""
    before: Annotated[list[int], BeforeValidator(_same)] = Field(default_factory=list[int])
    """Counts read after a function before."""
    after: Annotated[list[int], AfterValidator(_same)] = Field(default_factory=list[int])
    """Counts read before a function after."""
    wrapped: Annotated[list[int], WrapValidator(lambda value, read: read(value))] = Field(
        default_factory=list[int]
    )
    """Counts read inside a function around them."""

    @field_validator("lines", mode="before")
    @classmethod
    def _ordered(cls, value: JsonValue) -> JsonValue:
        """Sorts the lines by their numbers, which moves a line given out of its order."""
        if not isinstance(value, list):
            return value
        return sorted(value, key=_number)


class Located(BaseModel):
    """A count read under another key, where pydantic names the field and not the key."""

    model_config = ConfigDict(loc_by_alias=False)

    cents: int = Field(alias="amount")
    """The count, read under `amount`."""


class Crossed(BaseModel):
    """Two fields, each read under the name of the other."""

    model_config = ConfigDict(validate_by_name=True)

    limit: str = Field(alias="cap")
    """A text, read under `cap`."""
    cap: list[int] = Field(alias="limit")
    """Counts, read under `limit`."""


class ByName(BaseModel):
    """A count with another key that the model does not read under."""

    model_config = ConfigDict(validate_by_alias=False, validate_by_name=True)

    cents: int = Field(alias="amount")
    """The count, read under its name alone."""


class Open(BaseModel):
    """A configuration that takes other counts under keys of their own."""

    model_config = ConfigDict(extra="allow")

    __pydantic_extra__: dict[str, int] = Field(init=False)  # pyright: ignore[reportIncompatibleVariableOverride] -- how pydantic types its extras


class OpenPathed(BaseModel):
    """A configuration that takes other counts under keys of their own, and one from a path."""

    model_config = ConfigDict(extra="allow")

    __pydantic_extra__: dict[str, int] = Field(init=False)  # pyright: ignore[reportIncompatibleVariableOverride] -- how pydantic types its extras
    pathed: list[int] = Field(default_factory=list[int], validation_alias=AliasPath("deep", "in"))
    """Counts read from a path."""


def placed(schema: CoreSchema, given: JsonValue) -> str:
    """Returns the place of the first fault of a configuration, as a JSON Pointer."""
    with pytest.raises(ValidationError) as raised:
        SchemaValidator(schema).validate_json(json.dumps(given))
    return "".join(f"/{step}" for step in place_of(schema, raised.value.errors()[0], given))


@pytest.mark.parametrize(
    ("given", "at"),
    [
        pytest.param({"count": "x"}, "/count", id="a-models-field"),
        pytest.param({"Aka": "x"}, "/Aka", id="a-field-read-under-its-alias"),
        pytest.param({"aka": "x"}, "/aka", id="a-field-read-under-its-name"),
        pytest.param({"deep": ["x"]}, "", id="a-field-read-from-a-path-ends-the-walk"),
        pytest.param({"other": 1}, "/other", id="a-key-that-the-model-forbids"),
        pytest.param({"many": [1, "x"]}, "/many/1", id="a-lists-item"),
        pytest.param({"distinct": [1, "x"]}, "/distinct/1", id="a-sets-item"),
        pytest.param({"pair": [1, 2]}, "/pair/1", id="a-tuples-item"),
        pytest.param({"frozen": [1, "x"]}, "/frozen/1", id="a-frozen-sets-item"),
        pytest.param({"run": [1, 2, "x"]}, "/run/2", id="an-item-of-a-tuple-of-any-length"),
        pytest.param({"by_name": {"1": "x"}}, "/by_name/1", id="a-dicts-value"),
        pytest.param({"by_name": {"x": 1}}, "/by_name", id="a-dicts-key-names-the-dict"),
        pytest.param({"either": {"first": "x"}}, "/either/first", id="a-unions-member"),
        pytest.param(
            {"tree": {"count": 1, "under": [{"count": "x"}]}},
            "/tree/under/0/count",
            id="a-reference",
        ),
        pytest.param(
            {"tree_or_count": {"count": "x"}}, "/tree_or_count", id="a-member-not-built-alone"
        ),
        pytest.param(
            {"trees": {"count": ["x"]}}, "/trees", id="a-member-not-built-alone-of-anothers-name"
        ),
        pytest.param({"counts": {"count": "x"}}, "/counts/count", id="a-typed-dictionarys-field"),
        pytest.param({"counted": {"count": "x"}}, "/counted/count", id="a-dataclasss-field"),
        pytest.param(
            {"notice": {"type": "email", "sent": ["x"]}}, "/notice/sent/0", id="a-tagged-member"
        ),
        pytest.param({"notice": {"type": "fax"}}, "/notice", id="a-tag-that-no-member-has"),
        pytest.param({"before": ["x"]}, "/before/0", id="after-a-function-before"),
        pytest.param({"after": ["x"]}, "/after/0", id="before-a-function-after"),
        pytest.param({"wrapped": ["x"]}, "/wrapped/0", id="inside-a-function-around"),
        pytest.param({"sheets": {"pages": ["x"]}}, "/sheets", id="two-members-of-one-name"),
        pytest.param({"keys": ["", "nope"]}, "/keys", id="after-a-function-that-drops-an-item"),
        pytest.param(
            {"lines": [{"n": 2, "cents": 5}, {"n": 1, "cents": "x"}]},
            "/lines",
            id="after-a-function-that-moves-an-item",
        ),
        pytest.param({"backwards": [1, "x"]}, "/backwards", id="inside-a-function-that-moves"),
        pytest.param(
            {"lines": [{"n": 1}]}, "/lines/0/cents", id="missing-after-a-function-that-moves-none"
        ),
    ],
)
def test_a_fault_is_placed_where_the_schema_says_its_steps_go(given: JsonValue, at: str) -> None:
    """Each step of an error's `loc` that names a place is taken, and each label is passed over.

    Scenario: a configuration with a fault is read as JSON, as the worker reads it, by a model of
    a field of each shape that the walk reads, and the place of the fault is read from the
    model's core schema.

    Expected behavior:
    - the place is the fault's own, under the key that the configuration wrote, or the nearest
      place above it where the walk cannot say a step: a field read from a path, a key that a
      dictionary refuses, a member that cannot be built on its own, whatever the others' names,
      two members of one name, and a tag that no member has;
    - below a function that runs before its schema, or around it, and drops or moves an item, the
      place is the function's own, since the item that pydantic names is not the one given
      there; where the function moves nothing, the place is the fault's own.
    """
    assert placed(Shapes.__pydantic_core_schema__, given) == at


@pytest.mark.parametrize(
    ("model", "given", "at"),
    [
        pytest.param(
            Located, {"amount": "x"}, "/amount", id="a-key-where-pydantic-names-the-field"
        ),
        pytest.param(Crossed, {"limit": ["x"], "cap": "s"}, "/limit/0", id="two-crossed-keys"),
        pytest.param(ByName, {"amount": 5, "cents": "x"}, "/cents", id="a-key-not-read-by-alias"),
    ],
)
def test_a_field_is_named_under_the_key_that_pydantic_read(
    model: type[BaseModel], given: JsonValue, at: str
) -> None:
    """A field is named under the key that the model read, never one that it did not.

    Scenario: three models read a field under an alias: one where pydantic names the field and
    not the key; one where each of two fields is read under the name of the other; and one that
    reads by name alone, given both the alias and the name.

    Expected behavior:
    - the place is the key that the configuration wrote and the model read: the alias, the
      alias of the field whose counts are refused, and the name.
    """
    assert placed(model.__pydantic_core_schema__, given) == at


def test_a_key_that_extras_read_is_a_place() -> None:
    """A model that takes other keys reads each by its extras' schema, at the key.

    Scenario: a model that takes counts under keys of their own is given a text under one; and
    one that takes such counts beside a field read from a path is given a text in that path.

    Expected behavior:
    - the place is the key;
    - where a field is read from a path, whose first key no field names, the place is the
      object, since the key may be the path's and not an extra one.
    """
    assert placed(Open.__pydantic_core_schema__, {"other": "x"}) == "/other"
    assert placed(OpenPathed.__pydantic_core_schema__, {"deep": {"in": [1, "x"]}}) == ""


def test_a_union_member_is_found_by_its_own_label() -> None:
    """A member of a union that carries its own label is the one whose label `loc` says.

    Scenario: a union of a list of counts labelled `many` and of a text labelled `text` is given
    a list holding a text.

    Expected behavior:
    - the place is the list's item, past the label.
    """
    schema = core_schema.typed_dict_schema(
        {
            "x": core_schema.typed_dict_field(
                core_schema.union_schema(
                    [
                        (core_schema.list_schema(core_schema.int_schema()), "many"),
                        (core_schema.str_schema(), "text"),
                    ]
                )
            )
        }
    )
    with pytest.raises(ValidationError) as raised:
        SchemaValidator(schema).validate_json('{"x": ["a"]}')
    many = next(error for error in raised.value.errors() if "many" in error["loc"])

    assert place_of(schema, many, {"x": ["a"]}) == ("x", 0)


def test_an_item_after_a_tuples_items_of_any_count_ends_the_walk_at_the_tuple() -> None:
    """A tuple's item after its items of any count is placed at the tuple, which holds it.

    Scenario: a tuple of a count, counts of any number and a list of counts last, which pydantic's
    core states and no Python type does, is given four items whose last list holds a text;
    pydantic-core indexes that list as the third, where the tuple holds it fourth.

    Expected behavior:
    - the place is the tuple, and not the third item, which is beside the fault.
    """
    schema = core_schema.tuple_schema(
        [
            core_schema.int_schema(),
            core_schema.int_schema(),
            core_schema.list_schema(core_schema.int_schema()),
        ],
        variadic_item_index=1,
    )

    assert placed(schema, [1, 2, 3, ["x"]]) == ""


def test_a_node_that_the_walk_does_not_know_ends_it_at_the_place_above() -> None:
    """A node of a type that the walk does not know ends it, and no step past it is taken.

    Scenario: the schema of a list of counts under a key is read where its list is wrapped in a
    node of a type that the walk does not know, as a later pydantic-core may bring, and a count is
    a text.

    Expected behavior:
    - the place is the key, above the item that is at fault.
    """
    known = core_schema.typed_dict_schema(
        {"x": core_schema.typed_dict_field(core_schema.list_schema(core_schema.int_schema()))}
    )
    with pytest.raises(ValidationError) as raised:
        SchemaValidator(known).validate_json('{"x": ["a"]}')
    later = {
        "type": "typed-dict",
        "fields": {
            "x": {
                "type": "typed-dict-field",
                "schema": {"type": "a-later-node", "schema": known["fields"]["x"]["schema"]},
            }
        },
    }

    assert place_of(known, raised.value.errors()[0], {"x": ["a"]}) == ("x", 0)
    assert place_of(later, raised.value.errors()[0], {"x": ["a"]}) == ("x",)  # pyright: ignore[reportArgumentType] -- a node of no type that pydantic-core states
