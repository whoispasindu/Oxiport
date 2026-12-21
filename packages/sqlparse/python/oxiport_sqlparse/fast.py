#
# This module is part of oxiport-sqlparse and is released under
# the BSD License: https://opensource.org/licenses/BSD-3-Clause

"""Decides whether the Rust code can be used."""

import sys

from oxiport_sqlparse.engine import grouping
from oxiport_sqlparse.lexer import Lexer, known_lexicon

_USUAL_RECURSION_LIMIT = 1000
_DEEPEST = 100


def lexicon():
    """Return the keywords of the default lexer, or None if only the Python
    code supports it."""
    if sys.getrecursionlimit() < _USUAL_RECURSION_LIMIT:
        return None
    return known_lexicon(Lexer.get_default_instance())


def limits():
    """Return the depth, or None if Rust may not refuse deep statements, and
    the number of tokens. Return None for limits that Rust does not support."""
    depth = grouping.MAX_GROUPING_DEPTH
    tokens = grouping.MAX_GROUPING_TOKENS
    if tokens is None:
        tokens = sys.maxsize
    if (type(depth) not in (int, type(None)) or type(tokens) is not int
            or (depth or 0) < 0 or not 0 <= tokens <= sys.maxsize):
        return None
    if depth is not None and depth > _DEEPEST:
        depth = None
    return depth, tokens
