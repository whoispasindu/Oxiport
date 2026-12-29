"""Call the compiled reader in its home interpreter."""

from . import formatting
from ._guard import is_same


class _Nothing:
    def __getattr__(self, name):
        return lambda *arguments: None


library = _Nothing()
_book = None


def cell_reader(book):
    """Very small bare streams cost less to read than to check for batching."""
    if type(book) is not _book:
        return None
    mem = object.__getattribute__(book, "__dict__").get("mem")
    if type(mem) is bytes and len(mem) < 128:
        return None
    return library.read_cells


def _same(live, saved):
    """initialise_book adds the formatting functions to Book on first use."""
    if saved.get("__module__") == "oxiport_xlrd.book" and "get_record_parts" in saved:
        for name in live.keys() - saved.keys():
            if name in vars(formatting) and live[name] is vars(formatting)[name] and callable(live[name]):
                saved[name] = live[name]
    return is_same(live, saved)


def start(book, sheet):
    """Save the definitions that the reader relies on."""
    global library, _book
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return "0.1.0"
    if _core.is_home():
        _book = book.Book
        library = _core.Library(vars(book), vars(sheet), _same)
    return _core.__version__
