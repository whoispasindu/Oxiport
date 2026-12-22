"""The time zones, which are unpacked from the Rust core when a program asks for them."""

from .. import _core, _live
from ..util import u

TIMEZONE_LONGEST_PREFIX = 9

_live.make_lazy(__name__, TIMEZONE_DATA=_core.timezone_data, **_live.submodules(__name__, "data", range(1)))
