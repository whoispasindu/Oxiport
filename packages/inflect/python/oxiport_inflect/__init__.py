"""Rust-powered drop-in replacement for inflect."""

from __future__ import annotations

import decimal as _decimal
import functools as _functools
import sys as _sys
from types import ModuleType as _ModuleType
from typing import TYPE_CHECKING

try:
    from . import _core

    if not _core.is_home():
        from . import _plain as _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from . import _plain as _core

from . import original
from ._types import Word as Word
from .original import BadChunkingOptionError as BadChunkingOptionError
from .original import BadGenderError as BadGenderError
from .original import BadNumValueError as BadNumValueError
from .original import BadRcFileError as BadRcFileError
from .original import BadUserDefinedPatternError as BadUserDefinedPatternError
from .original import NumOutOfRangeError as NumOutOfRangeError
from .original import UnknownClassicalModeError as UnknownClassicalModeError

if TYPE_CHECKING:
    from collections.abc import Sequence
    from numbers import Number
    from typing import Any, Literal

    from .original import Falsish

__version__ = __upstream_version__ = "7.6.0"
__oxiport_version__ = _core.__version__


class engine(original.engine):
    @_functools.wraps(original.engine.inflect)
    def inflect(self, text: Word) -> str:
        if type(text) is str and text:
            return original.engine.inflect.__wrapped__(self, text)
        return original.engine.inflect(self, text)

    @_functools.wraps(original.engine.plural)
    def plural(self, text: Word, count: str | int | Any | None = None) -> str:
        result = _core.plural(self, text, count)
        return original.engine.plural(self, text, count) if result is None else result

    @_functools.wraps(original.engine.plural_noun)
    def plural_noun(self, text: Word, count: str | int | Any | None = None) -> str:
        result = _core.plural_noun(self, text, count)
        return original.engine.plural_noun(self, text, count) if result is None else result

    @_functools.wraps(original.engine.plural_verb)
    def plural_verb(self, text: Word, count: str | int | Any | None = None) -> str:
        result = _core.plural_verb(self, text, count)
        return original.engine.plural_verb(self, text, count) if result is None else result

    @_functools.wraps(original.engine.plural_adj)
    def plural_adj(self, text: Word, count: str | int | Any | None = None) -> str:
        result = _core.plural_adj(self, text, count)
        return original.engine.plural_adj(self, text, count) if result is None else result

    @_functools.wraps(original.engine.compare)
    def compare(self, word1: Word, word2: Word) -> str | bool:
        result = _core.compare(self, word1, word2)
        return original.engine.compare(self, word1, word2) if result is None else result

    @_functools.wraps(original.engine.compare_nouns)
    def compare_nouns(self, word1: Word, word2: Word) -> str | bool:
        result = _core.compare_nouns(self, word1, word2)
        return original.engine.compare_nouns(self, word1, word2) if result is None else result

    @_functools.wraps(original.engine.compare_verbs)
    def compare_verbs(self, word1: Word, word2: Word) -> str | bool:
        result = _core.compare_verbs(self, word1, word2)
        return original.engine.compare_verbs(self, word1, word2) if result is None else result

    @_functools.wraps(original.engine.compare_adjs)
    def compare_adjs(self, word1: Word, word2: Word) -> str | bool:
        result = _core.compare_adjs(self, word1, word2)
        return original.engine.compare_adjs(self, word1, word2) if result is None else result

    @_functools.wraps(original.engine.singular_noun)
    def singular_noun(
        self,
        text: Word,
        count: int | str | Any | None = None,
        gender: str | None = None,
    ) -> str | Literal[False]:
        result = _core.singular_noun(self, text, count, gender)
        return original.engine.singular_noun(self, text, count, gender) if result is None else result

    @_functools.wraps(original.engine.a)
    def a(self, text: Word, count: int | str | Any | None = 1) -> str:
        result = _core.a(self, text, count)
        return original.engine.a(self, text, count) if result is None else result

    an = a

    @_functools.wraps(original.engine.no)
    def no(self, text: Word, count: int | str | None = None) -> str:
        result = _core.no(self, text, count)
        return original.engine.no(self, text, count) if result is None else result

    @_functools.wraps(original.engine.present_participle)
    def present_participle(self, word: Word) -> str:
        result = _core.present_participle(self, word)
        return original.engine.present_participle(self, word) if result is None else result

    @_functools.wraps(original.engine.ordinal)
    def ordinal(self, num: Number | Word) -> str:
        result = _core.ordinal(self, num)
        return original.engine.ordinal(self, num) if result is None else result

    @_functools.wraps(original.engine.number_to_words)
    def number_to_words(
        self,
        num: Number | Word,
        wantlist: bool = False,
        group: int = 0,
        comma: Falsish | str = ",",
        andword: str = "and",
        zero: str = "zero",
        one: str = "one",
        decimal: Falsish | str = "point",
        threshold: int | None = None,
    ) -> str | list[str]:
        result = _core.number_to_words(self, num, wantlist, group, comma, andword, zero, one, decimal, threshold)
        if result is None:
            return original.engine.number_to_words(
                self, num, wantlist, group, comma, andword, zero, one, decimal, threshold
            )
        return result

    @_functools.wraps(original.engine.number_to_currency)
    def number_to_currency(self, num: Number | Word, andword: str = "and") -> str:
        ctx = _decimal.getcontext()
        if ctx.prec >= 17 and ctx.Emax >= 17 and ctx.Emin <= -17 and ctx.traps[_decimal.InvalidOperation]:
            result = _core.number_to_currency(self, num, andword)
            if result is not None:
                return result
        return original.engine.number_to_currency(self, num, andword)

    @_functools.wraps(original.engine.join)
    def join(
        self,
        words: Sequence[Word] | None,
        sep: str | None = None,
        sep_spaced: bool = True,
        final_sep: str | None = None,
        conj: str = "and",
        conj_spaced: bool = True,
    ) -> str:
        if (
            (type(words) is list or type(words) is tuple)
            and (sep is None or type(sep) is str)
            and type(sep_spaced) is bool
            and (final_sep is None or type(final_sep) is str)
            and type(conj) is str
            and type(conj_spaced) is bool
            and all(type(w) is str and w for w in words)
        ):
            n = len(words)
            if n == 0:
                return ""
            if n == 1:
                return words[0]
            if conj_spaced:
                conj = " " if conj == "" else f" {conj} "
            if n == 2:
                return f"{words[0]}{conj}{words[1]}"
            if sep is None:
                sep = ";" if any("," in w for w in words) else ","
            if final_sep is None:
                final_sep = sep
            if sep_spaced:
                sep = f"{sep} "
            return f"{sep.join(words[:-1])}{final_sep}{conj}{words[-1]}"
        return original.engine.join(self, words, sep, sep_spaced, final_sep, conj, conj_spaced)


getattr(engine, "__annotations__", None)
_core.register(engine)


def __getattr__(name: str) -> Any:
    if name in vars(original):
        value = getattr(original, name)
        if isinstance(value, (dict, list, set)):
            _core.use_original()
        return value
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def __dir__() -> list[str]:
    return sorted({*globals(), *vars(original)})


_OWN = frozenset(globals())
_ORIGINAL = frozenset(
    name for name in vars(original) if name != "engine" and not (name.startswith("__") and name.endswith("__"))
)


class _Module(_ModuleType):
    def __setattr__(self, name: str, value: Any) -> None:
        if name in _ORIGINAL:
            _core.use_original()
            setattr(original, name, value)
            if name not in _OWN:
                return
        super().__setattr__(name, value)

    def __delattr__(self, name: str) -> None:
        if name in _ORIGINAL:
            _core.use_original()
            delattr(original, name)
            if name not in _OWN:
                return
        super().__delattr__(name)


_sys.modules[__name__].__class__ = _Module
