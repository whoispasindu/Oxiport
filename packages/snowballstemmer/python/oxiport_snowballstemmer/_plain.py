"""Stands in for the Rust code in subinterpreters, where the Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

__version__ = version("oxiport-snowballstemmer")


class Engine:
    """Leaves everything to Python."""

    def stem_word(self, *args: Any) -> Any:
        """Leave the call to Python."""
        return NotImplemented

    stem_words = stem_word

    def watch(self, *args: Any) -> None:
        """Do nothing: there is nothing to watch."""

    pause = watch
