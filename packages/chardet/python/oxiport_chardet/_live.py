"""Hands work to the Rust code, unless the program changed the library: then it gets what the original does."""

from __future__ import annotations

import builtins
import warnings
from types import ModuleType

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable
    from typing import Any

try:
    from oxiport_chardet import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_chardet import _plain as _core

_MISSING = object()

_replaced: set[tuple[str, str]] = set()
_originals: dict[tuple[str, str], Any] = {}


def _note(module: ModuleType, name: str, value: Any) -> None:
    key = (module.__name__, name)
    if key not in _originals and not hasattr(builtins, name):
        return
    if value is _originals.get(key, _MISSING):
        _replaced.discard(key)
    else:
        _replaced.add(key)


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(self, name, _MISSING)


def watch(module: ModuleType) -> None:
    """Notice from now on when a program replaces something in the module."""
    module.__class__ = _Module
    _originals.update(((module.__name__, name), value) for name, value in vars(module).items())


def _run(work: Callable[..., Any], arguments: tuple[Any, ...], stacklevel: int) -> Any:
    """Return what the Rust code finds, or `None` if Python has to do it."""
    found = NotImplemented if _replaced else work(*arguments)
    if found is NotImplemented:
        return None
    result, excluded = found
    if excluded is not None:
        index = 3 if excluded == "no_match_encoding" else 4
        warnings.warn(
            f"{excluded} {arguments[1][index]!r} is excluded by "
            f"include_encodings/exclude_encodings; returning encoding=None",
            UserWarning,
            stacklevel=stacklevel,
        )
    return result


def detect(window: bytes, choice: tuple[Any, ...], is_truncated: bool) -> tuple[Any, ...] | None:
    """Return the best answer. Warnings point three functions further out than the one that calls this one."""
    return _run(_core.detect, (window, choice, is_truncated), 5)


def rank(window: bytes, choice: tuple[Any, ...], is_truncated: bool, is_full: bool) -> list[tuple[Any, ...]] | None:
    """Return all answers. Warnings point three functions further out than the one that calls this one."""
    return _run(_core.rank, (window, choice, is_truncated, is_full), 6)
