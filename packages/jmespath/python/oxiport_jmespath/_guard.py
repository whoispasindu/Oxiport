"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

import sys
from operator import itemgetter

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Iterable
    from typing import Any, Callable

_KEPT_BY_PYTHON = frozenset(
    ("__annotations__", "__annotate__", "__annotate_func__", "__annotations_cache__", "__slotnames__")
)
_NAMES: dict[str, tuple[dict[str, Any], Callable[[dict[str, Any]], Any], Any]] = {}
_VALUES: dict[str, frozenset[str]] = {}
_CLASSES: dict[type, dict[str, Any]] = {}
_CONTAINERS: dict[Any, list[tuple[Any, Any]]] = {}
_APART = frozenset(("_CACHE", "FUNCTION_TABLE"))
"""Class attributes that change while the library works, or that are checked one entry at a time."""


def copy_of(value: Any) -> Any:
    """A copy of a list, set or dictionary, and of everything like that in it."""
    if type(value) is dict:
        return {key: copy_of(each) for key, each in value.items()}
    if type(value) in (list, tuple):
        return type(value)(map(copy_of, value))
    return set(value) if type(value) is set else value


def _containers(values: Iterable[tuple[str, Any]]) -> list[tuple[Any, Any]]:
    return [
        (value, copy_of(value))
        for name, value in values
        if type(value) in (list, dict, set) and name not in _APART and name[:2] != "__"
    ]


def remember(name: str) -> None:
    """Keep the classes of a module and the names in it the way they are now."""
    module = vars(sys.modules[name])
    for value in module.values():
        if isinstance(value, type) and value.__module__ == name:
            _CLASSES[value] = dict(vars(value))
            _CONTAINERS[value] = _containers(vars(value).items())
    values = {key: value for key, value in module.items() if key[:2] != "__"}
    get = itemgetter(*values)
    _NAMES[name] = module, get, get(module)
    _VALUES[name] = frozenset(values)
    _CONTAINERS[name] = _containers(values.items())


def _has_new_names(name: str) -> bool:
    """Whether a program put something into a module, which can hide a built-in function there."""
    return any(key[:2] != "__" and key not in _VALUES[name] for key in list(_NAMES[name][0]))


class Guard:
    """The parts of the library that one job uses.

    The names of `modules` and the attributes of `classes` must be as they were, `sized` classes only need the same
    number of attributes, and the lists and dictionaries of `contents` must hold what they held.
    """

    def __init__(
        self,
        modules: Iterable[str] = (),
        classes: Iterable[type] = (),
        sized: Iterable[type] = (),
        contents: Iterable[Any] = (),
    ) -> None:
        self.modules = list(modules)
        self.names = [_NAMES[name] for name in self.modules]
        self.dictionaries = [_NAMES[name][0] for name in self.modules] + [vars(cls) for cls in sized]
        self.sizes = [len(dictionary) for dictionary in self.dictionaries]
        classes = list(classes)
        self.found = [vars(cls) for cls in classes]
        self.saved = [_CLASSES[cls] for cls in classes]
        containers = [pair for key in contents for pair in _CONTAINERS[key]]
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
        if list(map(len, self.dictionaries)) != self.sizes and not self._only_known_names():
            return False
        return self.found == self.saved or all(map(_is_same, self.found, self.saved))

    def _only_known_names(self) -> bool:
        """Whether the sizes differ only by names that Python itself adds to modules."""
        classes = len(self.modules)
        return list(map(len, self.dictionaries[classes:])) == self.sizes[classes:] and not any(
            map(_has_new_names, self.modules)
        )


def _is_same(found: Any, saved: dict[str, Any]) -> bool:
    """Whether a class is as it was, apart from what Python itself keeps in classes."""
    if {key: found[key] for key in found.keys() - _KEPT_BY_PYTHON} != {
        key: saved[key] for key in saved.keys() - _KEPT_BY_PYTHON
    }:
        return False
    for key in _KEPT_BY_PYTHON:
        saved.pop(key, None)
    saved.update({key: found[key] for key in found.keys() & _KEPT_BY_PYTHON})
    return True
