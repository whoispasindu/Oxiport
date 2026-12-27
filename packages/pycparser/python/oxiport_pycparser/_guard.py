"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

from typing import Any

_KEPT_BY_PYTHON = frozenset(
    (
        "__annotations__",
        "__annotate__",
        "__annotate_func__",
        "__annotations_cache__",
        "__conditional_annotations__",
        "__doc__",
        "__slotnames__",
        "__warningregistry__",
    )
)


def is_same(live: Any, saved: dict[str, Any]) -> bool:
    """Whether nothing is new apart from what Python itself keeps in modules and classes."""
    try:
        now = dict(live)
        names = now.keys() | saved.keys()
        for name in names - _KEPT_BY_PYTHON:
            if name not in now or name not in saved or now[name] is not saved[name]:
                return False
    except Exception:
        return False
    saved.clear()
    saved.update(now)
    return True
