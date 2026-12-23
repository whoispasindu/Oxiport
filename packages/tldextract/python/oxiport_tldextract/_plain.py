"""Stands in for the Rust code where it cannot run, so that Python does everything."""

from __future__ import annotations

from importlib.metadata import version

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

__version__ = version("oxiport-tldextract")


class Reader:
    """Leaves every URL to Python."""

    def __init__(self, *arguments: Any) -> None:
        pass

    def extract(self, *arguments: Any) -> None:
        return None

    split = pause = start = extract


def suffixes(*arguments: Any) -> None:
    """Build no table."""
    return None
