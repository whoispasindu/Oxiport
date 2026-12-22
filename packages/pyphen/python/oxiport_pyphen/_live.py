"""Notices when a program replaces a helper of the library, so that it gets what the original does then."""

import builtins
import sys
from types import ModuleType

_MISSING = object()
_HELPERS = frozenset(["parse", "parse_hex", "ignored", "AlternativeParser", "DataInt"])
_originals = {}
replaced = set()


def _note(name, value):
    if name not in _HELPERS and not hasattr(builtins, name):
        return
    if value is _originals.get(name, _MISSING):
        replaced.discard(name)
    else:
        replaced.add(name)


class Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name, value):
        super().__setattr__(name, value)
        _note(name, value)

    def __delattr__(self, name):
        super().__delattr__(name)
        _note(name, _MISSING)


def remember(**helpers):
    """These are the library's own helpers."""
    _originals.update(helpers)


def watch(module_name):
    """Notice from now on when a program replaces something in a module."""
    sys.modules[module_name].__class__ = Module
