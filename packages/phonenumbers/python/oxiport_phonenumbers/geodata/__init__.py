"""The places of the geocoder, which are unpacked from the Rust core when a program asks for them."""

from .. import _core, _live
from ..util import u

GEOCODE_LONGEST_PREFIX = 9

_live.make_lazy(__name__, GEOCODE_DATA=_core.geocode_data, **_live.submodules(__name__, "data", range(27)))
