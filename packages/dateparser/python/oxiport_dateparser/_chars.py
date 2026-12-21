"""Character classification and normalization helper for the Rust core."""

import unicodedata

import regex

WORD = 1
DIGIT = 2
SPACE = 4
ALPHA = 8
NUMBER = 16

_WORD = regex.compile(r"\w")
_DIGIT = regex.compile(r"\d")
_SPACE = regex.compile(r"\s")
_DECLINED = frozenset(
    "ſİ\u212a\u212b\xb5\u0345\u03d0\u03d1\u03d5\u03d6\u03f0\u03f1\u03f5\u1fbe\u1fd3"
    "\u1c80\u1c81\u1c82\u1c83\u1c84\u1c85\u1c86\U0001df95"
)
"""Characters that a regular expression matches with a letter other than their lowercase."""


def describe(c: str) -> tuple[int, int, str] | None:
    if c in _DECLINED or len(c.lower()) != 1:
        return None
    is_digit = _DIGIT.match(c) is not None
    if is_digit and not c.isdecimal():
        return None
    nfkd = unicodedata.normalize("NFKD", c)
    if any(unicodedata.combining(x) and unicodedata.category(x) != "Mn" for x in nfkd):
        return None
    kinds = (
        (WORD if _WORD.match(c) is not None else 0)
        | (DIGIT if is_digit else 0)
        | (SPACE if _SPACE.match(c) is not None else 0)
        | (ALPHA if c.isalpha() else 0)
        | (NUMBER if c.isdigit() else 0)
    )
    digit = unicodedata.decimal(c) if is_digit else -1
    normal = "".join(x for x in nfkd if unicodedata.category(x) != "Mn")
    return (kinds, digit, normal)
