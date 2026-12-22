"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version
from typing import Any

__version__ = version("oxiport-tabulate")


class Library:
    """Leaves every table to Python."""

    def __init__(self, *args: Any) -> None:
        pass

    def draw(self, *args: Any) -> bool:
        """Draw nothing."""
        return False

    draw_rows = draw
