"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version
from typing import Any

__version__ = version("oxiport-chardet")


def detect(*args: Any) -> Any:
    """Leave everything to Python."""
    return NotImplemented


rank = detect
