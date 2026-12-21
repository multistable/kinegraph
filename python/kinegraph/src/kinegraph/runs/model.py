# SPDX-License-Identifier: Apache-2.0
"""The base of the models of the worker's calls, with their one writer."""

from pydantic import BaseModel, ConfigDict


class Model(BaseModel):
    """A body or a reply of the worker's calls.

    A number that is not finite is refused where a model is made, and again where it is written,
    since JSON writes none.
    """

    model_config = ConfigDict(allow_inf_nan=False)

    def written(self) -> str:
        """Returns the model's JSON text, in the form that its schema takes.

        A member that may be left out and holds nothing is left out, and a null that was given
        as a value, such as a result, is written. The model is judged again before it is written,
        as where it is made, and what is written is what was judged. So a value set after the
        model was made, which pydantic does not judge, is written as it is read, such as a number
        given as text; and what the model would refuse where it is made is refused here too, as
        pydantic's `ValidationError`, such as a number that is not finite inside a JSON value read
        from a text, which pydantic would write as null.
        """
        # The copy holds what was set, unjudged, and the judging that follows says what is wrong.
        judged = type(self).model_validate(self.model_dump(warnings=False))
        return judged.model_dump_json(exclude_defaults=True)
