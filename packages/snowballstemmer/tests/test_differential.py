"""The Rust code against the Python code of the stemmers, and against the original library."""

from __future__ import annotations

import pytest
from snowball_words import outcome, python_stem, uses_rust, words

import oxiport_snowballstemmer

LANGUAGES = oxiport_snowballstemmer.algorithms()


def state(stemmer):
    return list(vars(stemmer).items())


def test_every_language_is_there():
    assert len(LANGUAGES) == 38


@pytest.mark.parametrize("language", LANGUAGES)
def test_same_as_the_python_code(language):
    ours = oxiport_snowballstemmer.stemmer(language)
    python = oxiport_snowballstemmer.stemmer(language)
    assert uses_rust(oxiport_snowballstemmer.stemmer(language))
    for word in words(language, 1, 1500):
        assert outcome(ours.stemWord, word) == outcome(python_stem, python, word), ascii(word)
        assert state(ours) == state(python), ascii(word)


@pytest.mark.parametrize("language", LANGUAGES)
def test_long_words(language):
    ours = oxiport_snowballstemmer.stemmer(language)
    python = oxiport_snowballstemmer.stemmer(language)
    for word in words(language, 2, 3):
        long = ((word or "a") * 10000)[:10000]
        assert uses_rust(oxiport_snowballstemmer.stemmer(language), long)
        assert outcome(ours.stemWord, long) == outcome(python_stem, python, long), ascii(word)
        assert state(ours) == state(python)


@pytest.mark.parametrize("language", LANGUAGES)
@pytest.mark.parametrize("count", [0, 1, 700, 20000])
def test_lists(language, count):
    ours = oxiport_snowballstemmer.stemmer(language)
    python = oxiport_snowballstemmer.stemmer(language)
    some = words(language, 3, count)
    assert ours.stemWords(some) == [python_stem(python, word) for word in some]
    assert state(ours) == state(python)


@pytest.mark.parametrize("language", LANGUAGES)
def test_same_as_the_original(language):
    original = pytest.importorskip("snowballstemmer")
    ours = oxiport_snowballstemmer.stemmer(language)
    theirs = original.stemmer(language)
    some = words(language, 4, 1000)
    for word in some:
        assert outcome(ours.stemWord, word) == outcome(theirs.stemWord, word), ascii(word)
        assert state(ours) == state(theirs), ascii(word)
    assert ours.stemWords(some) == theirs.stemWords(some)
    assert state(ours) == state(theirs)


@pytest.mark.parametrize("language", ["danish", "dutch_porter", "dutch", "indonesian", "polish", "tamil"])
@pytest.mark.parametrize("value", [-(2**40), -3, -1, 0, 1, 2, 5, 2**30, 2**70, True, False, None, "1", 1.5])
def test_variables_set_before_the_call(language, value):
    ours = oxiport_snowballstemmer.stemmer(language)
    python = oxiport_snowballstemmer.stemmer(language)
    names = [name for name in vars(type(ours)) if name.startswith(("I_", "B_"))]
    assert names
    for word in words(language, 5, 60):
        for stemmer in (ours, python):
            for name in names:
                setattr(stemmer, name, value)
        assert outcome(ours.stemWord, word) == outcome(python_stem, python, word), ascii(word)
        assert state(ours) == state(python), ascii(word)
