"""Connects the Python code to the Rust code.

Everything that `library` has gives nothing when the original code has to do the work.
"""

import functools
import json

from oxiport_jsonpatch._guard import is_same


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name):
        return lambda *arguments: None


library = _Nothing()
_loads = None
_fast_loads = None


def loader(loads):
    """`loads`, or something faster that gives the same for JSON texts."""
    if loads is _loads and library.keeps_loader():
        return _fast_loads
    return loads


def start(module):
    """Get ready, when the library is loaded completely. `module` has its names."""
    global library, _loads, _fast_loads
    module["__oxiport_version__"] = None
    try:
        from oxiport_jsonpatch import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    module["__oxiport_version__"] = _core.__version__
    if not _core.is_home():
        return
    library = _core.Library(module, is_same)
    _loads = module["_jsonloads"]
    _fast_loads = functools.partial(json.loads, object_pairs_hook=library.multidict)
