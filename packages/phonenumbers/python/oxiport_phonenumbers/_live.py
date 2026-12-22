"""Noticing when a program changes the library, so that it gets what the original does with that change."""

from functools import partial
from importlib import import_module
from itertools import islice
from operator import attrgetter
import sys
from types import ModuleType

from . import _core

_MISSING = object()
_ORIGINALS = {}
_FREE = {}
_LAZY = {}
_replaced = set()


def _note(owner, name, value):
    """Use the original Python code everywhere for as long as something is replaced."""
    originals = _ORIGINALS.get(owner)
    if originals is None or name in _FREE.get(owner, ()):
        return
    if value is originals.get(name, _MISSING):
        _replaced.discard((owner, name))
    else:
        _replaced.add((owner, name))
    _core.use_original(bool(_replaced))
    _core.forget()


class Module(ModuleType):
    """A module that makes some of its values when they are first used."""

    def __getattr__(self, name):
        make = _LAZY.get(self, {}).get(name)
        if make is None:
            raise AttributeError("module %r has no attribute %r" % (self.__name__, name))
        value = self.__dict__.setdefault(name, make())
        if self in _ORIGINALS:
            _ORIGINALS[self].setdefault(name, value)
        return value

    def __setattr__(self, name, value):
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name):
        super().__delattr__(name)
        _note(self, name, _MISSING)

    def __dir__(self):
        return sorted(set(self.__dict__).union(_LAZY.get(self, ())))


class WatchedClass(type):
    """A class that notices when its methods and attributes are replaced."""

    def __setattr__(cls, name, value):
        super().__setattr__(name, value)
        _note(cls, name, value)

    def __delattr__(cls, name):
        super().__delattr__(name)
        _note(cls, name, _MISSING)


class Registry(dict):
    """Metadata or functions that load it. Rust converts the metadata again after a change."""

    def __setitem__(self, key, value):
        if value is not None and (key in self or callable(value)):
            _core.forget()
        super().__setitem__(key, value)


def _forgetting(name):
    change = getattr(dict, name)

    def method(self, *args, **kwargs):
        _core.forget()
        return change(self, *args, **kwargs)

    method.__name__ = name
    return method


for _name in ("__delitem__", "__ior__", "clear", "pop", "popitem", "setdefault", "update"):
    if hasattr(dict, _name):
        setattr(Registry, _name, _forgetting(_name))


def make_lazy(name, **values):
    """Make values of a module with these functions when a program first asks for them."""
    module = sys.modules[name]
    module.__class__ = Module
    _LAZY[module] = values
    return module


def submodules(package, start, numbers):
    """Functions that import the submodules of a package whose names are a word and a number."""
    names = ["%s%s" % (start, number) for number in numbers]
    return {name: partial(import_module, "%s.%s" % (package, name)) for name in names}


def copy_replaced(name, source, names):
    """Take over values that a program put into another module before this one was imported."""
    values = import_module(source).__dict__
    sys.modules[name].__dict__.update((key, values[key]) for key in names if key in values)


def watch(name, free=()):
    """Notice when a program replaces something in a module, except for names that Rust looks up each time."""
    module = sys.modules[name]
    module.__class__ = Module
    _FREE[module] = free
    _ORIGINALS[module] = dict(module.__dict__)


def watch_class(cls):
    """Notice when a program replaces something in a class."""
    _ORIGINALS[cls] = dict(cls.__dict__)


def part(data, number):
    """The entries of one of the original's data files, which hold 10,000 each."""
    return dict(islice(data.items(), number * 10000, (number + 1) * 10000))
