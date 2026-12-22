"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import random

import pytest

import oxiport_pyspellchecker

original = pytest.importorskip("spellchecker")

MODULES = {"original": original, "port": oxiport_pyspellchecker}


@pytest.fixture(scope="module", params=MODULES)
def library(request):
    return MODULES[request.param]


@pytest.fixture(scope="module")
def speller(library):
    speller = library.SpellChecker()
    speller.candidates("speling")
    return speller


def misspell(word, rng):
    at = rng.randrange(len(word) - 1)
    return word[:at] + word[at + 1] + word[at] + word[at + 2 :]


@pytest.fixture(scope="module")
def text_words(library):
    common = [word for word, _ in library.SpellChecker().word_frequency.dictionary.most_common(20000) if len(word) > 4]
    rng = random.Random(7)
    return [misspell(w, rng) if i % 10 == 0 else w for i, w in enumerate(rng.sample(common, 10000))]


def run(benchmark, group, function, *args, rounds=5):
    benchmark.group = group
    benchmark.pedantic(function, args=args, rounds=rounds, warmup_rounds=0 if rounds == 1 else 1)


def test_startup(benchmark, library):
    run(benchmark, "load the English dictionary", library.SpellChecker)


def test_correct_known_word(benchmark, speller):
    run(benchmark, "correction, word already correct", speller.correction, "spelling", rounds=1000)


def test_correct_one_edit(benchmark, speller):
    run(benchmark, "correction, 1 edit away", speller.correction, "speling", rounds=200)


def test_correct_two_edits(benchmark, speller):
    run(benchmark, "correction, 2 edits away", speller.correction, "korrectud", rounds=3)


def test_contains(benchmark, speller):
    run(benchmark, "word in speller", speller.__contains__, "spelling", rounds=1000)


def test_unknown_1000_words(benchmark, speller, text_words):
    run(benchmark, "unknown, 1,000 words", speller.unknown, text_words[:1000], rounds=20)


def test_unknown_10000_words(benchmark, speller, text_words):
    run(benchmark, "unknown, 10,000 words", speller.unknown, text_words, rounds=10)


def test_correct_1000_words(benchmark, speller, text_words):
    batch = [word for word in text_words[:1000] if speller.candidates(word)]

    def correct_all():
        return [speller.correction(word) for word in batch]

    run(benchmark, "correction, text of 1,000 words", correct_all, rounds=1)


@pytest.mark.parametrize("word", ["speling", "korrectud"], ids=["1 edit", "2 edits"])
def test_correct_after_adding(benchmark, library, word):
    speller = library.SpellChecker()

    def add_and_correct():
        speller.word_frequency.add("oxiport")
        return speller.correction(word)

    distance = "1 edit" if word == "speling" else "2 edits"
    run(benchmark, f"add a word, then correction {distance} away", add_and_correct, rounds=3)


def test_edit_distance_1(benchmark, speller):
    run(benchmark, "edit_distance_1", speller.edit_distance_1, "speling", rounds=200)


def test_edit_distance_2(benchmark, speller):
    run(benchmark, "edit_distance_2", speller.edit_distance_2, "speling", rounds=3)
