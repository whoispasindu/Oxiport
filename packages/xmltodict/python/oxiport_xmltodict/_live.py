"""Notices when a program changes parts of the library, so that it gets what the original does then."""

from __future__ import annotations

import builtins
from types import ModuleType
from xml.sax import saxutils
from xml.sax.xmlreader import AttributesImpl

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

_MISSING = object()
_WRITTEN_BY_PYTHON = frozenset(["__annotations__", "__annotations_cache__", "__annotate_func__", "__slotnames__"])

_escape = saxutils.escape
_quoteattr = saxutils.quoteattr
_replaced: set[str] = set()
_originals: dict[str, Any] = {}
_classes: dict[str, list[tuple[type, dict[str, Any]]]] = {"parser": [], "writer": []}


def _contents(cls: type) -> dict[str, Any]:
    return {name: value for name, value in vars(cls).items() if name not in _WRITTEN_BY_PYTHON}


def _note(name: str, value: Any) -> None:
    if name not in _originals and not hasattr(builtins, name):
        return
    if value is _originals.get(name, _MISSING):
        _replaced.discard(name)
    else:
        _replaced.add(name)


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(name, _MISSING)


def watch(module: ModuleType, parser: type, writer: type) -> None:
    """Notice from now on when a program replaces something in the module or in its classes."""
    module.__class__ = _Module
    _replaced.clear()
    _originals.clear()
    _originals.update(vars(module))
    _classes["parser"] = [(parser, _contents(parser))]
    _classes["writer"] = [(cls, _contents(cls)) for cls in (writer, saxutils.XMLGenerator, AttributesImpl)]


def _is_changed(part: str) -> bool:
    return bool(_replaced) or any(_contents(cls) != original for cls, original in _classes[part])


def is_parser_changed() -> bool:
    """Tell whether a program changed how documents are read."""
    return _is_changed("parser")


def is_writer_changed() -> bool:
    """Tell whether a program changed how documents are written."""
    return _is_changed("writer") or saxutils.escape is not _escape or saxutils.quoteattr is not _quoteattr
