"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version("oxiport-pyspellchecker")


def _leave_to_python(*args):
    return NotImplemented


known = unknown = edit_distance_1 = edit_distance_2 = parse_resource = distinct_chars = _leave_to_python


class Index:
    """Finds nothing itself."""

    candidates = _leave_to_python

    def invalidate(self):
        pass

    def expose(self):
        pass
