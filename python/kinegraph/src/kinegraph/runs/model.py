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
        as a value, such as a result, is written. What the model would refuse where it is made is
        refused here too, as pydantic's `ValidationError`: a value set after the model was made,
        which pydantic does not judge, and a number that is not finite inside a JSON value read
        from a text, which pydantic would write as null.
        """
        type(self).model_validate(self.model_dump())
        return self.model_dump_json(exclude_defaults=True)
