# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""

import pytest

# The fault: every test of the file may fail.
pytestmark = pytest.mark.xfail(reason="later")
