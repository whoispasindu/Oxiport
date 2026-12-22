"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version("oxiport-pyphen")


class Engine:
    """Patterns that only the Rust code can read."""


def parse(content):
    return NotImplemented
