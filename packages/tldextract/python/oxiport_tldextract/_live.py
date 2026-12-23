"""Hands work to the Rust code, unless the program changed the library: then it gets what the original does."""

from __future__ import annotations

import builtins
import logging
import sys
from importlib import import_module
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

rust = _core.Reader()

_LOGGERS = [
    "charset_normalizer",
    "filelock",
    "requests",
    "urllib3",
    "urllib3.connection",
    "urllib3.connectionpool",
    "urllib3.poolmanager",
    "urllib3.response",
    "urllib3.util.retry",
]
for _name in _LOGGERS:
    logging.getLogger(_name)

_MISSING = object()
_WATCHED = {
    "tldextract": [
        "ExtractResult",
        "Trie",
        "_decode_punycode",
        "_host_from_authority",
        "idna",
        "lenient_netloc",
        "looks_like_ip",
        "looks_like_ipv6",
    ],
    "remote": ["IP_RE", "_host_from_authority", "_schemeless_url", "looks_like_ip", "scheme_chars_set"],
}

_replaced: set[tuple[str, str]] = set()
_originals: dict[tuple[str, str], Any] = {}
_trie_parts: list[Any] = []


def _parts(trie: type) -> list[Any]:
    return [vars(trie).get(name) for name in ("__init__", "add_suffix", "create")]


def suffixes(trie: type, public: frozenset[str], private: frozenset[str]) -> Any:
    """The table for Rust, or nothing if the program changed how tries are built."""
    return _core.suffixes(public, private) if _parts(trie) == _trie_parts else None


class _Lazy:
    """Stands for a part of a library that takes long to import, until it is needed."""

    def __init__(self, module: str, name: str | None = None) -> None:
        self._place = (module, name)

    def _load(self) -> Any:
        module, name = self._place
        found = import_module(module)
        return getattr(found, name) if name else found

    def __getattr__(self, name: str) -> Any:
        return getattr(self._load(), name)

    def __call__(self, *arguments: Any, **options: Any) -> Any:
        return self._load()(*arguments, **options)


def is_needed(part: Any) -> bool:
    """Whether using this part of a library would import the library."""
    return isinstance(part, _Lazy) and part._place[0] not in sys.modules


FileAdapter = _Lazy("requests_file", "FileAdapter")
FileLock = _Lazy("filelock", "FileLock")
idna = _Lazy("idna")
requests = _Lazy("requests")


def _note(module: ModuleType, name: str, value: Any) -> None:
    key = (module.__name__, name)
    if key not in _originals and not hasattr(builtins, name):
        return
    if value is _originals.get(key, _MISSING):
        _replaced.discard(key)
    else:
        _replaced.add(key)
    rust.pause(bool(_replaced))


class _LazyName:
    """Gives programs the real library when they ask a module for it."""

    def __set_name__(self, owner: type, name: str) -> None:
        self._name = name

    def __get__(self, module: ModuleType, owner: type) -> Any:
        names = vars(module)
        if self._name not in names:
            raise AttributeError(f"module {module.__name__!r} has no attribute {self._name!r}")
        if isinstance(names[self._name], _Lazy):
            names[self._name] = names[self._name]._load()
            if (module.__name__, self._name) in _originals:
                _originals[module.__name__, self._name] = names[self._name]
        return names[self._name]

    def __set__(self, module: ModuleType, value: Any) -> None:
        vars(module)[self._name] = value

    def __delete__(self, module: ModuleType) -> None:
        if vars(module).pop(self._name, _MISSING) is _MISSING:
            raise AttributeError(self._name)


class _Module(ModuleType):
    """A module that notices when something in it is replaced."""

    FileAdapter = _LazyName()
    FileLock = _LazyName()
    idna = _LazyName()
    requests = _LazyName()

    def __setattr__(self, name: str, value: Any) -> None:
        super().__setattr__(name, value)
        _note(self, name, value)

    def __delattr__(self, name: str) -> None:
        super().__delattr__(name)
        _note(self, name, _MISSING)


def watch(name: str) -> None:
    """Start the Rust code for this module, and notice from now on when a program replaces something."""
    package = name.rpartition(".")[0]
    for part in ("cache", "remote", "suffix_list", "tldextract"):
        module = sys.modules[f"{package}.{part}"]
        module.__class__ = _Module
        for key in _WATCHED.get(part, []):
            _originals[module.__name__, key] = vars(module)[key]
    _trie_parts[:] = _parts(sys.modules[name].Trie)
    rust.start(vars(sys.modules[name]))
