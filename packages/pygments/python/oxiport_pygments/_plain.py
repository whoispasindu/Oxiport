"""Stands in for the Rust code in subinterpreters, which cannot load it. The original Python code does all the work there."""

import re
from importlib.metadata import version

__version__ = version('oxiport-pygments')


class Breaks:
    Newline = Any = None


def Rule(regex, flags):
    return re.compile(regex, flags).match


def leave_to_python(*args):
    return None


prepare = tokens = context_tokens = json_tokens = leave_to_python


def HtmlLines(tokensource, marks, lineseparator, rest):
    return rest(tokensource)


def write_terminal(tokensource, outfile, marks, breaks):
    return tokensource
