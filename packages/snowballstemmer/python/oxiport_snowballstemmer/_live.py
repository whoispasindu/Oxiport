"""Hands work to the Rust code, unless the program changed the library: then the Python code does it."""

from __future__ import annotations

import gc
import sys

from .among import Among

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable, Iterable
    from typing import Any

try:
    from oxiport_snowballstemmer import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_snowballstemmer import _plain as _core

__version__ = _core.__version__

engine = _core.Engine()


def _names(cls: type) -> dict[str, Any]:
    """Return the dictionary behind `cls.__dict__`, which is quicker to read."""
    return gc.get_referents(cls.__dict__)[0]


def _record(cls: type) -> tuple[type, dict[str, Any], dict[str, Any], list[Any], list[Any]]:
    tables = [value for value in vars(cls).values() if type(value) in (list, set)]
    return cls, vars(sys.modules[cls.__module__]), _names(cls), tables, [table.copy() for table in tables]


def _watch_entries(tables: Iterable[Any]) -> None:
    """Leave everything to Python as long as an entry of a table is not as it was."""
    entries = {id(entry) for table in tables if type(table) is list for entry in table}
    originals: dict[int, dict[str, Any]] = {}
    changed: set[int] = set()
    pause = engine.pause

    def change(entry: Among, act: Callable[[], None]) -> None:
        key = id(entry)
        if key not in entries:
            act()
            return
        original = originals.setdefault(key, dict(vars(entry)))
        act()
        now = vars(entry)
        is_same = now.keys() == original.keys() and all(now[name] is value for name, value in original.items())
        if is_same and type(entry) is Among:
            changed.discard(key)
        else:
            changed.add(key)
        pause(bool(changed))

    def set_attribute(self: Among, name: str, value: Any) -> None:
        change(self, lambda: super(Among, self).__setattr__(name, value))

    def delete_attribute(self: Among, name: str) -> None:
        change(self, lambda: super(Among, self).__delattr__(name))

    Among.__setattr__ = set_attribute
    Among.__delattr__ = delete_attribute


def watch(base: type, classes: Iterable[type]) -> None:
    """Take the library as it is now for the unchanged one, and notice changes from here on."""
    records = [_record(cls) for cls in classes]
    _watch_entries(table for *_, tables, _ in records for table in tables)
    engine.watch([_names(base), _names(Among), vars(sys.modules[base.__module__])], records)
