"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version("oxiport-exifread")


class Reader:
    """Reads nothing itself."""

    def __init__(self, names):
        pass

    def read(self, *args):
        return None
