"""Notices when a program changes the words of a language, so that it gets what the original does then."""

from __future__ import annotations

import builtins
import sys
from functools import wraps
from types import ModuleType
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
    from collections.abc import Callable, MutableMapping

_MISSING = object()
_originals: dict[ModuleType, dict[str, Any]] = {}
_changes: dict[ModuleType, set] = {}


def _note(module: ModuleType, name: str, value: Any) -> None:
    originals = _originals.get(module)
    if originals is None or (name not in originals and not hasattr(builtins, name)):
        return
    if value is originals.get(name, _MISSING):
        _changes[module].discard(name)
    else:
        _changes[module].add(name)


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(self, name, _MISSING)


def _marking(method: Callable) -> Callable:
    @wraps(method)
    def change(self: Any, *args: Any, **kwargs: Any) -> Any:
        self._mark()
        return method(self, *args, **kwargs)

    return change


class List(list):
    """A list of words that nobody changed. It becomes a `ChangedList` before the first change."""

    __slots__ = ("changes",)

    def __reduce_ex__(self, protocol: Any) -> tuple:
        return list, (list(self),)

    def _mark(self) -> None:
        self.__class__ = ChangedList
        self.changes.add(id(self))


class Dict(dict):
    """A dictionary of words that nobody changed. It becomes a `ChangedDict` before the first change."""

    __slots__ = ("changes",)

    def __reduce_ex__(self, protocol: Any) -> tuple:
        return dict, (dict(self),)

    def _mark(self) -> None:
        self.__class__ = ChangedDict
        self.changes.add(id(self))


class ChangedList(list):
    __slots__ = ("changes",)
    __reduce_ex__ = List.__reduce_ex__


class ChangedDict(dict):
    __slots__ = ("changes",)
    __reduce_ex__ = Dict.__reduce_ex__


for _table in (List, Dict):
    for _name in (
        *("__setitem__", "__delitem__", "__iadd__", "__imul__", "__ior__"),
        *("append", "clear", "extend", "insert", "pop", "popitem", "remove", "reverse"),
        *("setdefault", "sort", "update"),
    ):
        if hasattr(_table, _name):
            setattr(_table, _name, _marking(getattr(_table, _name)))


def _table_of(value: Any, changes: set, known: dict[int, Any]) -> Any:
    kind = type(value)
    if kind not in (list, dict, tuple):
        return value
    if id(value) in known:
        return known[id(value)][1]
    if kind is dict:
        table = Dict((key, _table_of(item, changes, known)) for key, item in value.items())
    else:
        table = (List if kind is list else tuple)(_table_of(item, changes, known) for item in value)
    if kind is tuple:
        table = value if all(new is old for new, old in zip(table, value)) else table
    else:
        table.changes = changes
    known[id(value)] = (value, table)
    return table


def _watch_tables(names: MutableMapping[str, Any], changes: set, known: dict[int, Any]) -> dict[str, Any]:
    return {
        name: table
        for name, value in names.items()
        if not name.startswith(("__", "CURRENC")) and (table := _table_of(value, changes, known)) is not value
    }


def watch_language(converter: type) -> set:
    """Notice from now on when a program changes the words in the module or the class of a language.

    The set that this returns stays empty until then.
    """
    module = sys.modules[converter.__module__]
    if module not in _changes:
        changes = _changes[module] = set()
        known: dict[int, Any] = {}
        vars(module).update(_watch_tables(vars(module), changes, known))
        for name, table in _watch_tables(vars(converter), changes, known).items():
            type.__setattr__(converter, name, table)
        _originals[module] = dict(vars(module))
        module.__class__ = _Module
    return _changes[module]


def watch_fields(converter: Any, names: tuple[str, ...]) -> None:
    """Notice from now on when a program changes these lists and dictionaries of one converter."""
    fields = vars(converter)
    known: dict[int, Any] = {}
    fields.update((name, _table_of(fields[name], set(), known)) for name in names)
