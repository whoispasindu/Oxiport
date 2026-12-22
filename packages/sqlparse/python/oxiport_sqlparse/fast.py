#
# This module is part of oxiport-sqlparse and is released under
# the BSD License: https://opensource.org/licenses/BSD-3-Clause

"""Decides whether the Rust code can be used."""

import sys

from oxiport_sqlparse import _live, filters, sql
from oxiport_sqlparse.engine import filter_stack, grouping, statement_splitter
from oxiport_sqlparse.lexer import Lexer, known_lexicon

_USUAL_RECURSION_LIMIT = 1000
_DEEPEST = 100


def _classes(*modules):
    return [value for module in modules for value in vars(module).values()
            if isinstance(value, type)
            and value.__module__.startswith(__package__)]


_SPLITTING = [statement_splitter.StatementSplitter, sql.Token, sql.TokenList,
              sql.Statement]
_CLASSES = list(dict.fromkeys([*_SPLITTING, *_classes(sql, filters)]))


def watch():
    """Notice from now on when a program changes the library."""
    names = [name for name in sys.modules if name.startswith(__package__)
             and '._' not in name and name != __name__]
    _live.watch_modules(names, except_for=(
        'MAX_GROUPING_DEPTH', 'MAX_GROUPING_TOKENS'))
    _live.watch_classes(_CLASSES)


def lexicon(is_splitting=False):
    """Return the keywords of the default lexer, or None if only the Python
    code supports it or a program changed the code."""
    if sys.getrecursionlimit() < _USUAL_RECURSION_LIMIT:
        return None
    if _live.is_changed(len(_SPLITTING if is_splitting else _CLASSES)):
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
