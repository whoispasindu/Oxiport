"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

import sys
from collections.abc import Iterable
from operator import itemgetter
from types import CodeType, ModuleType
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


def _nothing(module: dict[str, Any]) -> None:
    """For a module without names to compare."""


def _is_used(name: str, value: Any) -> bool:
    """Whether code can depend on a name, which is not so for types that are only there for hints."""
    if name[:2] == "__":
        return False
    return getattr(value, "__module__", None) not in ("typing", "typing_extensions", __name__)


def _codes(value: Any) -> list[CodeType]:
    """The code of a function, or of what a class has in it."""
    if isinstance(value, property):
        return [code for each in (value.fget, value.fset) for code in _codes(each)]
    function = getattr(value, "__func__", value)
    code = getattr(function, "__code__", None)
    return [] if code is None else [code]


def _read_names(module: dict[str, Any], classes: list[type]) -> set[str]:
    """The names that the functions of a module look up."""
    found: set[str] = set()
    values = [*module.values(), *(value for cls in classes for value in vars(cls).values())]
    codes = [code for value in values for code in _codes(value)]
    while codes:
        code = codes.pop()
        found.update(code.co_names)
        codes.extend(each for each in code.co_consts if isinstance(each, CodeType))
    return found


def remember(name: str, filled: tuple[str, ...] = (), whole: bool = False) -> None:
    """Keep the classes of a module and the names in it the way they are now.

    ``filled`` names the containers that change while the library works, or are only looked up live.
    ``whole`` says that other modules read the names, so that all of them count.
    """
    module = vars(sys.modules[name])
    classes = [value for value in module.values() if isinstance(value, type) and value.__module__ == name]
    # Classes that only describe types have no part in the work.
    _OWN[name] = [cls for cls in classes if not (issubclass(cls, dict) or vars(cls).get("_is_protocol"))]
    for cls in _OWN[name]:
        _CLASSES[cls] = dict(vars(cls))
        _CONTAINERS[cls] = _containers(vars(cls).values())
    read = None if whole else _read_names(module, _OWN[name])
    values = {key: value for key, value in module.items() if _is_used(key, value) and (read is None or key in read)}
    get = itemgetter(*values) if values else _nothing
    _NAMES[name] = module, get, get(module)
    _SIZES[name] = len(module)
    _VALUES[name] = {key: value for key, value in module.items() if key[:2] != "__"}
    _CONTAINERS[name] = _containers(value for key, value in values.items() if key not in filled)


def _has_new_names(name: str) -> bool:
    """Whether a program put something into a module, which can hide a built-in function there."""
    return any(
        key[:2] != "__" and key not in _VALUES[name] and type(value) is not ModuleType
        for key, value in list(_NAMES[name][0].items())
    )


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
