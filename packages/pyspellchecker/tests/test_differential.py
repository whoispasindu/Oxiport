"""Compares the port with the original on generated input."""

from __future__ import annotations

from collections import Counter

import pytest
from hypothesis import given, settings
from hypothesis import strategies as st

import oxiport_pyspellchecker as port

original = pytest.importorskip("spellchecker")

ODD_WORDS = [
    "",
    "-",
    "'",
    "1",
    "1e5",
    "1_0",
    " 1 ",
    "nan",
    "NaN",
    "+inf",
    "Infinity",
    "infinty",
    "٣",
    "İ",
    "ΑΣ",
    "ß",
    "ǅ",
]
words = st.one_of(st.text("abc", max_size=5), st.text("aAéÉ'1.eσΣ", max_size=5), st.sampled_from(ODD_WORDS))
corpora = st.lists(words, max_size=12)
small = settings(max_examples=300, deadline=None)


def outcome(function, *args):
    try:
        return function(*args)
    except Exception as error:
        return type(error), str(error)


def build(corpus, case_sensitive, distance=2):
    spellers = [
        module.SpellChecker(language=None, case_sensitive=case_sensitive, distance=distance)
        for module in (original, port)
    ]
    for speller in spellers:
        speller.word_frequency.load_words(corpus)
    return spellers


def assert_same_state(theirs, ours):
    assert type(ours.word_frequency.dictionary) is Counter
    assert list(ours.word_frequency.items()) == list(theirs.word_frequency.items())
    for name in ("total_words", "unique_words", "letters", "longest_word_length"):
        assert getattr(ours.word_frequency, name) == getattr(theirs.word_frequency, name)


def assert_same_correction(theirs, ours, word):
    expected, actual = theirs.correction(word), ours.correction(word)
    if expected != actual:
        assert theirs[expected] == theirs[actual]
        accents = {theirs._remove_diacritics(x) == theirs._remove_diacritics(word) for x in (expected, actual)}
        assert len(accents) == 1


@small
@given(corpora, words, st.booleans(), st.sampled_from([1, 2]))
def test_corrections(corpus, word, case_sensitive, distance):
    theirs, ours = build(corpus, case_sensitive, distance)
    assert_same_state(theirs, ours)
    assert ours.candidates(word) == theirs.candidates(word)
    assert_same_correction(theirs, ours, word)


@small
@given(corpora, words, st.booleans(), st.sampled_from([1, 2]))
def test_corrections_with_a_built_index(corpus, word, case_sensitive, distance):
    theirs, ours = build(corpus, case_sensitive, distance)
    for _ in range(70):
        ours.candidates("abca")
    assert ours.candidates(word) == theirs.candidates(word)


@small
@given(corpora, st.lists(words), st.booleans())
def test_known_and_unknown(corpus, queries, case_sensitive):
    theirs, ours = build(corpus, case_sensitive)
    assert ours.known(queries) == theirs.known(queries)
    assert ours.unknown(queries) == theirs.unknown(queries)


@small
@given(st.lists(words, max_size=3), words, st.booleans())
def test_edit_distances(corpus, word, case_sensitive):
    theirs, ours = build(corpus, case_sensitive)
    assert ours.edit_distance_1(word) == theirs.edit_distance_1(word)
    assert Counter(ours.edit_distance_2(word)) == Counter(theirs.edit_distance_2(word))


mutations = st.one_of(
    st.tuples(st.just("add"), words, st.integers(-2, 5)),
    st.tuples(st.just("pop"), words),
    st.tuples(st.just("remove"), words),
    st.tuples(st.just("remove_by_threshold"), st.integers(0, 2)),
    st.tuples(st.just("load_text"), st.text("ab é'.1", max_size=10)),
    st.tuples(st.just("load_json"), st.dictionaries(words, st.integers(0, 5), max_size=3)),
    st.tuples(st.just("dictionary.__setitem__"), words, st.integers(0, 5)),
    st.tuples(st.just("dictionary.pop"), words, st.none()),
    st.tuples(st.just("letters.add"), st.sampled_from(["z", "A", "zz", "é"])),
    st.tuples(st.just("letters.discard"), st.sampled_from(["a", "b"])),
)


@small
@given(corpora, st.lists(st.tuples(mutations, words), max_size=6), st.booleans())
def test_mutations(corpus, steps, case_sensitive):
    theirs, ours = build(corpus, case_sensitive)
    for (path, *args), query in steps:
        results = []
        for speller in (theirs, ours):
            target = speller.word_frequency
            for name in path.split("."):
                target = getattr(target, name)
            results.append(outcome(target, *args))
        assert results[0] == results[1]
        assert_same_state(theirs, ours)
        assert ours.candidates(query) == theirs.candidates(query)


@pytest.mark.parametrize("language", original.SpellChecker.languages())
def test_bundled_dictionaries(language):
    assert_same_state(original.SpellChecker(language), port.SpellChecker(language))


def test_multiple_languages():
    languages = ["en", "es"]
    assert_same_state(original.SpellChecker(languages), port.SpellChecker(languages))


@pytest.fixture(scope="module")
def english():
    return original.SpellChecker(), port.SpellChecker()


@pytest.mark.parametrize(
    "word",
    ["the", "ths", "Speling", "korrectud", "bugalouoo", "naïve", "cafe", "x1y2", "dont", "teh", "12.5", "", "qqq"],
)
def test_english_words(english, word):
    theirs, ours = english
    assert ours.candidates(word) == theirs.candidates(word)
    assert_same_correction(theirs, ours, word)


@pytest.mark.parametrize("value", [None, 5, ["a"], b"ab", b"\xff", "a\ud800", "\ud800"])
@pytest.mark.parametrize("method", ["candidates", "correction", "edit_distance_1", "edit_distance_2", "__contains__"])
@pytest.mark.parametrize("case_sensitive", [False, True])
def test_odd_types(method, value, case_sensitive):
    theirs, ours = build(["ab", "abc", "b\ud800"], case_sensitive)
    expected, actual = (outcome(getattr(speller, method), value) for speller in (theirs, ours))
    if method == "edit_distance_2" and isinstance(expected, list):
        expected, actual = Counter(expected), Counter(actual)
    if method == "correction" and isinstance(expected, str) and expected != actual:
        assert theirs[expected] == theirs[actual]
    else:
        assert actual == expected


@pytest.mark.parametrize("queries", [[b"AB", "x"], [None], [["a"]], [5], "ab", (w for w in ["ab", "q"])])
@pytest.mark.parametrize("method", ["known", "unknown"])
def test_odd_iterables(method, queries):
    queries = queries if isinstance(queries, str) else list(queries)
    theirs, ours = build(["ab"], False)
    assert outcome(getattr(ours, method), iter(queries)) == outcome(getattr(theirs, method), iter(queries))
