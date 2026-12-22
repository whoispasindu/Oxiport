"""Behaviour of the port that needs no comparison with the original."""

from __future__ import annotations

import copy
import pickle
import threading
from importlib.metadata import version

import oxiport_pyspellchecker
from oxiport_pyspellchecker import SpellChecker


def build(*words, cls=SpellChecker):
    speller = cls(language=None)
    speller.word_frequency.load_words(words)
    return speller


def test_overridden_methods_are_used():
    class OnlyShort(SpellChecker):
        def known(self, words):
            return {word for word in super().known(words) if len(word) < 4}

    assert build("abc", "abcd").candidates("abcc") == {"abc", "abcd"}
    assert build("abc", "abcd", cls=OnlyShort).candidates("abcc") == {"abc"}


def test_copies_are_independent():
    speller = build("abc")
    assert speller.candidates("abd") == {"abc"}
    for clone in (copy.deepcopy(speller), pickle.loads(pickle.dumps(speller))):
        clone.word_frequency.add("abe")
        assert clone.candidates("abd") == {"abc", "abe"}
        assert speller.candidates("abd") == {"abc"}


def test_direct_dictionary_swap_is_noticed():
    speller = build("abc", "xyz")
    assert speller.candidates("abd") == {"abc"}
    dictionary = speller.word_frequency.dictionary
    del dictionary["abc"]
    dictionary["abz"] = 1
    assert speller.candidates("abd") == {"abz"}


def test_threads_agree():
    speller = SpellChecker()
    expected = SpellChecker().candidates("korrectud")
    results = []
    threads = [threading.Thread(target=lambda: results.append(speller.candidates("korrectud"))) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 8


def test_versions():
    assert oxiport_pyspellchecker.__oxiport_version__ == version("oxiport-pyspellchecker")
    assert oxiport_pyspellchecker.__version__ == oxiport_pyspellchecker.__upstream_version__ == "0.9.1"
