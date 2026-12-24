"""Connects the Python code to the Rust code.

Everything that `library` has gives nothing when the original code has to do the work.
"""

from __future__ import annotations

import sys

from ._guard import is_same


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name: str) -> object:
        return lambda *arguments: None


library: object = _Nothing()
__oxiport_version__ = "0.1.0"


def start() -> None:
    """Get ready, when the library is loaded completely."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    __oxiport_version__ = _core.__version__
    if not _core.is_home():
        return
    modules = [vars(sys.modules[f"{__package__}.{name}"]) for name in ("ast", "serializer", "tokenizer", "parser")]
    library = _core.Library(modules, is_same, object.__new__)
