"""Connects the Python code to the Rust code.

Every method of `library` gives None when the original code has to do the work.
"""

from __future__ import annotations

from ._guard import is_same


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name: str) -> object:
        return lambda *arguments: None


library: object = _Nothing()
__oxiport_version__ = "0.1.0"


def start(core: dict[str, object], ranges: dict[str, object]) -> None:
    """Get ready, when `core` is loaded completely. `ranges` are the names in `intranges`."""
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
    library = _core.Library(core, ranges, is_same)


def uts46_loaded(module: dict[str, object]) -> None:
    """Take the table of `uts46data.py`, before the program can change it."""
    library.watch_uts46(module)
