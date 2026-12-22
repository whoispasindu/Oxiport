"""Notices when a program changes parts of the library, so that it gets what the original does then."""

from __future__ import annotations

import builtins
import textwrap
from types import ModuleType
from typing import Any

_MISSING = object()
_READ_ON_EVERY_CALL = frozenset(
    [
        "LATEX_ESCAPE_RULES",
        "MIN_PADDING",
        "PRESERVE_WHITESPACE",
        "WIDE_CHARS_MODE",
        "_table_formats",
        "multiline_formats",
        "tabulate_formats",
        "wcwidth",
    ]
)
_WRITTEN_BY_PYTHON = frozenset(["__annotations__", "__annotations_cache__", "__annotate_func__", "__slotnames__"])

replaced: set[str] = set()
_originals: dict[str, Any] = {}
_wrappers: list[tuple[type, dict[str, Any]]] = []


def _contents(cls: type) -> dict[str, Any]:
    return {name: value for name, value in vars(cls).items() if name not in _WRITTEN_BY_PYTHON}


def _note(name: str, value: Any) -> None:
    if name in _READ_ON_EVERY_CALL or (name not in _originals and not hasattr(builtins, name)):
        return
    if value is _originals.get(name, _MISSING):
        replaced.discard(name)
    else:
        replaced.add(name)


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(name, _MISSING)


def watch(module: ModuleType, wrapper: type) -> None:
    """Notice from now on when a program replaces something in the module or in its text wrapper."""
    module.__class__ = _Module
    replaced.clear()
    _originals.clear()
    _originals.update(vars(module))
    _wrappers[:] = [(cls, _contents(cls)) for cls in (wrapper, textwrap.TextWrapper)]


def is_wrapper_changed() -> bool:
    """Tell whether a program changed how cells are wrapped."""
    return any(_contents(cls) != original for cls, original in _wrappers)
