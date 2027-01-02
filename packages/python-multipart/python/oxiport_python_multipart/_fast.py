"""Connects the Python classes to the compiled library."""

from ._guard import is_same


class _Nothing:
    """Uses the original methods when the extension belongs to another interpreter."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
__oxiport_version__ = "0.1.0"


def start(module):
    """Save the original classes after the module has finished loading."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return
    __oxiport_version__ = _core.__version__
    if _core.is_home():
        library = _core.Library(module, is_same)
