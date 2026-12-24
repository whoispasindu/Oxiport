"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

import sys
from collections.abc import Iterable
from typing import Any

_KEPT_BY_PYTHON = frozenset(
    (
        "__annotations__",
        "__annotate__",
        "__annotate_func__",
        "__annotations_cache__",
        "__conditional_annotations__",
        "__slotnames__",
        "__warningregistry__",
    )
)


class Guard:
    """Modules, the classes in them, and the dictionaries in the modules."""

    def __init__(self, modules: Iterable[str]) -> None:
        self.live: list[Any] = []
        for name in modules:
            module = vars(sys.modules[name])
            self.live.append(module)
            values = list(module.values())
            self.live += [vars(cls) for cls in values if isinstance(cls, type) and cls.__module__ == name]
            self.live += [value for key, value in list(module.items()) if type(value) is dict and key[:2] != "__"]
        self.saved = [dict(live) for live in self.live]

    def is_unchanged(self) -> bool:
        """Whether all of them have the same names and values as when the library was loaded."""
        try:
            return self.live == self.saved or all(map(_is_same, self.live, self.saved))
        except Exception:
            return False


def _is_same(live: Any, saved: dict[str, Any]) -> bool:
    """Whether nothing is new apart from what Python itself keeps in modules and classes."""
    now = dict(live)
    names = now.keys() | saved.keys()
    if any(name not in now or name not in saved or now[name] != saved[name] for name in names - _KEPT_BY_PYTHON):
        return False
    saved.clear()
    saved.update(now)
    return True
