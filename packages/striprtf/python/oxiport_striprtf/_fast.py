"""Connects the Python functions to the compiled library."""

from ._guard import is_same


class _Nothing:
    """Uses the original functions when the extension belongs to another interpreter."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
__oxiport_version__ = "0.1.0"


def start(module):
    """Save the original module bindings after loading has finished."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return __oxiport_version__
    __oxiport_version__ = _core.__version__
    if _core.is_home():
        library = _core.Library(module, is_same)
    return __oxiport_version__
