"""The names of the regions, which are unpacked from the Rust core when a program asks for them."""

from .. import _core, _live
from ..util import u

_live.make_lazy(__name__, LOCALE_DATA=_core.locale_data)
