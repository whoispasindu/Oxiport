"""Notices when a program changes parts of the library, so that it gets what the original does then."""

import builtins
import gc
import sys
from types import ModuleType

from oxiport_sqlparse import _core

_MISSING = object()
_WRITTEN_BY_PYTHON = frozenset(
    ["__annotations__", "__annotations_cache__", "__annotate__", "__annotate_func__", "__slotnames__"]
)
_originals = {}
_contents = []
_same = None
replaced = set()


def _note(module, name, value):
    originals = _originals.get(module)
    if originals is None or (name not in originals and not hasattr(builtins, name)):
        return
    if value is originals.get(name, _MISSING):
        replaced.discard((module, name))
    else:
        replaced.add((module, name))


class Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name, value):
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name):
        super().__delattr__(name)
        _note(self, name, _MISSING)


def watch_modules(names, except_for):
    """Notice from now on when a program replaces something in these modules."""
    for name in names:
        module = sys.modules[name]
        module.__class__ = Module
        _originals[module] = {name: value for name, value in vars(module).items() if name not in except_for}


def watch_classes(classes):
    """Notice from now on when a program changes something in these classes."""
    global _same
    _contents.extend((vars(cls), dict(vars(cls))) for cls in classes)
    _same = _core.Contents([gc.get_referents(vars(cls))[0] for cls in classes], list(_WRITTEN_BY_PYTHON))


def _by_the_library(mapping):
    return {key: value for key, value in mapping.items() if key not in _WRITTEN_BY_PYTHON}


def is_changed(count):
    """Tell whether the modules or the first ``count`` classes differ from what the library defines."""
    if replaced:
        return True
    if _same.are_same(count):
        return False
    for mapping, original in _contents[:count]:
        if mapping != original and _by_the_library(mapping) != _by_the_library(original):
            return True
    return False
