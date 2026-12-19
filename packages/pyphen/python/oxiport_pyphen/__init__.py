"""Rust-powered drop-in replacement for Pyphen.

The API, the dictionaries and the fallback code come from Pyphen by CourtBouillon, Kozea and Wilbert Berendsen. This is
a changed version: a Rust core reads the dictionaries and searches the patterns.
"""

from __future__ import annotations

from pathlib import Path
from typing import TYPE_CHECKING, Any

from . import _core

if TYPE_CHECKING:
    from collections.abc import Callable, Iterator
    from os import PathLike

VERSION = __version__ = "0.1.0"
__upstream_version__ = "0.19.0"

__all__ = ("LANGUAGES", "Pyphen", "language_fallback")

hdcache: dict[Path, HyphDict] = {}

ignored = ("%", "#", "LEFTHYPHENMIN", "RIGHTHYPHENMIN", "COMPOUNDLEFTHYPHENMIN", "COMPOUNDRIGHTHYPHENMIN")

dictionaries = Path(__file__).parent / "dictionaries"

#: Dict of languages including codes as keys and dictionary Path as values.
LANGUAGES: dict[str, Path] = {}


def _register_languages() -> None:
    for path in sorted(dictionaries.glob("*.dic")):
        name = path.name[5:-4]
        LANGUAGES[name] = path
        LANGUAGES.setdefault(name.split("_")[0], path)


_register_languages()


def __getattr__(name: str) -> Any:
    if name == "re":
        import re as value
    elif name == "resources":
        from importlib import resources as value
    elif name == "parse_hex":
        value = __getattr__("re").compile(r"\^{2}([0-9a-f]{2})").sub
    elif name == "parse":
        value = __getattr__("re").compile(r"(\d?)(\D?)").findall
    else:
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    return globals().setdefault(name, value)


def __dir__() -> list[str]:
    return sorted({*globals(), "parse", "parse_hex", "re", "resources"})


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


class HyphDict:
    """Hyphenation patterns."""

    _engine: _core.Engine | None = None

    def __init__(self, path: Path) -> None:
        """Read a ``hyph_*.dic`` and parse its patterns.

        :param path: Path of hyph_*.dic to read
        """
        with path.open("rb") as fd:
            encoding = fd.readline().decode().strip()
        if encoding.lower() == "microsoft-cp1251":
            encoding = "cp1251"
        text = path.read_text(encoding)

        engine = _core.parse(text)
        if engine is NotImplemented:
            self.patterns = _parse_patterns(text)
            self.cache: dict[str, list[DataInt]] = {}
            self.maxlen = max(len(key) for key in self.patterns)
        else:
            self._engine = engine
            self.cache = {}
            self.maxlen = engine.longest

    @property
    def patterns(self) -> dict[str, tuple[int, tuple[int, ...]]]:
        """Values of each pattern. Reading this stops using the Rust engine, because the dict can be changed."""
        engine = self._engine
        if engine is not None:
            self.__dict__.setdefault("_patterns", engine.patterns(DataInt))
            self._engine = None
        try:
            return self.__dict__["_patterns"]
        except KeyError:
            raise AttributeError(f"{type(self).__name__!r} object has no attribute 'patterns'") from None

    @patterns.setter
    def patterns(self, patterns: dict[str, tuple[int, tuple[int, ...]]]) -> None:
        self.__dict__["_patterns"] = patterns
        self._engine = None

    def __getstate__(self) -> dict[str, Any]:
        state = self.__dict__.copy()
        engine = state.pop("_engine", None)
        if engine is not None and "_patterns" not in state:
            state["_patterns"] = engine.patterns(DataInt)
        return state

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
            engine = self._engine
            points = NotImplemented if engine is None else engine.positions(f"{word}", self.maxlen, DataInt)
            if points is NotImplemented:
                points = self._search(word)
            self.cache[word] = points
        return points

    def _search(self, word: str) -> list[DataInt]:
        patterns = self.patterns
        pointed_word = f".{word}."
        references: list[int] = [0] * (len(pointed_word) + 1)

        for i in range(len(pointed_word) - 1):
            stop = min(i + self.maxlen, len(pointed_word)) + 1
            for j in range(i + 1, stop):
                pattern = patterns.get(pointed_word[i:j])
                if not pattern:
                    continue
                offset, values = pattern
                slice_ = slice(i + offset, i + offset + len(values))
                references[slice_] = map(max, values, references[slice_])

        return [DataInt(i - 1, reference=reference) for i, reference in enumerate(references) if reference % 2]


def _parse_patterns(text: str) -> dict[str, tuple[int, tuple[int, ...]]]:
    parse, parse_hex = __getattr__("parse"), __getattr__("parse_hex")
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
