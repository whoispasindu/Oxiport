"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

import re
import sys
from operator import itemgetter
from types import FunctionType, ModuleType

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable, Iterable
    from typing import Any

    Names = tuple[dict[str, Any], Callable[[dict[str, Any]], Any], Any]

_KEPT_BY_PYTHON = frozenset(
    ("__annotations__", "__annotate__", "__annotate_func__", "__annotations_cache__", "__slotnames__")
)
_USED: dict[str, Names] = {}
_ALL: dict[str, Names] = {}
_CLASSES: dict[type, dict[str, Any]] = {}
_OWN: dict[str, list[type]] = {}
_CONTAINERS: dict[Any, list[tuple[Any, Any]]] = {}


def copy_of(value: Any) -> Any:
    """A copy of a list or dictionary, and of the lists in it."""
    if type(value) is list or type(value) is set:
        return type(value)(value)
    return {key: list(each) if type(each) is list else each for key, each in value.items()}


def _containers(values: Iterable[Any]) -> list[tuple[Any, Any]]:
    return [(value, copy_of(value)) for value in values if type(value) in (list, dict, set)]


def _names(module: dict[str, Any], names: list[str]) -> Names:
    get = itemgetter(*names)
    return module, get, get(module)


def remember(name: str, names: str, others: Iterable[type] = ()) -> None:
    """Keep the classes of a module, and the names in it that its code uses, the way they are now."""
    module = vars(sys.modules[name])
    own = [value for value in module.values() if isinstance(value, type) and value.__module__ == name]
    _OWN[name] = [*own, *others]
    for cls in _OWN[name]:
        _CLASSES[cls] = dict(vars(cls))
        _CONTAINERS[cls] = _containers(vars(cls).values())
    if names:
        _USED[name] = _names(module, names.split())
    everything = {key: value for key, value in module.items() if key[:2] != "__" and type(value) is not ModuleType}
    _ALL[name] = _names(module, list(everything))
    _CONTAINERS[name] = _containers(everything.values())


def remember_patterns(key: str, module: ModuleType) -> None:
    """Keep the patterns and functions of a module that other libraries can not reach under its name."""
    names = [name for name, value in vars(module).items() if isinstance(value, (re.Pattern, FunctionType))]
    _USED[key] = _ALL[key] = _names(vars(module), names)
    _OWN[key], _CONTAINERS[key] = [], []


def original(cls: type, name: str) -> Any:
    """What a class had under a name when it was made."""
    return _CLASSES[cls][name]


class Guard:
    """The classes and modules that one `Markdown` object uses."""

    def __init__(self, classes: Iterable[type], modules: Iterable[str]) -> None:
        kept = [cls for cls in classes if cls in _CLASSES]
        self.found = [vars(cls) for cls in kept]
        self.saved = [_CLASSES[cls] for cls in kept]
        self.names = [_USED[name] for name in modules if name in _USED]
        containers = [pair for cls in kept for pair in _CONTAINERS[cls]]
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
        return self.found == self.saved or all(map(_is_same, self.found, self.saved))


class AllGuard(Guard):
    """Everything in some modules."""

    def __init__(self, modules: list[str]) -> None:
        super().__init__([cls for name in modules for cls in _OWN[name]], ())
        self.names = [_ALL[name] for name in modules]
        containers = [pair for name in modules for pair in _CONTAINERS[name]]
        self.live += [value for value, _ in containers]
        self.copies += [copy for _, copy in containers]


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
