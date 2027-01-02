"""Notices when a program has changed something that the Rust code repeats."""

from types import ModuleType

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


def _is_part(package, name):
    """Whether Python added `name` when a program imported that module of the package."""
    value = package[name]
    return isinstance(value, ModuleType) and value.__name__ == f"{package.get('__name__')}.{name}"


def _is_deprecated(now, saved, name):
    """Whether `name` was lazily cached by `_warn_deprecation` or `__getattr__`."""
    deprecated = f"_DEPRECATED_{name}"
    if deprecated in saved and now[name] is saved[deprecated]:
        return True
    return name == "OptionsType" and now.get("__name__") == "oxiport_prettytable.prettytable"


def is_same(live, saved):
    """Whether nothing is new apart from what Python itself adds to modules and classes."""
    try:
        now = dict(live)
        names = now.keys() | saved.keys()
        for name in names - _KEPT_BY_PYTHON:
            if name not in saved and (_is_part(now, name) or _is_deprecated(now, saved, name)):
                continue
            if name not in now and _is_deprecated(saved, saved, name):
                continue
            if name not in now or name not in saved or now[name] is not saved[name]:
                return False
    except Exception:
        return False
    saved.clear()
    saved.update(now)
    return True
