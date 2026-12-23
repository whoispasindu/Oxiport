"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

from importlib.metadata import version

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

__version__ = version("oxiport-humanize")


class Humanizer:
    """Leaves everything to Python."""

    def __init__(self, *args: Any) -> None:
        pass

    def pause(self, is_paused: bool) -> None:
        """Do nothing: there is nothing to pause."""

    def naturalsize(self, *args: Any) -> None:
        """Leave the call to Python."""

    intcomma = intword = apnumber = ordinal = fractional = scientific = metric = naturalsize
    naturaldelta = naturaltime = naturalday = naturaldate = precisedelta = naturalsize
