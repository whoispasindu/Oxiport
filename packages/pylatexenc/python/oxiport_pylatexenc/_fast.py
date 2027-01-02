"""Connect the original Python classes to the Rust extension."""

from ._guard import is_same


class _Nothing:
    """Use the Python methods until the extension is ready."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
__oxiport_version__ = "0.1.0"


def start(walker, specs, encoder):
    """Save the original bindings in the extension's home interpreter."""
    global library
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return
    if _core.is_home():
        library = _core.Library(walker, specs, encoder, is_same)
