"""Connects the Python modules to the compiled library."""

import sys
from types import ModuleType

from ._guard import is_same


class _Nothing:
    """Uses the original methods when the extension belongs to another interpreter."""

    def __getattr__(self, name):
        return lambda *args: None


parsing = _Nothing()
iso = _Nothing()
rules = _Nothing()
deltas = _Nothing()
__oxiport_version__ = "0.1.0"
_core_mod = None
_checked = False


def _core():
    global _core_mod, _checked, __oxiport_version__
    if _checked:
        return _core_mod
    _checked = True
    try:
        from . import _core as loaded
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return None
    __oxiport_version__ = loaded.__version__
    if loaded.is_home():
        _core_mod = loaded
    return _core_mod


def _is_same_rrule(live, saved):
    now = dict(live)
    for name in ("easter", "parser"):
        value = now.get(name)
        expected = f"oxiport_dateutil.{name}"
        if saved.get(name) is None and isinstance(value, ModuleType) and value.__name__ == expected:
            saved[name] = value
    return is_same(live, saved)


def start_parsing(name):
    """Connect `parser._parser` to the compiled library."""
    global parsing
    core = _core()
    module = sys.modules.get(name)
    if core is not None and module is not None:
        parsing = core.Parsing(module, is_same)


def start_iso(name):
    """Connect `parser.isoparser` to the compiled library."""
    global iso
    core = _core()
    module = sys.modules.get(name)
    if core is not None and module is not None:
        iso = core.Iso(module, is_same)


def start_rules(name):
    """Connect `rrule` to the compiled library."""
    global rules
    core = _core()
    module = sys.modules.get(name)
    if core is not None and module is not None:
        rules = core.Rules(module, _is_same_rrule)


def start_deltas(name):
    """Connect `relativedelta` to the compiled library."""
    global deltas
    core = _core()
    module = sys.modules.get(name)
    if core is not None and module is not None:
        deltas = core.Deltas(module, is_same)
