"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_inflect

original = pytest.importorskip("inflect")

MODULES = {"original": original, "port": oxiport_inflect}

NOUNS_TEXT = """
    cat dog house car book table chair window door street apple orange banana cherry tomato potato onion
    carrot peach mango child woman man person baby family friend teacher doctor artist box bus class
    glass watch brush dish church quiz tax city story country library company party hobby penny monkey
    key leaf knife shelf wolf loaf wife life calf roof chief mouse tooth foot goose ox deer sheep fish
    moose cactus hour heir honor island ocean engine eagle owl umbrella unicorn university unit user
    idea event office uncle aunt ear eye piano photo hero echo index matrix radius formula crisis
    criterion
"""
NOUNS = NOUNS_TEXT.split()

PLURALS = [oxiport_inflect.engine().plural(word) for word in NOUNS]

PAIRS = (
    ("cat", "cats"),
    ("children", "child"),
    ("mouse", "mice"),
    ("box", "boxes"),
    ("city", "cities"),
    ("leaf", "leaves"),
    ("tooth", "teeth"),
    ("person", "people"),
    ("cactus", "cacti"),
    ("cactuses", "cacti"),
    ("formula", "formulae"),
    ("formulas", "formulae"),
    ("index", "indices"),
    ("sheep", "sheep"),
    ("run", "runs"),
    ("is", "are"),
    ("this", "these"),
    ("apple", "apple"),
    ("cat", "dog"),
    ("house", "horses"),
)

VERBS_TEXT = """
    runs sees eats makes writes drives hates flies tries dies lies ties panics picnics skis swims stops
    plays watches goes
"""
VERBS = VERBS_TEXT.split()

ACCENTED_NOUNS_TEXT = """
    café résumé cliché naïve fiancé entrée crème jalapeño piñata façade soufflé protégé attaché matinée
    soirée doppelgänger über château garçon pâté
"""
ACCENTED_NOUNS = ACCENTED_NOUNS_TEXT.split()

SENTENCE = "I saw num(3) plural('child') with a('apple') and plural('box')."


@pytest.fixture(params=MODULES)
def library(request):
    return MODULES[request.param]


def test_plural_100(benchmark, library):
    benchmark.group = "plural of 100 nouns"
    eng = library.engine()

    def run():
        for word in NOUNS:
            eng.plural(word)

    benchmark(run)


def test_singular_100(benchmark, library):
    benchmark.group = "singular of 100 nouns"
    eng = library.engine()

    def run():
        for word in PLURALS:
            eng.singular_noun(word)

    benchmark(run)


def test_a_or_an_100(benchmark, library):
    benchmark.group = "a or an for 100 nouns"
    eng = library.engine()

    def run():
        for word in NOUNS:
            eng.a(word)

    benchmark(run)


def test_compare_20(benchmark, library):
    benchmark.group = "compare 20 pairs"
    eng = library.engine()

    def run():
        for first, second in PAIRS:
            eng.compare(first, second)

    benchmark(run)


def test_number_to_words(benchmark, library):
    benchmark.group = "number_to_words"
    eng = library.engine()
    benchmark(eng.number_to_words, 1_234_567)


def test_ordinal(benchmark, library):
    benchmark.group = "ordinal"
    eng = library.engine()
    benchmark(eng.ordinal, 42)


def test_present_participle_20(benchmark, library):
    benchmark.group = "present participle of 20 verbs"
    eng = library.engine()

    def run():
        for verb in VERBS:
            eng.present_participle(verb)

    benchmark(run)


def test_join_3(benchmark, library):
    benchmark.group = "join 3 words"
    eng = library.engine()
    words = ["apple", "banana", "carrot"]
    benchmark(eng.join, words)


def test_inflect_sentence(benchmark, library):
    benchmark.group = "inflect a sentence"
    eng = library.engine()
    benchmark(eng.inflect, SENTENCE)


def test_accented_nouns(benchmark, library):
    benchmark.group = "nouns with accents"
    eng = library.engine()

    def run():
        for word in ACCENTED_NOUNS:
            eng.plural(word)

    benchmark(run)


def test_process(benchmark, library):
    benchmark.group = "start Python and make one plural"
    code = f"import {library.__name__} as i; i.engine().plural('cat')"
    command = [sys.executable, "-c", code]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=15, warmup_rounds=1)
