"""Beautifies with the Rust code, and with the original code where Rust does not know what to do."""

from __future__ import annotations

import sys

from . import _guard
from .javascript.beautifier import Beautifier
from .javascript.options import BeautifierOptions

try:
    from . import _core

    if not _core.is_home():
        _core = None
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

_ROOM = 120


def version() -> str:
    """The version of the port."""
    if _core is not None:
        return _core.__version__
    from importlib import metadata

    return metadata.version("oxiport-jsbeautifier")


def _has_room() -> bool:
    """Whether Python is far from its recursion limit, which the original code would meet in nested text."""
    try:
        sys._getframe(max(sys.getrecursionlimit() - _ROOM, 0))
    except ValueError:
        return True
    return False


def _is_usable(cls: type, string: object) -> bool:
    return _core is not None and cls is Beautifier and type(string) is str and _guard.is_unchanged() and _has_room()


def beautify(cls: type, string: object, opts: object) -> object:
    """`Beautifier().beautify(string, opts)` for a beautifier which nobody else gets to see."""
    if not _is_usable(cls, string):
        return cls().beautify(string, opts)
    options = BeautifierOptions(opts)
    if opts is None:
        options.eol = "\n"
    if options.disabled:
        return string or ""
    text = Beautifier.unpack(None, string, options.eval_code)
    result = _core.beautify(string, text, options)
    if result is not None:
        return result
    beautifier = Beautifier()
    beautifier._options = options
    beautifier.unpack = lambda source, evalcode=False: text
    return beautifier.beautify(string)
