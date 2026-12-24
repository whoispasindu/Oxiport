"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_snowballstemmer

original = pytest.importorskip("snowballstemmer")

TEXTS = {
    "english": "the runners were running quickly through generously watered gardens and nationalities of happiness",
    "french": "les continuations majestueuses mangeaient rapidement des pommes dans les jardins abandonnés",
    "german": "die Häuser der freundlichen Arbeiterinnen standen wunderschön neben den Krankenhäusern",
    "russian": "важные изменения происходили постепенно в больших городах нашей страны",
    "greek": "οι σημαντικές αλλαγές στις μεγάλες πόλεις της χώρας μας γίνονταν σταδιακά",
    "finnish": "taloissamme asuvat ihmiset kävelivät nopeasti kauppoihin ostamaan leipää",
}


@pytest.fixture(params=[original, oxiport_snowballstemmer], ids=["original", "port"])
def module(request):
    return request.param


def words(language):
    return TEXTS[language].split() * 100


def call_each(function, values):
    for value in values:
        function(value)


@pytest.mark.parametrize("language", TEXTS)
def test_stem_word(benchmark, module, language):
    benchmark(call_each, module.stemmer(language).stemWord, words(language))


@pytest.mark.parametrize("language", TEXTS)
def test_stem_words(benchmark, module, language):
    benchmark(module.stemmer(language).stemWords, words(language))


def test_generator(benchmark, module):
    stemmer = module.stemmer("english")
    benchmark(lambda: stemmer.stemWords(word for word in words("english")))


def test_very_short_words(benchmark, module):
    benchmark(call_each, module.stemmer("english").stemWord, ["a", "is", "to"] * 300)


def test_very_long_word(benchmark, module):
    benchmark(module.stemmer("english").stemWord, "ay" * 5000)


def test_subclass(benchmark, module):
    cls = type(module.stemmer("english"))
    stemmer = type("Mine", (cls,), {})()
    benchmark(call_each, stemmer.stemWord, words("english"))


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark(subprocess.run, command, check=True)
