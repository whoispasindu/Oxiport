"""Notices when a program has changed something that the Rust code repeats.

A new `__eq__` does not count: neither the original code nor the Rust code compares these objects.
"""

from types import ModuleType

_HARMLESS = frozenset(
    (
        "__doc__",
        "__eq__",
        "__annotations__",
        "__annotate__",
        "__annotate_func__",
        "__annotations_cache__",
        "__conditional_annotations__",
        "__slotnames__",
        "__warningregistry__",
    )
)


def _is_part(package, name):
    """Whether Python added `name` when a program imported that module of the package."""
    value = package[name]
    return isinstance(value, ModuleType) and value.__name__ == f"{package.get('__name__')}.{name}"


def is_same(live, saved):
    """Whether nothing is new apart from what Python itself adds to modules and classes."""
    try:
        now = dict(live)
        names = now.keys() | saved.keys()
        for name in names - _HARMLESS:
            if name not in saved and _is_part(now, name):
                continue
            if name not in now or name not in saved or now[name] is not saved[name]:
                return False
    except Exception:
        return False
    saved.clear()
    saved.update(now)
    return True
