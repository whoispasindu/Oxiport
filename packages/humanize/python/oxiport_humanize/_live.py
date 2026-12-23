"""Hands work to the Rust code, unless the program changed the library: then it gets what the original does."""

from __future__ import annotations

import builtins
import sys
from types import ModuleType

from oxiport_humanize import i18n

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

try:
    from oxiport_humanize import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_humanize import _plain as _core

__version__ = _core.__version__

_MISSING = object()

_replaced: set[tuple[str, str]] = set()
_originals: dict[tuple[str, str], Any] = {}


rust = _core.Humanizer(vars(i18n), i18n._TRANSLATIONS[None], i18n.gettext_module.GNUTranslations)


def _note(module: ModuleType, name: str, value: Any) -> None:
    key = (module.__name__, name)
    if key not in _originals and not hasattr(builtins, name):
        return
    if value is _originals.get(key, _MISSING):
        _replaced.discard(key)
    else:
        _replaced.add(key)
    rust.pause(bool(_replaced))


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(self, name, _MISSING)


def watch(name: str) -> None:
    """Notice from now on when a program replaces something in the module with this name."""
    module = sys.modules[name]
    module.__class__ = _Module
    _originals.update({(name, key): value for key, value in vars(module).items()})


watch(i18n.__name__)
