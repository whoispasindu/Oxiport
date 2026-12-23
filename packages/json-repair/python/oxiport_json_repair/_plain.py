"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

__version__ = version("oxiport-json-repair")


class Repairer:
    """Leaves everything to Python."""

    def __init__(self, *args: Any) -> None:
        pass

    def pause(self, is_paused: bool) -> None:
        """Do nothing: there is nothing to pause."""

    def is_ready(self) -> bool:
        """Leave files to Python."""
        return False

    def repair(self, *args: Any) -> Any:
        """Leave the text to Python."""
        return NotImplemented
