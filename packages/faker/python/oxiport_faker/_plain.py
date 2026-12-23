"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

__version__ = version("oxiport-faker")


class Engine:
    """Leaves everything to Python."""

    def __init__(self, not_mine: object, breathe: object = None) -> None:
        self._not_mine = not_mine

    def learn_methods(self, *args: Any) -> None:
        """Do nothing: there is nothing to notice."""

    learn_globals = learn_shapes = learn_methods

    def numerify(self, *args: Any) -> object:
        """Leave the call to Python."""
        return self._not_mine

    slugify = parse = lexify = words = word = sentence = sentences = paragraph = text = numerify
    luhn_checksum = calculate_luhn = calculate_verhoeff = list_packages = numerify
