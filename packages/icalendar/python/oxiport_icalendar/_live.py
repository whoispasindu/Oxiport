"""Notices when a program replaces parts of the library, so that it gets what the original does then."""

import builtins
import sys
from types import ModuleType

_MISSING = object()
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
