"""Hands work to the Rust code, unless the program changed the library: then it gets what the original does."""

from __future__ import annotations

import builtins
import json
import sys
from contextlib import suppress
from io import StringIO, TextIOWrapper
from types import ModuleType

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

try:
    from . import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from . import _plain as _core

__version__ = _core.__version__

_MISSING = object()
_JSON_NAMES = {
    json: ("loads", "load", "dumps", "JSONDecoder", "JSONEncoder", "_default_decoder", "_default_encoder"),
    json.JSONDecoder: ("decode", "raw_decode"),
    json.JSONEncoder: ("encode", "iterencode"),
}
_SMALL_CHUNKS = range(2, 1024)

_replaced: set[tuple[str, str]] = set()
_originals: dict[tuple[str, str], Any] = {}
_rust = _core.Repairer([], [], json.loads, json.dumps)


def _note(module: ModuleType, name: str, value: Any) -> None:
    key = (module.__name__, name)
    if key not in _originals and not hasattr(builtins, name):
        return
    if value is _originals.get(key, _MISSING):
        _replaced.discard(key)
    else:
        _replaced.add(key)
    _rust.pause(bool(_replaced))


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(self, name, _MISSING)


def _is_original(name: str, value: Any) -> bool:
    module = getattr(value, "__module__", None) or ""
    if module.partition(".")[0] != "json" or not name.startswith("_default"):
        return module.partition(".")[0] == "json"
    fresh = vars(type(value)())
    return all(vars(value)[key] == fresh[key] for key in fresh.keys() - {"memo", "scan_once"})


def watch(names: list[str], classes: list[type]) -> None:
    """Notice from now on when a program changes something in these modules and classes."""
    global _rust
    collections = []
    for name in names:
        module = sys.modules[name]
        module.__class__ = _Module
        _originals.update({(name, key): value for key, value in vars(module).items()})
        collections += [
            (value, value.copy())
            for key, value in vars(module).items()
            if key.isupper() and isinstance(value, (list, dict, set))
        ]
    watched = [
        (attributes, name, attributes.get(name))
        for owner, names in _JSON_NAMES.items()
        for attributes in [getattr(owner, "__dict__", {})]
        for name in names
    ]
    _replaced.update(("json", name) for _, name, value in watched if not _is_original(name, value))
    for owner in classes:
        attributes = vars(owner)
        watched += [
            (attributes, name, value)
            for name, value in attributes.items()
            if name == "__init__" or not name.startswith("__")
        ]
    _rust = _core.Repairer(watched, collections, json.loads, json.dumps)
    _rust.pause(bool(_replaced))


def repair(text: Any, flags: tuple[Any, ...], dumps_args: dict[str, Any]) -> Any:
    """Repair a text, or return `NotImplemented` if the original code has to do it."""
    return _rust.repair(text, flags, dumps_args)


def repair_file(file: Any, chunk_length: Any, flags: tuple[Any, ...], dumps_args: dict[str, Any]) -> Any:
    """Repair the rest of a file, or return `NotImplemented` and leave the file as it was."""
    is_plain = type(file) in (TextIOWrapper, StringIO) and vars(file).keys() <= {"mode"}
    is_plain = is_plain and type(chunk_length) is int and chunk_length not in _SMALL_CHUNKS
    if not is_plain or not _rust.is_ready():
        return NotImplemented
    try:
        start = file.tell()
    except Exception:
        return NotImplemented
    text = None
    with suppress(UnicodeError):
        text = file.read()
    result = _rust.repair(text, flags, dumps_args)
    if result is NotImplemented:
        file.seek(start)
    return result
