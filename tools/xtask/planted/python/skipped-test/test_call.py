# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""

import pytest

# The fault: every test of the file is skipped where the module is missing.
pytest.importorskip("tomllib")
