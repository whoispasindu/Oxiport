"""Resolve the original's names to the port in the interpreters that upstream tests start."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1]))

import names  # noqa: E402

names.install()
