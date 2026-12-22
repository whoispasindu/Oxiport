"""The carriers, which are unpacked from the Rust core when a program asks for them."""

from .. import _core

CARRIER_LONGEST_PREFIX = 9


def __getattr__(name):
    if name != "CARRIER_DATA":
        raise AttributeError("module %r has no attribute %r" % (__name__, name))
    value = globals()[name] = _core.carrier_data()
    return value
