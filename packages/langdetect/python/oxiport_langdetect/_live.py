"""The Rust code, or `None` in subinterpreters, where the original Python code does all the work."""

from __future__ import annotations

try:
    from oxiport_langdetect import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

if _core is None:
    from importlib.metadata import version

    __version__ = version("oxiport-langdetect")
else:
    __version__ = _core.__version__
