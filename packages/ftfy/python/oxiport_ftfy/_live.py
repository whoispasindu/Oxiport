"""Hands work to the Rust code, unless the program changed the library: then it gets what the original does."""

from __future__ import annotations

import builtins
import html
from types import ModuleType

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable
    from typing import Any

try:
    from oxiport_ftfy import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_ftfy import _plain as _core

_MISSING = object()
_unescape = html.unescape

_replaced: set[tuple[str, str]] = set()
_originals: dict[tuple[str, str], Any] = {}
_tables: list[tuple[dict[int, Any], dict[int, Any], int, int]] = []
_settings: list[tuple[Any, Any]] = []


def _note(module: ModuleType, name: str, value: Any) -> None:
    key = (module.__name__, name)
    if key not in _originals and not hasattr(builtins, name):
        return
    if value is _originals.get(key, _MISSING):
        _replaced.discard(key)
    else:
        _replaced.add(key)


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(self, name, _MISSING)


def watch(modules: list[ModuleType], tables: list[dict[int, Any]], settings: list[Any]) -> None:
    """Notice from now on when a program replaces something in the modules, or changes a table or a setting."""
    _replaced.clear()
    for module in modules:
        module.__class__ = _Module
        _originals.update({(module.__name__, name): value for name, value in vars(module).items()})
    _tables[:] = [(table, table.copy(), len(table), next(reversed(table))) for table in tables]
    _settings[:] = [(setting, setting.copy()) for setting in settings]


def is_changed() -> bool:
    """Tell whether the program changed how the library works. Changed values in tables are left out."""
    if _replaced or html.unescape is not _unescape:
        return True
    for table, _, size, last in _tables:
        if len(table) != size or next(reversed(table)) != last:
            return True
    for setting, original in _settings:  # noqa: SIM110
        if setting != original:
            return True
    return False


def are_tables_changed() -> bool:
    """Tell whether the program changed a table of characters."""
    return any(table != original for table, original, _, _ in _tables)


def run(work: Callable[..., Any], *arguments: Any) -> Any:
    """Return what the Rust code makes of the arguments, or `NotImplemented` if Python has to do it."""
    return NotImplemented if is_changed() else work(*arguments)
