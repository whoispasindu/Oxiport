"""Notices when a program changes parts of the library, so that it gets what the original does then."""

import builtins
import gc
import sys
from types import ModuleType

from oxiport_json5 import _core

_MISSING = object()
_WRITTEN_BY_PYTHON = frozenset(
    ["__annotations__", "__annotations_cache__", "__annotate__", "__annotate_func__", "__slotnames__"]
)
_originals = {}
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


def watch_modules(*names):
    """Notice from now on when a program replaces something in these modules."""
    for name in names:
        module = sys.modules[name]
        module.__class__ = Module
        _originals[module] = dict(vars(module))


def _by_the_library(mapping):
    return {key: value for key, value in mapping.items() if key not in _WRITTEN_BY_PYTHON}


class WatchedClass:
    """Notices when a program changes something in this class."""

    def __init__(self, cls):
        self._names = vars(cls)
        self._originals = dict(self._names)
        (names,) = gc.get_referents(self._names)
        self._contents = _core.Contents(names, list(_WRITTEN_BY_PYTHON))

    def is_changed(self):
        """Tell whether the class or anything in the library's modules differs from what the library defines."""
        if replaced:
            return True
        return not self._contents.are_same() and _by_the_library(self._names) != _by_the_library(self._originals)
