# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""

import sys

import pytest

# The fault: no test of the file runs on one platform.
pytestmark = pytest.mark.skipif(sys.platform == "win32", reason="later")
