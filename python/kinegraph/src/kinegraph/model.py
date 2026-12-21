# SPDX-License-Identifier: Apache-2.0
"""The base of the models that are written from a schema, with their one writer."""

from pydantic import BaseModel, ConfigDict


class Model(BaseModel):
    """A value that a schema states, which the package writes or reads.

    It writes a body of the worker's calls or a manifest, and reads a problem, and its tests read
    the answer of `describe`. A number that is not finite is refused where a model is made,
    and again where it is written, since JSON writes none.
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
        """
        # The copy holds what was set, unjudged, and the judging that follows says what is wrong.
        judged = type(self).model_validate(self.model_dump(by_alias=True, warnings=False))
        return judged.model_dump_json(exclude_defaults=True, by_alias=True)
