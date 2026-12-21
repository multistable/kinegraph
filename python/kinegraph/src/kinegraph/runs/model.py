# SPDX-License-Identifier: Apache-2.0
"""The base of the models of the worker's calls, with their one writer."""

from pydantic import BaseModel, ConfigDict


class Model(BaseModel):
    """A body or a reply of the worker's calls.

    A number that is not finite is refused where a model is made, since JSON writes none.
    """

    model_config = ConfigDict(allow_inf_nan=False)

    def written(self) -> str:
        """Returns the model's JSON text, in the form that its schema takes.

        A member that may be left out and holds nothing is left out, and a null that was given
        as a value, such as a result, is written.
        """
        return self.model_dump_json(exclude_defaults=True)
