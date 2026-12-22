"""Rust-powered drop-in replacement for pyspellchecker"""

try:
    from oxiport_pyspellchecker import _core

    if not _core.is_home():
        from oxiport_pyspellchecker import _plain as _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_pyspellchecker import _plain as _core

from oxiport_pyspellchecker import _live
from oxiport_pyspellchecker.info import (  # noqa: F401
    __author__,
    __bugtrack_url__,
    __credits__,
    __email__,
    __license__,
    __maintainer__,
    __upstream_version__,
    __url__,
    __version__,
)
from oxiport_pyspellchecker.spellchecker import SpellChecker, WordFrequency

__oxiport_version__ = _core.__version__

__all__ = ["SpellChecker", "WordFrequency"]

_live.watch("oxiport_pyspellchecker.spellchecker")
