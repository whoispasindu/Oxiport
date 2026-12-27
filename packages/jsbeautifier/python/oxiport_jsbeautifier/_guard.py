"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

from operator import itemgetter

from .core import (
    directives,
    inputscanner,
    options,
    output,
    pattern,
    templatablepattern,
    token,
    tokenizer,
    tokenstream,
    whitespacepattern,
)
from .javascript import acorn, beautifier
from .javascript import options as js_options
from .javascript import tokenizer as js_tokenizer

_MODULES = (
    directives,
    inputscanner,
    output,
    pattern,
    templatablepattern,
    token,
    tokenizer,
    tokenstream,
    whitespacepattern,
    acorn,
    beautifier,
    js_tokenizer,
    options,
    js_options,
)
_KEPT_BY_PYTHON = frozenset(
    ("__annotations__", "__annotate__", "__annotate_func__", "__annotations_cache__", "__doc__", "__slotnames__")
)


def _names(module: object) -> tuple:
    found = vars(module)
    names = [name for name in found if name[:2] != "__"]
    get = itemgetter(*names)
    return found, get, get(found), frozenset(names)


def _has_new_names(module: dict, names: frozenset[str]) -> bool:
    """Whether a program put something into a module, which can hide a built-in function there."""
    return any(name[:2] != "__" and name not in names for name in list(module))


def _classes() -> list:
    return [
        value
        for module in _MODULES
        for value in vars(module).values()
        if isinstance(value, type) and value.__module__ == module.__name__
    ]


_NAMES = [_names(module) for module in _MODULES]
_SIZES = [len(vars(module)) for module in _MODULES]
_CLASSES = [(vars(cls), dict(vars(cls))) for cls in _classes()]
_LIVE = [
    value
    for space in [vars(module) for module in _MODULES] + [vars(cls) for cls in _classes()]
    for value in space.values()
    if type(value) in (list, dict, set)
]
_LIVE += [vars(js_tokenizer.TOKEN), vars(tokenizer.TOKEN), vars(js_tokenizer.directives_core)]
_COPIES = [type(value)(value) for value in _LIVE]


def _is_same(found: object, saved: dict) -> bool:
    """Whether a class is as it was, apart from what Python itself keeps in classes."""
    if {key: found[key] for key in found.keys() - _KEPT_BY_PYTHON} != {
        key: saved[key] for key in saved.keys() - _KEPT_BY_PYTHON
    }:
        return False
    for key in _KEPT_BY_PYTHON:
        saved.pop(key, None)
    saved.update({key: found[key] for key in found.keys() & _KEPT_BY_PYTHON})
    return True


def _have_same_names() -> bool:
    """Whether nothing is new in the modules apart from what Python itself keeps there."""
    sizes = [len(space) for space, _, _, _ in _NAMES]
    if sizes != _SIZES:
        if any(_has_new_names(space, names) for space, _, _, names in _NAMES):
            return False
        _SIZES[:] = sizes
    return True


def is_unchanged() -> bool:
    """Whether the library still does what the Rust code does."""
    try:
        for space, get, values, _ in _NAMES:
            if get(space) != values:
                return False
    except KeyError:
        return False
    if _LIVE != _COPIES or not _have_same_names():
        return False
    return all(found == saved or _is_same(found, saved) for found, saved in _CLASSES)
