"""Connects the Python classes to the compiled library."""

from io import BufferedReader, BytesIO, FileIO, StringIO, TextIOWrapper

from ._guard import is_same


class _Nothing:
    """Uses the original methods when the extension belongs to another interpreter."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
_list_len = list.__len__
exact_type = type
__oxiport_version__ = "0.1.0"


def length(obj):
    """The underlying list length, or zero when a method is called unbound."""
    try:
        return _list_len(obj)
    except TypeError:
        return 0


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
        streams = (StringIO, list, tuple, type(iter([])), type(iter(())))
        files = (TextIOWrapper, BufferedReader, FileIO, BytesIO)
        library = _core.Library(module, is_same, streams, files)
