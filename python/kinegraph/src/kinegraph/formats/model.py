# SPDX-License-Identifier: Apache-2.0
"""The base of the models that are written from a schema, with their one writer, and their bounds.

`bounds` reads the least and the most that a model states of a field, so that a module that asks
for a number within them, as a worker's `take` and a client's `read` do, reads them from the model
that the schema gives, and writes neither again.
"""

from pydantic import BaseModel, ConfigDict
from pydantic_core import to_json


class Model(BaseModel):
    """A value that a schema states, as a model that the generator writes from the schema.

    It gives the one writer of every such model, `written`. A number that is not finite is refused
    where a model is made, and again where it is written, since JSON writes none.

    Of a model whose schema takes a later word, as those of `describe`, of a problem and of what
    the worker's calls answer do, a word of a set that a later build may add to reads as text, and
    equals this build's member of the set by `==` (versions §2). A case of a union that is not in
    form reads as the union's later case, as a model does not hold a later case's tag to be none of
    this build's: the schema is what refuses it, and of what `settle` and `message` answer, the
    reader of each, which takes the case from `kinegraph.server.verdict_case`. The others, of the
    worker's bodies and of a manifest, whose schemas take no later word, read the words of this
    build alone.
    """

    model_config = ConfigDict(allow_inf_nan=False)

    def written(self) -> str:
        """Returns the model's JSON text, in the form that its schema takes.

        A member that may be left out and holds nothing is left out, a null that was given as a
        value, such as a result, is written, and each member is written by its name in the schema.
        The model is judged again before it is written, as where it is made, and what is written
        is what was judged. So a value set after the model was made, which pydantic does not
        judge, is written as it is read, such as a number given as text; and what the model would
        refuse where it is made is refused here too, as pydantic's `ValidationError`, such as a
        number that is not finite inside a JSON value read from a text, which pydantic would
        write as null.

        A text that UTF-8 does not write, as one that holds half a surrogate, is refused as
        pydantic's `PydanticSerializationError`, and so is such a name in an object. It is `to_json`
        that refuses every name: pydantic's `model_dump_json` writes U+FFFD in place of the half
        in a name at the top of a member that is an object, such as a start's event.
        """
        # The copy holds what was set, unjudged, and the judging that follows says what is wrong.
        judged = type(self).model_validate(self.model_dump(by_alias=True, warnings=False))
        return to_json(judged.model_dump(exclude_defaults=True, by_alias=True)).decode()


class _UnboundedError(TypeError):
    """A field whose model states no whole bounds: a fault of the package's own."""


def bounds(model: type[BaseModel], field: str) -> tuple[int, int]:
    """Returns the least and the most that a field of a model takes, as the model states them.

    Raises:
        _UnboundedError: Where the model states no whole number for either, which is a fault of
            the package's own, found as the module that reads them is imported.

    """
    stated: dict[str, object] = {}
    for held in model.model_fields[field].metadata:
        for bound in ("ge", "le"):
            value: object = getattr(held, bound, None)
            if value is not None:
                stated[bound] = value
    least, most = stated.get("ge"), stated.get("le")
    if not (isinstance(least, int) and isinstance(most, int)):
        why = f"`{model.__name__}.{field}` states no whole least and most, as `ge` and `le`"
        raise _UnboundedError(why)
    return least, most
