"""The places of the geocoder, which are unpacked from the Rust core when a program asks for them."""

from .. import _core

GEOCODE_LONGEST_PREFIX = 9


def __getattr__(name):
    if name != "GEOCODE_DATA":
        raise AttributeError("module %r has no attribute %r" % (__name__, name))
    value = globals()[name] = _core.geocode_data()
    return value
