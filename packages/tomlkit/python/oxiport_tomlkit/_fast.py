"""Does whole jobs with the Rust code, or says that the original code has to do them.

The other modules import this one, so it finds them only when all of them are there.
"""

from __future__ import annotations

import sys
from typing import Any

from oxiport_tomlkit._guard import Guard

try:
    from oxiport_tomlkit import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

__oxiport_version__ = "0.1.0"
_MODULES = (
    "_compat",
    "_types",
    "_utils",
    "items",
    "container",
    "source",
    "toml_document",
    "parser",
    "api",
)
_ROOM = 400
_containers: tuple[type, ...] = ()
_library: Any = None
_guard: Any = None


def start() -> None:
    """Get ready, when the library is loaded completely."""
    global _containers, _library, _guard
    if _core is None:
        return
    from oxiport_tomlkit import container, items, toml_document
    from oxiport_tomlkit._utils import parse_rfc3339
    from oxiport_tomlkit.exceptions import TOMLKitError

    names = {**vars(items), **vars(container), "TOMLDocument": toml_document.TOMLDocument}
    names.update((kind.name, kind) for kind in (*items.StringType, *items.KeyType))
    names.update((kind.__name__, kind.__new__) for kind in (object, dict, list, str, int, float))
    names.update(parse_rfc3339=parse_rfc3339, to_int=int, TOMLKitError=TOMLKitError)
    _guard = Guard([f"oxiport_tomlkit.{name}" for name in _MODULES])
    _library = _core.Library(names)
    _containers = container.Container, toml_document.TOMLDocument


def _is_ready() -> bool:
    """Whether the library is as it was, and enough of the stack is left for what the original does."""
    if _library is None or not _guard.is_unchanged():
        return False
    try:
        sys._getframe(max(sys.getrecursionlimit() - _ROOM, 0))
    except ValueError:
        return True
    return False


def parse(text: Any) -> Any:
    """Do what `Parser(text).parse()` does. Gives nothing if the Rust code can not do it."""
    if type(text) not in (str, bytes) or not _is_ready():
        return None
    if type(text) is bytes:
        try:
            text = text.decode()
        except UnicodeDecodeError:
            return None
    return _library.parse(text)


def as_string(container: Any) -> Any:
    """Do what `Container.as_string` does. Gives nothing if the Rust code can not do it."""
    if type(container) not in _containers or not _library.is_large(container) or not _is_ready():
        return None
    return _library.write(container)


def unwrap(container: Any) -> Any:
    """Do what `Container.unwrap` does. Gives nothing if the Rust code can not do it."""
    if type(container) not in _containers or not _library.is_large(container) or not _is_ready():
        return None
    return _library.unwrap(container)


def dumps(data: Any, sort_keys: Any) -> Any:
    """Do what `item(data, _sort_keys=sort_keys).as_string()` does. Gives nothing if the Rust code can not do it."""
    if type(data) is not dict or type(sort_keys) is not bool or not _is_ready():
        return None
    return _library.write_plain(data, sort_keys)
