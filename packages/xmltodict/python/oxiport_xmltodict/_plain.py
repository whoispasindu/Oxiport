"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version
from typing import Any

__version__ = version("oxiport-xmltodict")


def parse(*args: Any) -> Any:
    """Leave every document to Python."""
    return NotImplemented


unparse = parse
