"""Notices when a program changes parts of the library, so that it gets what the original does then."""

import builtins
import sys
from types import ModuleType

_MISSING = object()
_WRITTEN_BY_PYTHON = frozenset(
    ["__annotations__", "__annotations_cache__", "__annotate__", "__annotate_func__", "__slotnames__"]
)
_originals = {}
_contents = []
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


def watch_contents(*mappings):
    """Notice from now on when a program changes these mappings, which can be the ``vars`` of a class."""
    _contents.extend((mapping, dict(mapping)) for mapping in mappings)


def _by_the_library(mapping):
    return {key: value for key, value in mapping.items() if key not in _WRITTEN_BY_PYTHON}


def is_changed():
    """Tell whether anything differs from what the library defines."""
    if replaced:
        return True
    for mapping, original in _contents:
        if mapping != original and _by_the_library(mapping) != _by_the_library(original):
            return True
    return False
