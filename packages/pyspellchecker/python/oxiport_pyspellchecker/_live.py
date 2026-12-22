"""Notices when a program replaces something in the library's modules, so that it gets what the original does then."""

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


def watch(module_name, *names):
    """Notice from now on when a program replaces one of these names in a module, or else any name that it has."""
    module = sys.modules[module_name]
    module.__class__ = Module
    _originals[module] = {name: getattr(module, name) for name in names or vars(module)}
