"""Random expressions and data, with the same results as in the original."""

from __future__ import annotations

import collections
import decimal
import random
import warnings

import pytest

import oxiport_jmespath

NUMBERS = [0, 1, -1, 2, 3, 0.0, 1.0, 0.1, 0.2, 1.5, 1e308, float("nan"), float("inf"), 2**63, 10**40]
TEXTS = ["", "a", "b", "é", "\U0001f600x", "\ud800", "a\x00b", "1", " 12 ", "1_0", "1.5", "nan"]
KEYS = ["a", "b", "c", "x y"]
ODD = [decimal.Decimal("3"), (1, 2), collections.OrderedDict(a=1), collections.defaultdict(list, a=1), b"ab"]
LITERALS = ["`1`", "`0`", "`true`", "`null`", "`[]`", "`{}`", '`"a"`', "'a'", "`[NaN]`", "`[1, 2]`"]
FUNCTIONS = [
    "abs avg ceil floor keys length max merge min not_null reverse sort sum to_array to_number to_string type values",
    "contains ends_with join starts_with",
    "max_by min_by sort_by",
]


def data(chance: random.Random, depth: int = 0):
    shape = chance.random()
    if shape < 0.02:
        return chance.choice(ODD)
    if depth < 2 and shape < 0.2:
        pool = chance.choice([NUMBERS, TEXTS, [True, False, 0, 1]])
        return [chance.choice(pool) for _ in range(chance.choice([23, 24, 64, 220]))]
    if depth < 2 and shape < 0.35:
        return [{"a": chance.choice(NUMBERS + TEXTS), "b": [depth]} for _ in range(chance.choice([3, 24, 64]))]
    if depth > 3 or shape < 0.6:
        return chance.choice([None, True, False, chance.choice(NUMBERS), chance.choice(TEXTS)])
    if shape < 0.8:
        return [data(chance, depth + 1) for _ in range(chance.randint(0, 4))]
    return {chance.choice(KEYS[:3]): data(chance, depth + 1) for _ in range(chance.randint(0, 3))}


def expression(chance: random.Random, depth: int = 0) -> str:
    if depth > 3:
        return chance.choice(["a", "b", "c", '"x y"', "@", chance.choice(LITERALS)])

    def part() -> str:
        return expression(chance, depth + 1)

    def number() -> str:
        return chance.choice(["", "0", "1", "-1", "2", "100000000000000000000"])

    operator = chance.choice(["==", "!=", "<", "<=", ">", ">=", "||", "&&", "|"])
    makers = [
        lambda: f"{part()}.{chance.choice(['a', '*', '[a, b]', '{x: a, y: @}', 'length(@)'])}",
        lambda: f"{part()}[{chance.choice(['', '*', number() or '0'])}]",
        lambda: f"{part()}[{number()}:{number()}:{number()}]",
        lambda: f"{part()}[?{part()}]{chance.choice(['', '.a', '[]'])}",
        lambda: f"{part()} {operator} {part()}",
        lambda: f"!{part()}",
        lambda: f"[{part()}, {part()}]",
        lambda: f"{chance.choice(FUNCTIONS[0].split())}({part()})",
        lambda: f"{chance.choice(FUNCTIONS[1].split())}({part()}, {part()})",
        lambda: f"{chance.choice(FUNCTIONS[2].split())}({part()}, &{chance.choice(['a', 'b', '@'])})",
        lambda: f"map(&{part()}, {part()})",
        lambda: chance.choice(["a", "b", "c", "@", "*", "[*]", "[]", chance.choice(LITERALS)]),
    ]
    return chance.choice(makers)()


def outcome(library, text: str, value) -> str:
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            parsed = library.parser.Parser()._do_parse(text)
            found = repr(parsed.parsed), repr(parsed.search(value))
        except Exception as error:
            found = type(error).__name__, str(error)
    text = repr((found, [str(warning.message) for warning in caught]))
    return text.replace("oxiport_jmespath", "jmespath").partition(" object at 0x")[0]


@pytest.mark.parametrize("seed", range(8))
def test_like_the_original(original, seed: int):
    chance = random.Random(seed)
    for _ in range(1500):
        text = expression(chance)
        if chance.random() < 0.2:
            text = f"[{text}, {expression(chance)}, {expression(chance)}]"
        value = {"a": data(chance), "b": data(chance), "c": data(chance)} if chance.random() < 0.6 else data(chance)
        assert outcome(oxiport_jmespath, text, value) == outcome(original, text, value), (text, value)


@pytest.mark.parametrize("seed", range(4))
def test_parser_like_the_original(original, seed: int):
    chance = random.Random(seed)
    pieces = [*"a\"'`\\.*[]?(){},:|&!=<>-1 0@#é\n", "[]", "[?", "foo", '"a"', "`1`"]
    for _ in range(3000):
        text = "".join(chance.choice(pieces) for _ in range(chance.randint(0, 9)))
        text = chance.choice(["", "abcdefgh.abcdefgh.abcdefgh.abc | "]) + text
        assert outcome(oxiport_jmespath, text, {}) == outcome(original, text, {}), text
