"""Rust-powered drop-in replacement for Pyphen.

The API, the dictionaries and the fallback code come from Pyphen by CourtBouillon, Kozea and Wilbert Berendsen. This is
a changed version: a Rust core reads the dictionaries and searches the patterns.
"""

from __future__ import annotations

import contextlib
from pathlib import Path
from typing import TYPE_CHECKING, Any

try:
    from . import _core

    if not _core.is_home():
        from . import _plain as _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from . import _plain as _core

from . import _live

if TYPE_CHECKING:
    from collections.abc import Callable, Iterator
    from os import PathLike

VERSION = __version__ = __upstream_version__ = "0.19.0"
__oxiport_version__ = _core.__version__

__all__ = ("LANGUAGES", "Pyphen", "language_fallback")

hdcache: dict[Path, HyphDict] = {}

ignored = ("%", "#", "LEFTHYPHENMIN", "RIGHTHYPHENMIN", "COMPOUNDLEFTHYPHENMIN", "COMPOUNDRIGHTHYPHENMIN")

#: Dict of languages including codes as keys and dictionary Path as values.
LANGUAGES: dict[str, Path] = {}


for path in sorted((Path(__file__).parent / "dictionaries").glob("*.dic")):
    name = path.name[5:-4]
    LANGUAGES[name] = path
    short_name = name.split("_")[0]
    LANGUAGES.setdefault(short_name, path)

_LAZY = ("dictionaries", "parse", "parse_hex", "re", "resources")


def _load(name: str) -> Any:
    if name == "re":
        import re

        return re
    if name == "resources":
        from importlib import resources

        return resources
    if name == "dictionaries":
        try:
            return _get("resources").files(f"{__name__}.dictionaries")
        except TypeError:
            return Path(__file__).parent / "dictionaries"
    compile_ = _get("re").compile
    helper = compile_(r"\^{2}([0-9a-f]{2})").sub if name == "parse_hex" else compile_(r"(\d?)(\D?)").findall
    _live.remember(**{name: helper})
    return helper


def _get(name: str) -> Any:
    values = globals()
    return values[name] if name in values else values.setdefault(name, _load(name))


def __getattr__(name: str) -> Any:
    if name in _LAZY:
        return _get(name)
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def __dir__() -> list[str]:
    return sorted({*globals(), *_LAZY})


def language_fallback(language: str) -> str | None:
    """Get a fallback language available in our dictionaries.

    http://www.unicode.org/reports/tr35/#Locale_Inheritance

    We use the normal truncation inheritance. This function needs aliases including scripts for languages with multiple
    regions available.
    """
    languages_lowercase = {name.lower(): name for name in LANGUAGES}
    parts = language.replace("-", "_").lower().split("_")
    while parts:
        language = "_".join(parts)
        if language in languages_lowercase:
            return languages_lowercase[language]
        parts.pop()
    return None


class AlternativeParser:
    """Parser of nonstandard hyphen pattern alternative.

    The instance returns a special int with data about the current position in the pattern when called with an odd
    value.
    """

    def __init__(self, pattern: str, alternative: str) -> None:
        fields = alternative.split(",")
        self.change = fields[0]
        self.index = int(fields[1])
        self.cut = int(fields[2])
        if pattern.startswith("."):
            self.index += 1

    def __call__(self, value: str) -> int:
        self.index -= 1
        number = int(value)
        if number & 1:
            return DataInt(number, (self.change, self.index, self.cut))
        return number


class DataInt(int):
    """``int`` with some other data can be stuck to in a ``data`` attribute."""

    data: tuple[str, int, int] | None

    def __new__(cls, value: int, data: tuple[str, int, int] | None = None, reference: int | None = None) -> DataInt:
        """Create a new ``DataInt``.

        Call with ``reference=dataint_object`` to use the data from another ``DataInt``.
        """
        obj = int.__new__(cls, value)
        obj.data = reference.data if reference and isinstance(reference, DataInt) else data
        return obj


_DataInt = DataInt


class _Fields:
    """The attributes of an object, and next to them the Rust code for its patterns."""

    __slots__ = ("__dict__", "__weakref__", "_engine")


_fields = _Fields.__dict__["__dict__"].__get__


class HyphDict(_Fields):
    """Hyphenation patterns."""

    def __init__(self, path: Path) -> None:
        """Read a ``hyph_*.dic`` and parse its patterns.

        :param path: Path of hyph_*.dic to read
        """
        with path.open("rb") as fd:
            encoding = fd.readline().decode().strip()
        if encoding.lower() == "microsoft-cp1251":
            encoding = "cp1251"
        text = path.read_text(encoding)

        engine = NotImplemented if _live.replaced else _core.parse(text)
        if engine is NotImplemented:
            self.patterns = _parse_patterns(text)
            self.cache: dict[str, list[DataInt]] = {}
            self.maxlen = max(len(key) for key in self.patterns)
        else:
            _fields(self).pop("patterns", None)
            self._engine = engine
            self.cache = {}
            self.maxlen = engine.longest

    def __getattr__(self, name: str) -> Any:
        if name == "patterns":
            self._release()
        return object.__getattribute__(self, name)

    def __delattr__(self, name: str) -> None:
        if name == "patterns":
            self._release()
        super().__delattr__(name)

    @property
    def __dict__(self) -> dict[str, Any]:
        self._release()
        return _fields(self)

    def __copy__(self) -> HyphDict:
        self._release()
        make, args, state, *_ = self.__reduce_ex__(4)
        other = make(*args)
        if hasattr(other, "__setstate__"):
            other.__setstate__(state)
        else:
            other.__dict__.update(state)
        return other

    def __getstate__(self) -> dict[str, Any]:
        state = _fields(self).copy()
        engine = self._find_engine()
        if engine is not None:
            state["patterns"] = engine.patterns(_DataInt)
        return state

    def _find_engine(self) -> _core.Engine | None:
        """Return the Rust code for the patterns, unless a program got or set them, because it can change them."""
        return None if "patterns" in _fields(self) else getattr(self, "_engine", None)

    def _release(self) -> None:
        """Turn the patterns into a dictionary, and stop using Rust."""
        engine = self._find_engine()
        if engine is not None:
            _fields(self).setdefault("patterns", engine.patterns(_DataInt))
        with contextlib.suppress(AttributeError):
            super().__delattr__("_engine")

    def positions(self, word: str) -> list[DataInt]:
        """Get a list of positions where the word can be hyphenated.

        :param word: unicode string of the word to hyphenate

        E.g. for the dutch word 'lettergrepen' this method returns ``[3, 6, 9]``.

        Each position is a ``DataInt`` with a data attribute.

        If the data attribute is not ``None``, it contains a tuple with information about nonstandard hyphenation at
        that point: ``(change, index, cut)``.

        change
          a string like ``'ff=f'``, that describes how hyphenation should take place.

        index
          where to substitute the change, counting from the current point

        cut
          how many characters to remove while substituting the nonstandard hyphenation
        """
        word = word.lower()
        points = self.cache.get(word)
        if points is None:
            engine = None if _live.replaced else self._find_engine()
            points = NotImplemented if engine is None else engine.positions(f"{word}", self.maxlen, DataInt)
            if points is NotImplemented:
                points = self._search(word)
            self.cache[word] = points
        return points

    def _search(self, word: str) -> list[DataInt]:
        pointed_word = f".{word}."
        references: list[int] = [0] * (len(pointed_word) + 1)

        for i in range(len(pointed_word) - 1):
            stop = min(i + self.maxlen, len(pointed_word)) + 1
            for j in range(i + 1, stop):
                pattern = self.patterns.get(pointed_word[i:j])
                if not pattern:
                    continue
                offset, values = pattern
                slice_ = slice(i + offset, i + offset + len(values))
                references[slice_] = map(max, values, references[slice_])

        return [DataInt(i - 1, reference=reference) for i, reference in enumerate(references) if reference % 2]


def _parse_patterns(text: str) -> dict[str, tuple[int, tuple[int, ...]]]:
    parse, parse_hex = _get("parse"), _get("parse_hex")
    patterns = {}
    for pattern in text.split("\n")[1:]:
        pattern = pattern.strip()
        if not pattern or pattern.startswith(ignored):
            continue

        pattern = parse_hex(lambda match: chr(int(match.group(1), 16)), pattern)

        factory: Callable[[str], int] = int
        if "/" in pattern and "=" in pattern:
            pattern, alternative = pattern.split("/", 1)
            factory = AlternativeParser(pattern, alternative)

        tags, values = zip(*[(string, factory(i or "0")) for i, string in parse(pattern)])
        if max(values) == 0:
            continue

        start, end = 0, len(values)
        while not values[start]:
            start += 1
        while not values[end - 1]:
            end -= 1

        patterns["".join(tags)] = start, values[start:end]
    return patterns


class Pyphen:
    """Hyphenation class, with methods to hyphenate strings in various ways."""

    def __init__(
        self,
        filename: str | PathLike[str] | None = None,
        lang: str | None = None,
        left: int = 2,
        right: int = 2,
        cache: bool = True,
    ) -> None:
        """Create an hyphenation instance for given lang or filename.

        :param filename: filename or Path of hyph_*.dic to read
        :param lang: lang of the included dict to use if no filename is given
        :param left: minimum number of characters of the first syllabe
        :param right: minimum number of characters of the last syllabe
        :param cache: if ``True``, use cached copy of the hyphenation patterns
        """
        self.left, self.right = left, right
        path = Path(filename) if filename else LANGUAGES[language_fallback(lang)]
        if not cache or path not in hdcache:
            hdcache[path] = HyphDict(path)
        self.hd = hdcache[path]

    def positions(self, word: str) -> list[DataInt]:
        """Get a list of positions where the word can be hyphenated.

        :param word: unicode string of the word to hyphenate

        See also ``HyphDict.positions``. The points that are too far to the left or right are removed.
        """
        right = len(word) - self.right
        return [i for i in self.hd.positions(word) if self.left <= i <= right]

    def iterate(self, word: str) -> Iterator[tuple[str, str]]:
        """Iterate over all hyphenation possibilities, the longest first.

        :param word: unicode string of the word to hyphenate
        """
        for position in reversed(self.positions(word)):
            if position.data:
                change, index, cut = position.data
                index += position
                if word.isupper():
                    change = change.upper()
                c1, c2 = change.split("=")
                yield word[:index] + c1, c2 + word[index + cut :]
            else:
                yield word[:position], word[position:]

    def wrap(self, word: str, width: int, hyphen: str = "-") -> tuple[str, str] | None:
        """Get the longest possible first part and the last part of a word.

        :param word: unicode string of the word to hyphenate
        :param width: maximum length of the first part
        :param hyphen: unicode string used as hyphen character

        The first part has the hyphen already attached.

        Returns ``None`` if there is no hyphenation point before ``width``, or if the word could not be hyphenated.
        """
        width -= len(hyphen)
        for w1, w2 in self.iterate(word):
            if len(w1) <= width:
                return w1 + hyphen, w2
        return None

    def inserted(self, word: str, hyphen: str = "-") -> str:
        """Get the word as a string with all the possible hyphens inserted.

        :param word: unicode string of the word to hyphenate
        :param hyphen: unicode string used as hyphen character

        E.g. for the dutch word ``'lettergrepen'``, this method returns the unicode string ``'let-ter-gre-pen'``. The
        hyphen string to use can be given as the second parameter, that defaults to ``'-'``.
        """
        letters = list(word)
        for position in reversed(self.positions(word)):
            if position.data:
                change, index, cut = position.data
                index += position
                if word.isupper():
                    change = change.upper()
                letters[index : index + cut] = change.replace("=", hyphen)
            else:
                letters.insert(position, hyphen)

        return "".join(letters)

    __call__ = iterate


_live.remember(ignored=ignored, AlternativeParser=AlternativeParser, DataInt=DataInt)
_live.watch(__name__)
