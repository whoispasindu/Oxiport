"""Decides which arguments the Rust code can take, and does some steps the way Python code does them."""

from __future__ import annotations

import io
from collections import OrderedDict, defaultdict
from functools import cache
from xml.parsers import expat

TYPE_CHECKING = False
if TYPE_CHECKING:
    from types import TracebackType
    from typing import Any, NoReturn

LONGEST_IN_MEMORY = 1 << 30

_ParserCreate = expat.ParserCreate
_STREAMING = frozenset(["item_callback", "item_depth", "postprocessor"])
_METHODS = frozenset(["flush", "read", "seek", "seekable", "tell", "write"])


@cache
def types_to_write() -> tuple[tuple[type, ...], tuple[type, ...]]:
    """Give the types that Rust can write besides the built-in ones: plain values and dictionaries."""
    from datetime import date
    from decimal import Decimal

    return (date, Decimal), (defaultdict, OrderedDict)


def is_expat(module: Any) -> bool:
    """Tell whether this is Python's own XML parser, unchanged."""
    return module is expat and expat.ParserCreate is _ParserCreate


def is_plain_file(file: Any) -> bool:
    """Tell whether these are bytes in memory or in a file on disk, with nothing of the program in between."""
    if type(file) in (io.BufferedReader, io.BufferedWriter):
        return type(file.raw) is io.FileIO and _METHODS.isdisjoint(vars(file))
    return type(file) is io.BytesIO and _METHODS.isdisjoint(vars(file))


def can_write_at_once(output: Any, encoding: Any) -> bool:
    """Tell whether nobody can notice that a document is written in one piece and not in many."""
    if output is None:
        return True
    if type(output) is io.StringIO:
        return _METHODS.isdisjoint(vars(output))
    if type(output) is io.TextIOWrapper:
        is_buffered = not (output.line_buffering or output.write_through)
        is_utf8 = output.encoding.lower() in ("utf-8", "utf8")
        return is_utf8 and is_buffered and _METHODS.isdisjoint(vars(output)) and is_plain_file(output.buffer)
    return encoding in ("utf-8", "UTF-8") and is_plain_file(output)


def changes_line_ends(output: Any, document: str) -> bool:
    """Tell whether the output may treat line ends differently if they come in one piece."""
    return type(output) is io.StringIO and "\r" in document


def unpack_pair(result: Any) -> tuple[Any, Any]:
    """Take a pair apart."""
    key, data = result
    return key, data


def choose(chooser: Any, path: list[Any], key: Any, value: Any) -> Any:
    """Ask a container or a function of the program whether to force something for an element."""
    if not chooser:
        return False
    try:
        return key in chooser
    except TypeError:
        return chooser(path[:-1], key, value)


def stop(interrupted: type[Exception]) -> NoReturn:
    """End the parsing for a callback that said so."""
    raise interrupted


class Source:
    """The document to parse. A file that turns out to need Python goes back to where it was."""

    def __init__(self, xml_input: Any, options: dict[str, Any]) -> None:
        self.document = xml_input
        self.is_file = False
        self.result: Any = NotImplemented
        self._file = xml_input
        self._position = 0
        if _STREAMING.isdisjoint(options):
            self._read()

    def _read(self) -> None:
        try:
            if is_plain_file(self._file) and self._file.seekable():
                self._position = self._file.tell()
                self.is_file = True
                length = self._file.seek(0, io.SEEK_END) - self._position
                self._file.seek(self._position)
                if length < LONGEST_IN_MEMORY:
                    self.document = self._file.read()
        except (OSError, ValueError):
            self.document = self._file

    def __enter__(self) -> Source:
        return self

    def __exit__(
        self, kind: type[BaseException] | None, error: BaseException | None, traceback: TracebackType | None
    ) -> None:
        if self.is_file and self.result is NotImplemented:
            self._file.seek(self._position)
