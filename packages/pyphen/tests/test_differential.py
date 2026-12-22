"""Compares the port with the original on generated words and dictionaries."""

from __future__ import annotations

import tempfile
from pathlib import Path

import pytest
from hypothesis import example, given, settings
from hypothesis import strategies as st

import oxiport_pyphen as port

original = pytest.importorskip("pyphen", reason="Pyphen 0.19 needs Python 3.11")

LANGUAGES = ["ca", "cs_CZ", "de_DE", "el_GR", "en_US", "fr", "hu_HU", "nl_NL", "ru_RU", "th_TH", "uk_UA"]
PATTERN_TEXT = "ab.c01234589/=,-^ef%# \t\x1c\xa0\u0663é"
INHERITED_NAMES = {"name", "path", "short_name"}


def result(function):
    try:
        return function()
    except Exception as error:
        return type(error), str(error)


def describe(points):
    return [(int(point), point.data, type(point).__name__) for point in points]


def describe_dictionary(hyphenation):
    patterns = {
        tags: (start, [(int(value), getattr(value, "data", "none")) for value in values])
        for tags, (start, values) in hyphenation.patterns.items()
    }
    return list(patterns.items()), hyphenation.maxlen


def every_result(hyphenator, word, width, hyphen):
    return [
        result(lambda: describe(hyphenator.hd.positions(word))),
        result(lambda: describe(hyphenator.positions(word))),
        result(lambda: list(hyphenator.iterate(word))),
        result(lambda: hyphenator.wrap(word, width, hyphen)),
        result(lambda: hyphenator.inserted(word, hyphen)),
    ]


def test_version():
    assert port.__version__ == port.__upstream_version__ == original.__version__


def test_public_names():
    public = {name for name in dir(original) if not name.startswith("_")} - INHERITED_NAMES
    assert public <= set(dir(port))


def test_languages():
    assert list(port.LANGUAGES) == list(original.LANGUAGES)
    for language, path in original.LANGUAGES.items():
        assert port.LANGUAGES[language].read_bytes() == path.read_bytes()


@given(st.text(alphabet="abcdefhilnorstuxzABCDEFUSX_-", max_size=12))
def test_language_fallback(language):
    assert port.language_fallback(language) == original.language_fallback(language)


@pytest.mark.parametrize("path", sorted(set(original.LANGUAGES.values())), ids=lambda path: path.stem)
def test_every_dictionary(path):
    assert describe_dictionary(port.HyphDict(path)) == describe_dictionary(original.HyphDict(path))


@pytest.mark.parametrize("language", LANGUAGES)
def test_words(language):
    theirs, ours = original.Pyphen(lang=language), port.Pyphen(lang=language)
    pieces = [tags.strip(".") for tags in list(theirs.hd.patterns)[::7]]
    words = st.one_of(st.lists(st.sampled_from(pieces), max_size=5).map("".join), st.text(max_size=20))
    change_case = st.sampled_from([str, str.upper, str.title])

    @settings(deadline=None, max_examples=300)
    @given(words, change_case, st.integers(-2, 30), st.sampled_from(["-", "", "\u00ad", "=="]))
    def compare(word, change, width, hyphen):
        word = change(word)
        assert every_result(ours, word, width, hyphen) == every_result(theirs, word, width, hyphen)

    compare()
    assert ours.hd._find_engine() is not None


@settings(deadline=None, max_examples=1000)
@given(
    st.lists(st.text(alphabet=PATTERN_TEXT, max_size=14), max_size=8),
    st.lists(st.text(alphabet="abcefé./=", max_size=12), max_size=5),
    st.integers(-1, 3),
    st.integers(-1, 3),
)
@example(["a1b/x=y,1,2", "1b"], ["ab"], 0, 0)
@example([".a1b/a=b, 2 ,-1"], ["ab", "AB"], 0, 0)
@example(["a1b/x=y,-9223372036854775808,1"], ["ab"], 0, 0)
@example(["a1b/x=y,\x1c1,2"], ["ab"], 0, 0)
@example(["a1b/x=y,\xa01\t,2"], ["ab"], 0, 0)
@example(["12a3"], ["a", "aa"], 0, 0)
@example(["^^41b1c"], ["abc"], 0, 0)
def test_generated_dictionaries(patterns, words, left, right):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder, "hyph_test.dic")
        path.write_text("\n".join(["UTF-8", *patterns]), encoding="utf-8", newline="")
        theirs = result(lambda: original.Pyphen(path, left=left, right=right, cache=False))
        ours = result(lambda: port.Pyphen(path, left=left, right=right, cache=False))
        original.hdcache.pop(path, None)
        port.hdcache.pop(path, None)
    if isinstance(theirs, tuple):
        assert ours == theirs
        return
    for word in words:
        assert every_result(ours, word, 5, "-") == every_result(theirs, word, 5, "-")
    assert describe_dictionary(ours.hd) == describe_dictionary(theirs.hd)
