# SPDX-License-Identifier: Apache-2.0
"""The place of a configuration that pydantic's error names, as the walk of its schema reads it."""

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
    WrapValidator,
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


class Elsewhere:
    """A namespace that holds a model of the name of another."""

    class Tree(BaseModel):
        """Counts, under the name of the tree of counts."""

        count: list[int]
        """The counts."""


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


class Open(BaseModel):
    """A configuration that takes other counts under keys of their own."""

    model_config = ConfigDict(extra="allow")

    __pydantic_extra__: dict[str, int] = Field(init=False)  # pyright: ignore[reportIncompatibleVariableOverride] -- how pydantic types its extras


def placed(schema: CoreSchema, given: JsonValue) -> str:
    """Returns the place of the first fault of a configuration, as a JSON Pointer."""
    with pytest.raises(ValidationError) as raised:
        SchemaValidator(schema).validate_python(given)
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
    ],
)
def test_a_fault_is_placed_where_the_schema_says_its_steps_go(given: JsonValue, at: str) -> None:
    """Each step of an error's `loc` that names a place is taken, and each label is passed over.

    Scenario: a configuration with a fault is read by a model of a field of each shape that the
    walk reads, and the place of the fault is read from the model's core schema.

    Expected behavior:
    - the place is the fault's own, under the key that the configuration wrote, or the nearest
      place above it where the walk cannot say a step: a field read from a path, a key that a
      dictionary refuses, a member that cannot be built on its own, whatever the others' names,
      and a tag that no member has.
    """
    assert placed(Shapes.__pydantic_core_schema__, given) == at


def test_a_key_that_extras_read_is_a_place() -> None:
    """A model that takes other keys reads each by its extras' schema, at the key.

    Scenario: a model that takes counts under keys of their own is given a text under one.

    Expected behavior:
    - the place is the key.
    """
    assert placed(Open.__pydantic_core_schema__, {"other": "x"}) == "/other"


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
        SchemaValidator(schema).validate_python({"x": ["a"]})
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
        SchemaValidator(known).validate_python({"x": ["a"]})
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
