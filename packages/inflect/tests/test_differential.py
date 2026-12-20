"""Compares the port with the original on upstream words and random numbers."""

from __future__ import annotations

import random
from pathlib import Path

import pytest

import oxiport_inflect as port

original = pytest.importorskip("inflect")

WORD_METHODS = (
    "plural",
    "plural_noun",
    "plural_verb",
    "plural_adj",
    "singular_noun",
    "a",
    "an",
    "no",
    "present_participle",
)
COMPARE_METHODS = ("compare", "compare_nouns", "compare_verbs", "compare_adjs")


def outcome(func, *args, **kwargs):
    try:
        return ("ok", func(*args, **kwargs))
    except Exception as err:
        return ("err", type(err).__name__, str(err))


def load_pairs() -> list[tuple[str, str]]:
    path = Path(__file__).parent / "upstream" / "inflections.txt"
    pairs: list[tuple[str, str]] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if "TODO:" in line or "->" not in line:
            continue
        left, right = line.split("->", 1)
        singular = left.strip()
        for plural in right.split("#", 1)[0].split("|"):
            plural = plural.strip()
            if singular and plural:
                pairs.append((singular, plural))
    return pairs


@pytest.mark.parametrize("classical", [False, True])
def test_word_methods(classical: bool):
    pairs = random.Random(0).sample(load_pairs(), 200)
    words = list(dict.fromkeys(word for pair in pairs for word in pair))
    theirs, ours = original.engine(), port.engine()
    if classical:
        theirs.classical(all=True)
        ours.classical(all=True)

    for word in words:
        for name in WORD_METHODS:
            assert outcome(getattr(ours, name), word) == outcome(getattr(theirs, name), word)
    for word in words[:40]:
        for count in (0, 1, 2):
            for name in ("plural", "singular_noun", "a", "no"):
                assert outcome(getattr(ours, name), word, count) == outcome(getattr(theirs, name), word, count)
    extras = [(pairs[i][0], pairs[(i + 1) % len(pairs)][1]) for i in range(40)]
    for first, second in pairs + [(b, a) for a, b in pairs] + extras:
        for name in COMPARE_METHODS:
            assert outcome(getattr(ours, name), first, second) == outcome(getattr(theirs, name), first, second)
    for size in range(5):
        assert outcome(ours.join, words[:size]) == outcome(theirs.join, words[:size])


def test_numbers():
    rng = random.Random(0)
    theirs, ours = original.engine(), port.engine()
    numbers: list[object] = [0, 1, -1, 11, 12, 13, 21, 100, 101, 1000, 10**33, 10**36]
    numbers += [rng.randint(-1000, 1000) for _ in range(40)]
    numbers += [rng.randint(-(10**12), 10**12) for _ in range(40)]
    numbers += [round(rng.uniform(-10000, 10000), rng.randint(1, 4)) for _ in range(40)]
    numbers += ["0.05", ".5", "101.202", "12_345", "1st", "21st", "11 11", "ten", "nan", "inf"]

    for num in numbers:
        for group in (0, 1, 2, 3):
            assert outcome(ours.number_to_words, num, group=group) == outcome(theirs.number_to_words, num, group=group)
        assert outcome(ours.ordinal, num) == outcome(theirs.ordinal, num)
        assert outcome(ours.number_to_currency, num) == outcome(theirs.number_to_currency, num)
    for num in numbers[:30]:
        assert outcome(ours.number_to_words, num, wantlist=True) == outcome(theirs.number_to_words, num, wantlist=True)
        assert outcome(ours.number_to_words, num, andword="", threshold=500) == outcome(
            theirs.number_to_words, num, andword="", threshold=500
        )
    assert outcome(ours.number_to_words, 123, group=4) == outcome(theirs.number_to_words, 123, group=4)
    for word in ("zero", "one", "twelve", "twenty-one", "one hundred and two"):
        assert outcome(ours.ordinal, word) == outcome(theirs.ordinal, word)
