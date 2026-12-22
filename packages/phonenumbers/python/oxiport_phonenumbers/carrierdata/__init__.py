"""The carriers, which are unpacked from the Rust core when a program asks for them."""

from .. import _core, _live
from ..util import u

CARRIER_LONGEST_PREFIX = 9

_live.make_lazy(__name__, CARRIER_DATA=_core.carrier_data, **_live.submodules(__name__, "data", range(3)))
