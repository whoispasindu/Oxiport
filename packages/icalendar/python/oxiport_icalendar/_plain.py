"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version("oxiport-icalendar")


def _leave_to_python(*args):
    return None


prepare = write = split_lines = fold_line = _leave_to_python


def read(parser):
    for line in parser._content_lines_iterator:
        if line:
            parser.parse_content_line(line)
