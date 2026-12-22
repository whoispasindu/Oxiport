"""The time zones, which are unpacked from the Rust core when a program asks for them."""

from .. import _core

TIMEZONE_LONGEST_PREFIX = 9


def __getattr__(name):
    if name != "TIMEZONE_DATA":
        raise AttributeError("module %r has no attribute %r" % (__name__, name))
    value = globals()[name] = _core.timezone_data()
    return value
