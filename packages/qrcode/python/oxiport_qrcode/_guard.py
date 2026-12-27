"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

import sys
from operator import itemgetter

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable, Iterable, Mapping
    from typing import Any

    Kept = tuple[Mapping[str, Any], Callable[[Mapping[str, Any]], Any], Any]

PACKAGE = __name__.rpartition(".")[0]

_BY_PYTHON = frozenset(
    ("__annotations__", "__annotate__", "__annotate_func__", "__annotations_cache__", "__doc__", "__slotnames__")
)
_names: dict[str, list[Kept]] = {}
_known: dict[str, tuple[dict[str, Any], frozenset[str]]] = {}
_sizes: dict[str, int] = {}
_tables: dict[str, tuple[list[Any], list[Any]]] = {}
_classes: dict[str, list[tuple[Mapping[str, Any], dict[str, Any]]]] = {}
_stock: dict[type, str] = {}


def _copy(value: Any) -> Any:
    if type(value) is dict:
        return {key: _copy(each) for key, each in value.items()}
    return [_copy(each) for each in value] if type(value) is list else value


def _has_new_names(name: str) -> bool:
    """Whether a program put something into a module, which can hide a built-in function there."""
    module, names = _known[name]
    size = len(module)
    if size != _sizes[name]:
        if any(key[:2] != "__" and key not in names for key in list(module)):
            return True
        _sizes[name] = size
    return False


def _keep(place: Mapping[str, Any], names: Iterable[str]) -> Kept:
    get = itemgetter(*names)
    return place, get, get(place)


def remember(name: str, changing: Iterable[str] = (), methods: Mapping[type, Iterable[str]] | None = None) -> None:
    """Keep the names, tables and classes of a module, and some methods of other classes, the way they are now."""
    module = vars(sys.modules[name])
    names = [key for key in module if key[:2] != "__" and key not in changing]
    kept = _keep(module, names)
    found = kept[2]
    short = name.removeprefix(PACKAGE + ".")
    _names[short] = [kept, *(_keep(vars(cls), each) for cls, each in (methods or {}).items())]
    _known[short] = module, frozenset(names).union(changing)
    _sizes[short] = len(module)
    classes = [value for value in found if isinstance(value, type) and value.__module__ == name]
    _stock.update({cls: cls.__name__ for cls in classes})
    _classes.setdefault(short, []).extend((vars(cls), dict(vars(cls))) for cls in classes)
    values = [*found, *(value for cls in classes for value in vars(cls).values())]
    tables = [value for value in values if type(value) in (list, dict)]
    _tables[short] = (tables, _copy(tables))


def is_unchanged(*modules: str) -> bool:
    """Whether some modules still do what the Rust code does."""
    try:
        for name in modules:
            if _has_new_names(name):
                return False
            for place, get, values in _names[name]:
                if get(place) != values:
                    return False
            tables, copies = _tables[name]
            if tables != copies:
                return False
            for found, saved in _classes[name]:
                if found != saved and not _is_same(found, saved):
                    return False
    except KeyError:
        return False
    return True


def _is_same(found: Mapping[str, Any], saved: dict[str, Any]) -> bool:
    """Whether a class is as it was, apart from what Python itself keeps in classes."""
    if {key: found[key] for key in found.keys() - _BY_PYTHON} != {key: saved[key] for key in saved.keys() - _BY_PYTHON}:
        return False
    for key in _BY_PYTHON:
        saved.pop(key, None)
    saved.update({key: found[key] for key in found.keys() & _BY_PYTHON})
    return True


def stock_name(cls: type) -> str | None:
    """The name of a class of this library, or `None` for any other class."""
    return _stock.get(cls)


def is_plain(item: Any, methods: frozenset[str], attributes: frozenset[str] = frozenset()) -> bool:
    """Whether neither the object nor a class outside of this library has its own version of some names.

    Attributes are names that the object itself is expected to have.
    """
    if not methods.isdisjoint(vars(item)):
        return False
    for cls in type(item).__mro__:
        if cls not in _stock and cls is not object:
            found = vars(cls)
            if not (methods.isdisjoint(found) and attributes.isdisjoint(found)):
                return False
    return True
