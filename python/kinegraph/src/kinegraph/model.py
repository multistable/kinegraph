# SPDX-License-Identifier: Apache-2.0
"""The base of the models that are written from a schema, with their one writer."""

from pydantic import BaseModel, ConfigDict


class Model(BaseModel):
    """A value that the package writes, such as a body of the worker's calls or a manifest.

    A number that is not finite is refused where a model is made, since JSON writes none.
    """

    model_config = ConfigDict(allow_inf_nan=False)

    def written(self) -> str:
        """Returns the model's JSON text, in the form that its schema takes.

        A member that may be left out and holds nothing is left out, a null that was given as a
        value, such as a result, is written, and each member is written by its name in the schema.
        """
        return self.model_dump_json(exclude_defaults=True, by_alias=True)
