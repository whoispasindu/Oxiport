"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version("oxiport-sqlparse")


def _leave_to_python(*args):
    return None


format_text = split_text = statements = tokenize = _leave_to_python


class Contents:
    """Leaves all comparisons to Python."""

    def __init__(self, dicts, ignored):
        pass

    def are_same(self, count):
        return False


class Lexicon:
    """Knows no keywords."""

    build = staticmethod(_leave_to_python)
