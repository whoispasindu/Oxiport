"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version('oxiport-json5')


class Contents:
    """Leaves the comparison to Python."""

    def __init__(self, *args):
        pass

    def are_same(self):
        return False


def _leave_to_python(*args):
    return None


parse = writer = _leave_to_python
