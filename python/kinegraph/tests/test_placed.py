# SPDX-License-Identifier: Apache-2.0
"""The place of a configuration that pydantic's error names, as the walk of its schema reads it."""

import json
from dataclasses import dataclass
from typing import Annotated, Literal, Self

import pytest
from pydantic import (
    AfterValidator,
    AliasPath,
    BaseModel,
    BeforeValidator,
    ConfigDict,
    Field,
    JsonValue,
    PositiveInt,
    TypeAdapter,
    ValidationError,
    ValidationInfo,
    WrapValidator,
    field_validator,
    model_validator,
)
from pydantic.dataclasses import dataclass as pydantic_dataclass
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


def _limit(line: JsonValue) -> int:
    """Returns the limit of a line as given, or 0 where it has none."""
    limit = line.get("limit") if isinstance(line, dict) else None
    return limit if isinstance(limit, int) else 0


def _descending(counts: list[int]) -> list[int]:
    """Reads counts again from the greatest, as positive, which lets out a refusal of its own."""
    return TypeAdapter(list[PositiveInt]).validate_python(sorted(counts, reverse=True))


class Checked(BaseModel):
    """An amount, whose model is checked again once it is read."""

    cents: int = 0
    """The amount."""

    @model_validator(mode="after")
    def _checked(self) -> Self:
        """Gives back the model as it was read."""
        return self


class Line(BaseModel):
    """A line of an order, whose amount is within its limit."""

    limit: int
    """The most that it may amount to."""
    cents: int
    """Its amount."""

    @field_validator("cents")
    @classmethod
    def _within(cls, value: int, info: ValidationInfo) -> int:
        """Refuses an amount over the line's limit."""
        if value > info.data.get("limit", value):
            msg = "over the limit"
            raise ValueError(msg)
        return value


class Swapped(BaseModel):
    """An amount and a note, whose own `__init__` reads each under the other's key."""

    cents: int = 0
    """The amount, given under `note`."""
    note: str = ""
    """The note, given under `cents`."""

    def __init__(self, **given: JsonValue) -> None:
        """Reads the amount under `note` and the note under `cents`."""
        given["cents"], given["note"] = given.get("note", 0), given.get("cents", "")
        super().__init__(**given)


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
    lines: list[Line] = Field(default_factory=list[Line])
    """Lines, read in the order of their limits."""
    trees: Tree | Elsewhere.Tree | None = None
    """A tree of counts, or counts under the same name."""
    counts: Counts | None = None
    """Counts in a typed dictionary."""
    counted: Counted | None = None
    """A count in a dataclass."""
    notice: Annotated[Email | Sms, Field(discriminator="type")] | None = None
    """How the buyer is told."""
    after: Annotated[list[int], AfterValidator(_descending)] = Field(default_factory=list[int])
    """Counts read before a function after, which judges them again."""
    checked: Checked | None = None
    """An amount in a model that a function after it checks again."""
    wrapped: Annotated[list[int], WrapValidator(lambda value, read: read(value))] = Field(
        default_factory=list[int]
    )
    """Counts read inside a function around them."""
    told: Annotated[str, BeforeValidator(lambda value: value)] = ""
    """A text read after a function before."""

    @field_validator("lines", mode="before")
    @classmethod
    def _ordered(cls, value: JsonValue) -> JsonValue:
        """Sorts the lines by their limits, which moves a line given out of its order."""
        if not isinstance(value, list):
            return value
        return sorted(value, key=_limit)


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


class OpenPathed(BaseModel):
    """A configuration that takes other counts under keys of their own, and one from a path."""

    model_config = ConfigDict(extra="allow")

    __pydantic_extra__: dict[str, int] = Field(init=False)  # pyright: ignore[reportIncompatibleVariableOverride] -- how pydantic types its extras
    pathed: list[int] = Field(default_factory=list[int], validation_alias=AliasPath("deep", "in"))
    """Counts read from a path."""


class Spare(BaseModel):
    """Counts under keys of their own, beside a count read under another key."""

    model_config = ConfigDict(extra="allow")

    __pydantic_extra__: dict[str, list[int]] = Field(init=False)  # pyright: ignore[reportIncompatibleVariableOverride] -- how pydantic types its extras
    cents: int = Field(default=0, alias="amount")
    """A count, read under `amount` alone."""


class Located(BaseModel):
    """A count read under another key, where pydantic names the field and not the key."""

    model_config = ConfigDict(loc_by_alias=False, extra="forbid")

    cents: int = Field(alias="amount")
    """The count, read under `amount`."""


@pydantic_dataclass(config=ConfigDict(loc_by_alias=False, validate_by_name=True))
class CrossedLocated:
    """Two fields, each read under the name of the other, in a dataclass that names them."""

    limit: str = Field(alias="cap")
    cap: list[int] = Field(alias="limit")


class Ledger(TypedDict):
    """Two fields, each read under the name of the other, in a typed dictionary that names them."""

    __pydantic_config__ = ConfigDict(loc_by_alias=False, validate_by_name=True)  # pyright: ignore[reportGeneralTypeIssues] -- how pydantic reads a typed dictionary's settings
    limit: Annotated[str, Field(alias="cap")]
    cap: Annotated[list[int], Field(alias="limit")]


class Keyed(BaseModel):
    """Models that read fields under keys other than their names."""

    crossed_read: Crossed | None = None
    """Two fields, each read under the name of the other."""
    by_name: ByName | None = None
    """A count read under its name alone."""
    located: Located | None = None
    """A count read under another key."""
    crossed: CrossedLocated | None = None
    """Two fields, each read under the name of the other."""
    ledger: Ledger | None = None
    """The same, in a typed dictionary."""
    swapped: Swapped | None = None
    """An amount and a note that the model's own `__init__` reads."""


def placed(schema: CoreSchema, given: JsonValue) -> str:
    """Returns the place of the first fault of a configuration, as a JSON Pointer.

    Each step is escaped as a JSON Pointer escapes it (RFC 6901), as a violation writes it.
    """
    with pytest.raises(ValidationError) as raised:
        SchemaValidator(schema).validate_json(json.dumps(given))
    steps = place_of(schema, raised.value.errors()[0], given)
    return "".join("/" + str(step).replace("~", "~0").replace("/", "~1") for step in steps)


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
        pytest.param({"told": 5}, "/told", id="a-function-before-a-text"),
        pytest.param({"after": ["x"]}, "/after", id="a-function-after-a-list"),
        pytest.param({"after": [-1, 5]}, "/after", id="a-function-after-that-judges-again"),
        pytest.param({"checked": {"cents": "x"}}, "/checked", id="a-function-after-a-model"),
        pytest.param({"wrapped": ["x"]}, "/wrapped", id="a-function-around-a-list"),
        pytest.param({"sheets": {"pages": ["x"]}}, "/sheets", id="two-members-of-one-name"),
        pytest.param(
            {"lines": [{"limit": 10, "cents": 5}, {"limit": 1, "cents": 5}]},
            "/lines",
            id="a-function-before-that-moves-items-of-equal-amounts",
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
    - wherever a kind's own code runs, a function before, around or after a schema, the place is
      that code's own: code that runs first can move or drop what it is given, even where an item
      moved holds an amount equal to the one refused, and code that runs after can refuse under
      the place by a judgment of its own, so nothing says whose refusal `loc` tells; the place is
      exact for a text, the list's above an item, and the model's above a member.
    """
    assert placed(Shapes.__pydantic_core_schema__, given) == at


@pytest.mark.parametrize(
    ("model", "given", "at"),
    [
        pytest.param(
            Keyed,
            {"crossed_read": {"limit": ["x"], "cap": "s"}},
            "/crossed_read/limit/0",
            id="two-crossed-keys-read",
        ),
        pytest.param(
            Keyed, {"by_name": {"amount": 5, "cents": "x"}}, "/by_name/cents", id="by-name-alone"
        ),
        pytest.param(Swapped, {"note": "x"}, "", id="a-models-own-init"),
        pytest.param(Keyed, {"swapped": {"note": "x"}}, "/swapped", id="a-models-own-init-within"),
        pytest.param(Keyed, {"located": {}}, "/located", id="a-missing-member"),
        pytest.param(Keyed, {"located": {"amount": "x"}}, "/located", id="a-value-under-the-alias"),
        pytest.param(
            Keyed, {"located": {"amount": 5, "cents": 5}}, "/located", id="a-forbidden-key"
        ),
        pytest.param(
            Keyed, {"crossed": {"cap": "s", "limit": ["x"]}}, "/crossed", id="two-crossed-keys"
        ),
        pytest.param(
            Keyed, {"ledger": {"cap": "s", "limit": ["x"]}}, "/ledger", id="a-typed-dictionarys-own"
        ),
    ],
)
def test_a_field_is_named_under_the_key_read_or_at_its_model_where_none_says_it(
    model: type[BaseModel], given: JsonValue, at: str
) -> None:
    """A field is named under the key that its model read, or the model is the fault's place.

    Scenario: models read fields under other keys: one where each of two fields is read under
    the name of the other; one that reads by name alone, given both the alias and the name; one
    whose `__init__` reads the amount under `note`, at the root and inside another; and a model, a
    dataclass and a typed dictionary that set `loc_by_alias` off, so that `loc` names a field and
    not the key read, given a member missing, a wrong value under an alias, a key that the model
    forbids beside the alias, and a wrong value under a key that names another field.

    Expected behavior:
    - the place is the key that the model read, never one that it did not;
    - where a model's own `__init__` runs first, or `loc` names fields, the place is the
      model's own, since the walk does not guess which key was read.
    """
    assert placed(model.__pydantic_core_schema__, given) == at


def test_a_key_that_extras_read_is_a_place() -> None:
    """A model that takes other keys reads each by its extras' schema, at the key.

    Scenario: a model that takes lists of counts under keys of their own, beside a field read
    under an alias alone, is given a text in a list under another key, under a key that holds `/`
    and `~`, and under the field's name; and one that takes counts beside a field read from a path
    is given a text in that path.

    Expected behavior:
    - the place is the key, and the item where the extras read one, even under a field's name
      that the model does not read, the key escaped as a JSON Pointer escapes it;
    - where a field is read from a path, whose first key no field names, the place is the
      object, since the key may be the path's and not an extra one.
    """
    assert placed(Spare.__pydantic_core_schema__, {"other": ["x"]}) == "/other/0"
    assert placed(Spare.__pydantic_core_schema__, {"a/b~c": ["x"]}) == "/a~1b~0c/0"
    assert placed(Spare.__pydantic_core_schema__, {"cents": ["x"]}) == "/cents/0"
    assert placed(OpenPathed.__pydantic_core_schema__, {"deep": {"in": [1, "x"]}}) == ""


def test_a_union_member_is_found_by_its_own_label() -> None:
    """A member of a union that carries its own label is the one whose label `loc` says.

    Scenario: a union of a list of counts labelled `many` and of a text labelled `text` is given
    a list holding a text.

    Expected behavior:
    - the place is the list's item, past the label.
    """
    many = core_schema.list_schema(core_schema.int_schema())
    labelled = core_schema.union_schema([(many, "many"), (core_schema.str_schema(), "text")])
    schema = core_schema.typed_dict_schema({"x": core_schema.typed_dict_field(labelled)})

    assert placed(schema, {"x": ["a"]}) == "/x/0"


def test_an_item_after_a_tuples_items_of_any_count_ends_the_walk_at_the_tuple() -> None:
    """A tuple's item after its items of any count is placed at the tuple, which holds it.

    Scenario: a tuple of a count, counts of any number and a list of counts last, which pydantic's
    core states and no Python type does, is given four items whose last list holds a text;
    pydantic-core indexes that list as the third, where the tuple holds it fourth.

    Expected behavior:
    - the place is the tuple, and not the third item, which is beside the fault.
    """
    count = core_schema.int_schema()
    schema = core_schema.tuple_schema(
        [count, count, core_schema.list_schema(count)], variadic_item_index=1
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
    wrapped = {"type": "a-later-node", "schema": known["fields"]["x"]["schema"]}
    later = {"type": "typed-dict", "fields": {"x": {"type": "typed-dict-field", "schema": wrapped}}}

    assert place_of(known, raised.value.errors()[0], {"x": ["a"]}) == ("x", 0)
    assert place_of(later, raised.value.errors()[0], {"x": ["a"]}) == ("x",)  # pyright: ignore[reportArgumentType] -- a node of no type that pydantic-core states
