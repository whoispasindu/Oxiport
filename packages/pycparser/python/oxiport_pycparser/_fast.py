"""Connects the Python code to the Rust code.

Everything that `library` has gives nothing when the original code has to do the work. `large` has the classes of nodes
that hold many others. The original code is faster for the rest, and comes back for these.
"""

from __future__ import annotations

import sys
from typing import Any

from ._guard import is_same

_LARGE = ("FileAST", "FuncDef", "Compound", "Switch", "Struct", "Union", "Enum", "InitList")


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name: str) -> Any:
        return lambda *arguments: None


library: Any = _Nothing()
large: frozenset[type] = frozenset()
__oxiport_version__ = "0.1.0"


def parse(parser: Any, text: Any, filename: Any) -> Any:
    """Read C code, and leave the parser as the original does."""
    found = library.parse(parser, text, filename)
    if found is None:
        return None
    tree, names, file, line, position, line_start = found
    lexer = parser.clex
    lexer.input(text, file)
    lexer._lineno, lexer._pos, lexer._line_start = line, position, line_start
    tokens = type(parser._tokens)(lexer.token)
    tokens._buffer.append(None)
    parser._scope_stack, parser._typedef_checked_token, parser._tokens = [names], None, tokens
    return tree


def start() -> None:
    """Get ready, when the library is loaded completely."""
    global library, large, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    __oxiport_version__ = _core.__version__
    if not _core.is_home():
        return
    c_ast, lexer, c_parser, transforms, generator = (
        sys.modules[f"{__package__}.{name}"]
        for name in ("c_ast", "c_lexer", "c_parser", "ast_transforms", "c_generator")
    )
    parts = (c_parser.CParser, c_parser.Coord, c_parser._TokenStream, lexer.CLexer, lexer.Token)
    watched = (
        [vars(c_ast), vars(c_ast.Node)],
        [vars(owner) for owner in (lexer, c_parser, transforms, *parts)],
        [vars(generator), vars(generator.CGenerator)],
    )
    library = _core.Library(
        vars(c_ast),
        (c_parser.Coord, c_parser.CParser, lexer.CLexer, generator.CGenerator),
        (lexer._keyword_map.copy(), lexer._keyword_map | lexer._c23_keywords),
        watched,
        is_same,
        object.__new__,
    )
    large = frozenset(getattr(c_ast, name) for name in _LARGE)
