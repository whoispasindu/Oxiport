"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

import sys
from collections.abc import Iterable
from operator import itemgetter
from types import ModuleType
from typing import Any, Callable

_KEPT_BY_PYTHON = frozenset(
    ("__annotations__", "__annotate__", "__annotate_func__", "__annotations_cache__", "__doc__", "__slotnames__")
)
_NAMES: dict[str, tuple[dict[str, Any], Callable[[dict[str, Any]], Any], Any]] = {}
_VALUES: dict[str, dict[str, Any]] = {}
_SIZES: dict[str, int] = {}
_CLASSES: dict[type, dict[str, Any]] = {}
_OWN: dict[str, list[type]] = {}
_CONTAINERS: dict[Any, list[tuple[Any, Any]]] = {}


def copy_of(value: Any) -> Any:
    """A copy of a list, set or dictionary, and of those in it."""
    if type(value) is dict:
        return {key: copy_of(each) for key, each in value.items()}
    return type(value)(value) if type(value) in (list, set) else value


def _containers(values: Iterable[Any]) -> list[tuple[Any, Any]]:
    return [(value, copy_of(value)) for value in values if type(value) in (list, dict, set)]


def _is_used(name: str, value: Any) -> bool:
    """Whether code can depend on a name, which is not so for modules and types that are only there for hints."""
    if name[:2] == "__" or type(value) is ModuleType or name in ("_plugins", "_cached_modules"):
        return False
    return getattr(value, "__module__", None) not in ("typing", "typing_extensions", __name__)


def remember(name: str) -> None:
    """Keep the classes of a module and the names in it the way they are now."""
    module = vars(sys.modules[name])
    _OWN[name] = [value for value in module.values() if isinstance(value, type) and value.__module__ == name]
    for cls in _OWN[name]:
        _CLASSES[cls] = dict(vars(cls))
        _CONTAINERS[cls] = _containers(vars(cls).values())
    values = {key: value for key, value in module.items() if _is_used(key, value)}
    get = itemgetter(*values)
    _NAMES[name] = module, get, get(module)
    _SIZES[name] = len(module)
    _VALUES[name] = {key: value for key, value in module.items() if key[:2] != "__"}
    _CONTAINERS[name] = _containers(values.values())


def original(cls: type, name: str) -> Any:
    """What a class of the library had under a name when it was made."""
    return _CLASSES[cls][name]


def value_of(module: str, name: str) -> Any:
    """What a module had under a name, or nothing if nobody has loaded the module."""
    return _VALUES.get(module, {}).get(name)


def _has_new_names(name: str) -> bool:
    """Whether a program put something into a module, which can hide a built-in function there."""
    return any(key[:2] != "__" and key not in _VALUES[name] for key in list(_NAMES[name][0]))


class Guard:
    """The modules of the library that one object uses."""

    def __init__(self, modules: Iterable[str]) -> None:
        self.names = [_NAMES[name] for name in modules]
        self.modules = list(modules)
        self.dictionaries = [_NAMES[name][0] for name in modules]
        self.sizes = [_SIZES[name] for name in modules]
        classes = [cls for name in modules for cls in _OWN[name]]
        self.found = [vars(cls) for cls in classes]
        self.saved = [_CLASSES[cls] for cls in classes]
        containers = [pair for key in (*modules, *classes) for pair in _CONTAINERS[key]]
        self.live = [value for value, _ in containers]
        self.copies = [copy for _, copy in containers]

    def is_unchanged(self) -> bool:
        """Whether all of them still do what the Rust code does."""
        try:
            for module, get, values in self.names:
                if get(module) != values:
                    return False
        except KeyError:
            return False
        if self.live != self.copies:
            return False
        sizes = list(map(len, self.dictionaries))
        if sizes != self.sizes:
            if any(map(_has_new_names, self.modules)):
                return False
            self.sizes = sizes
        return self.found == self.saved or all(map(is_same, self.found, self.saved))


def is_same(found: Any, saved: dict[str, Any]) -> bool:
    """Whether a class is as it was, apart from what Python itself keeps in classes."""
    if {key: found[key] for key in found.keys() - _KEPT_BY_PYTHON} != {
        key: saved[key] for key in saved.keys() - _KEPT_BY_PYTHON
    }:
        return False
    for key in _KEPT_BY_PYTHON:
        saved.pop(key, None)
    saved.update({key: found[key] for key in found.keys() & _KEPT_BY_PYTHON})
    return True
