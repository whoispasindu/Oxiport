"""The names of the regions, which are unpacked from the Rust core when a program asks for them."""

from .. import _core


def __getattr__(name):
    if name != "LOCALE_DATA":
        raise AttributeError("module %r has no attribute %r" % (__name__, name))
    value = globals()[name] = _core.locale_data()
    return value
