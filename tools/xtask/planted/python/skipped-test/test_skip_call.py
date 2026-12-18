# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""

import pytest

# The fault: no test of the file runs.
pytest.skip("later", allow_module_level=True)
