"""Hands work to the Rust code, unless the program changed the library: then it gets what the original does."""

from __future__ import annotations

import builtins
import warnings
from types import ModuleType

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable, Collection
    from typing import Any

try:
    from oxiport_chardet import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_chardet import _plain as _core

_MISSING = object()

_replaced: set[tuple[str, str]] = set()
_originals: dict[tuple[str, str], Any] = {}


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


def watch(module: ModuleType, names: Collection[str] | None = None) -> None:
    """Notice from now on when a program replaces something in the module, or only the given names in it."""
    module.__class__ = _Module
    for name, value in vars(module).items():
        if names is None or name in names:
            _originals[module.__name__, name] = value


def _run(work: Callable[..., Any], arguments: tuple[Any, ...], stacklevel: int) -> Any:
    """Return what the Rust code finds, or `None` if Python has to do it."""
    found = NotImplemented if _replaced else work(*arguments)
    if found is NotImplemented:
        return None
    result, excluded = found
    if excluded is not None:
        index = 3 if excluded == "no_match_encoding" else 4
        warnings.warn(
            f"{excluded} {arguments[1][index]!r} is excluded by "
            f"include_encodings/exclude_encodings; returning encoding=None",
            UserWarning,
            stacklevel=stacklevel,
        )
    return result


def _to_dict(found: tuple[str | None, float, str | None, str | None]) -> dict[str, Any]:
    encoding, confidence, language, mime_type = found
    return {"encoding": encoding, "confidence": confidence, "language": language, "mime_type": mime_type}


def detect(window: bytes, choice: tuple[Any, ...], is_truncated: bool) -> dict[str, Any] | None:
    """Return the best answer. Warnings point to the caller of the function that calls this one."""
    found = _run(_core.detect, (window, choice, is_truncated), 4)
    return None if found is None else _to_dict(found)


def rank(
    window: bytes, choice: tuple[Any, ...], is_truncated: bool, is_full: bool, stacklevel: int = 4
) -> list[dict[str, Any]] | None:
    """Return all answers. Warnings point to the caller of the function that calls this one."""
    found = _run(_core.rank, (window, choice, is_truncated, is_full), stacklevel)
    return None if found is None else list(map(_to_dict, found))
