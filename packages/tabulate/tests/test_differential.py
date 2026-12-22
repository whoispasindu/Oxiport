"""Compares the port with the original on random tables and random options."""

from __future__ import annotations

import collections
import copy
import datetime
import decimal
import random
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_tabulate as port

original = pytest.importorskip("tabulate")

FORMATS = [*sorted(original._table_formats), "unknown"]
WORD_LIST = """
spam eggs long-hyphenated-word well--known a--b -x e-mail x-y-z foo,bar 1st don't (a) na\u00efve \u65e5\u672c\u8a9e
\ud55c\uad6d \u05e9\u05dc\u05d5\u05dd e\u0301 \u200b \u00b2 \u0661\u0662 \u2014 <b>&"' a&b%$#_^{}~\\<> |x| True False
None nan inf -inf NaN
"""
WORDS = WORD_LIST.split()
BREAKS = ["\n", "\r\n", "\r", "\x0b", "\x85", "\u2028"]
NUMBERS = [
    *[0, 1, -1, 7, 123, 99999, 10**15, 10**25, -(10**18), True, False],
    *[0.0, -0.0, 1.0, 0.5, 1e-5, 123456.5, 1e16, 1.5e300, float("nan"), float("inf"), 757681384206847.25],
    *["1", "12", "-3", "+4", "007", "1.", "1.50", ".5", "-.5", "1e5", "1E-3", "1,000", "1,234,567.89", "12,34"],
    *[" 5 ", "1_000", "1e400", "1.5e", "0x1", "\u0661\u0662", "9" * 30, "\x1c5", "5\xa0"],
]
COLORS = [
    "\x1b[31m{}\x1b[0m",
    "\x1b[1;32m{}\x1b[m",
    "\x1b[31m{}",
    "\x1b]8;;http://x.y\x1b\\{}\x1b]8;;\x1b\\",
    "\x1b[{}",
]
ALIGNS = ["left", "right", "center", "decimal", None, "", "global", "same", "other"]
FLOAT_FORMATS = ["g", ".2f", ".3g", "", "f", ",.2f", ".0f", ".1e", "e", ".17g", "10.2f", "+.2f", "%", "bad", ".0g"]
INT_FORMATS = ["", ",", "d", "05d", "x", "bad", "_"]


class Named:
    """An object whose text is only known to Python."""

    def __init__(self, text: str) -> None:
        self.text = text

    def __str__(self) -> str:
        return self.text

    def __repr__(self) -> str:
        return f"Named({self.text!r})"


class Word(str):
    """A text of another class."""


OBJECTS = [
    *[decimal.Decimal("1.50"), decimal.Decimal("NaN"), datetime.date(2020, 1, 2), b"bytes", b"12", b"\xff"],
    *[Named("odd"), Named("5"), Named("a\nb"), Word("sub"), Word("12"), [1, 2], (1,), {"a": 1}, 1j],
]


def random_text(rng: random.Random) -> str:
    kind = rng.random()
    if kind < 0.5:
        return rng.choice(WORDS)
    if kind < 0.75:
        return " ".join(rng.choices(WORDS, k=rng.randint(1, 9)))
    if kind < 0.85:
        return rng.choice(BREAKS).join(rng.choices([*WORDS, ""], k=rng.randint(1, 4)))
    return "".join(rng.choices("ab -_.,\t'!1\u00e9", k=rng.randint(0, 14)))


def random_number(rng: random.Random) -> Any:
    kind = rng.random()
    if kind < 0.5:
        return rng.choice(NUMBERS)
    if kind < 0.75:
        return rng.random() * 10 ** rng.randint(-8, 20)
    return rng.choice([rng.randint(-(10**6), 10**6), f"{rng.random() * 100:.3f}", str(rng.randint(0, 10**9))])


def random_colors(rng: random.Random) -> str:
    return rng.choice(COLORS).format(rng.choice([rng.choice(WORDS), rng.choice(NUMBERS)]))


KINDS: list[Callable[[random.Random], Any]] = [
    random_text,
    random_number,
    lambda rng: rng.randint(-(10**6), 10**6),
    lambda rng: round(rng.random() * 100, rng.randint(0, 5)),
    lambda rng: "".join(rng.choices("abcdef ", k=rng.randint(0, 12))),
    lambda rng: None,
]


def random_rows(rng: random.Random) -> list[Any]:
    kinds = [*KINDS, *([random_colors] if rng.random() < 0.3 else [])]
    if rng.random() < 0.15:
        kinds.append(lambda rng: rng.choice(OBJECTS))
    columns = rng.choices(kinds, k=rng.randint(0, 5))
    rows = [[kind(rng) for kind in columns] for _ in range(rng.choice([0, 1, 2, 3, 5, 9]))]
    if rng.random() < 0.1:
        rows = [row[: rng.randint(0, len(row))] for row in rows]
    if rng.random() < 0.1:
        rows.insert(rng.randint(0, len(rows)), rng.choice([original.SEPARATING_LINE, [original.SEPARATING_LINE]]))
    return rows


def random_data(rng: random.Random) -> Any:
    rows = random_rows(rng)
    kind = rng.random()
    if kind < 0.6:
        return rows
    lists = [row for row in rows if isinstance(row, list)]
    if kind < 0.75:
        keys = rng.sample(["a", "bb", "Key 3", "4", 5, None], 6)
        return [dict(rng.sample(pairs, len(pairs))) for pairs in (list(zip(keys, row)) for row in lists)]
    if kind < 0.9:
        return dict(zip(rng.sample(["a", "b", 1, "d e", None], 5), lists))
    if kind < 0.95:
        pair = collections.namedtuple("pair", "a b")
        return tuple(pair(random_text(rng), random_number(rng)) for _ in range(3))
    return rng.choice([None, [], {}, "abc", ["abc", "de"], [1, 2], 5, [[]], [[], []], [[None]], [{}], {"a": []}])


def random_headers(rng: random.Random) -> Any:
    kind = rng.random()
    if kind < 0.45:
        return rng.choice([(), "keys", "firstrow"])
    if kind < 0.95:
        texts = ["Name", "a long header", random_text(rng), random_number(rng), ""]
        return rng.choices(texts, k=rng.randint(0, 6))
    return rng.choice(["abc", None, {"a": "A", "bb": "B"}, [Named("h"), b"x"], 5])


def several(rng: random.Random, values: list[Any]) -> list[Any]:
    return rng.choices(values, k=rng.randint(0, 5))


OPTIONS: dict[str, Callable[[random.Random], Any]] = {
    "floatfmt": lambda rng: rng.choice([rng.choice(FLOAT_FORMATS), several(rng, FLOAT_FORMATS)]),
    "intfmt": lambda rng: rng.choice([rng.choice(INT_FORMATS), several(rng, INT_FORMATS)]),
    "numalign": lambda rng: rng.choice(ALIGNS),
    "stralign": lambda rng: rng.choice(ALIGNS),
    "missingval": lambda rng: rng.choice(["?", "", "a\nb", "\x1b[31m-\x1b[0m", " - ", ["x", "y"], 5]),
    "showindex": lambda rng: rng.choice(["always", "never", "default", True, False, [1, 2, 3], range(3), "foo"]),
    "disable_numparse": lambda rng: rng.choice([True, False, [0], [1, 2], [-1], None]),
    "colglobalalign": lambda rng: rng.choice(ALIGNS),
    "colalign": lambda rng: several(rng, ALIGNS),
    "preserve_whitespace": lambda rng: rng.choice([True, False]),
    "maxcolwidths": lambda rng: rng.choice([rng.randint(3, 15), several(rng, [None, 3, 8, 15]), 0, -1, 7.5]),
    "maxheadercolwidths": lambda rng: rng.choice([rng.randint(3, 15), several(rng, [None, 3, 8])]),
    "break_long_words": lambda rng: rng.choice([True, False]),
    "break_on_hyphens": lambda rng: rng.choice([True, False]),
    "headersglobalalign": lambda rng: rng.choice(ALIGNS),
    "headersalign": lambda rng: several(rng, ALIGNS),
    "rowalign": lambda rng: rng.choice(["top", "bottom", "center", None, ["bottom", "center"]]),
}


def random_options(rng: random.Random) -> dict[str, Any]:
    options: dict[str, Any] = {"tablefmt": rng.choice(FORMATS)}
    for name in rng.sample(sorted(OPTIONS), rng.choice([0, 0, 1, 2, 4])):
        options[name] = OPTIONS[name](rng)
    return options


def outcome(module: ModuleType, data: Any, headers: Any, options: dict[str, Any]) -> Any:
    data, headers, options = copy.deepcopy((data, headers, options))
    try:
        table = module.tabulate(data, headers, **options)
    except Exception as error:
        return type(error).__name__, str(error)
    return type(table).__name__, table, str(headers)


@pytest.mark.parametrize("seed", range(8))
def test_random_tables(seed: int):
    rng = random.Random(seed)
    for _ in range(1500):
        data, headers, options = random_data(rng), random_headers(rng), random_options(rng)
        expected = outcome(original, data, headers, options)
        assert outcome(port, data, headers, options) == expected, ascii((data, headers, options))


@pytest.mark.parametrize("spec", ["g", "", ".2f", ",.3f", ".0f", ".1e", ".17g", ".3g", "+.2f"])
def test_random_floats(spec: str):
    rng = random.Random(1)
    numbers = [rng.randint(1, 2**53) / 2 ** rng.randint(0, 12) for _ in range(1000)]
    numbers += [rng.random() * 10.0 ** rng.randint(-300, 300) for _ in range(1000)]
    rows = [[number] for number in numbers]
    arguments = {"tablefmt": "tsv", "floatfmt": spec}
    assert port.tabulate(rows, **arguments) == original.tabulate(rows, **arguments)
