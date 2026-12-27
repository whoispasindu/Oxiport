"""Notices when a program has changed something that the Rust code repeats."""

from types import ModuleType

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


class Watched:
    """Modules and classes, and what their names stood for when the library was loaded."""

    def __init__(self, *owners):
        self._saved = [(vars(owner), dict(vars(owner))) for owner in owners]

    def is_same(self):
        """Whether nothing is new apart from what Python itself adds to modules and classes."""
        try:
            return all(_is_same(dict(live), saved) for live, saved in self._saved)
        except Exception:
            return False


def _is_same(now, saved):
    for name, value in now.items():
        if name in saved:
            if saved[name] is not value and name not in _KEPT_BY_PYTHON:
                return False
        elif name not in _KEPT_BY_PYTHON and not _is_part(now, name):
            return False
    return not saved.keys() - now.keys() - _KEPT_BY_PYTHON


def _is_part(package, name):
    """Whether Python added `name` when a program imported that module of the package."""
    value = package[name]
    return isinstance(value, ModuleType) and value.__name__ == f"{package.get('__name__')}.{name}"
