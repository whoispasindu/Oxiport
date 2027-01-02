"""Connects the Python classes to the compiled library."""

import xml.etree.ElementTree as _element_tree

from . import _input
from ._guard import is_same


class _Nothing:
    """Uses the original methods when the extension belongs to another interpreter."""

    def __getattr__(self, name):
        return lambda *args: None


_nothing = _Nothing()
library = _nothing
_etrees = []
__oxiport_version__ = "0.1.0"


def note_etree(builder_class, implementation):
    """Register standard xml.etree.ElementTree builder classes with Rust."""
    if implementation is _element_tree:
        _etrees.append(builder_class)
        if len(_etrees) > 16:
            del _etrees[:-16]
        if library is not _nothing:
            library.add_etree(builder_class)


def start(package):
    """Save the original classes after the package has finished loading."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return
    __oxiport_version__ = _core.__version__
    if _core.is_home():
        library = _core.Library(package, is_same, _element_tree, _input)
        for builder_class in _etrees:
            library.add_etree(builder_class)
