"""Enable the native paths once all h11 modules have loaded."""

from . import _core
from ._guard import is_same


class _Nothing:
    def __getattr__(self, name):
        return _decline


def _decline(*args):
    return None


library = _Nothing()


def start():
    global library
    if _core.is_home():
        from . import _connection, _events, _headers, _readers, _receivebuffer, _state, _util, _writers

        modules = (_connection, _events, _headers, _readers, _receivebuffer, _state, _util, _writers)
        library = _core.Library(is_same, modules)
