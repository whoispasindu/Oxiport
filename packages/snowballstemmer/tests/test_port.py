"""The Python side: the interface of the original, and when the Python code has to do the work."""

from __future__ import annotations

import copy
import importlib
import inspect
import pickle
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from snowball_words import outcome, python_stem, uses_rust, words

import oxiport_snowballstemmer
from oxiport_snowballstemmer import basestemmer, english_stemmer
from oxiport_snowballstemmer.among import Among
from oxiport_snowballstemmer.basestemmer import BaseStemmer
from oxiport_snowballstemmer.english_stemmer import EnglishStemmer

ROOT = Path(__file__).resolve().parent.parent
WORDS = ["cats", "running", "generously", "skies", "yelling", "nationality", "happiness", "dying"]


@pytest.fixture
def english():
    return oxiport_snowballstemmer.stemmer("English")


def assert_as_python(stemmer, rust: bool):
    reference = copy.copy(stemmer)
    assert uses_rust(copy.copy(stemmer)) is rust
    for word in WORDS:
        assert outcome(stemmer.stemWord, word) == outcome(python_stem, reference, word)
        assert vars(stemmer) == vars(reference)
    assert outcome(stemmer.stemWords, WORDS) == outcome(lambda: [python_stem(reference, word) for word in WORDS])


def test_interface(english):
    assert oxiport_snowballstemmer.__all__ == ("language", "stemmer")
    assert str(inspect.signature(BaseStemmer.stemWord)) == "(self, word)"
    assert str(inspect.signature(BaseStemmer.stemWords)) == "(self, words)"
    assert english.stemWords(WORDS)[:3] == ["cat", "run", "generous"]
    with pytest.raises(KeyError, match="Stemming algorithm 'klingon' not found"):
        oxiport_snowballstemmer.stemmer("Klingon")
    with pytest.raises(AttributeError):
        exec("from oxiport_snowballstemmer import *")


def test_unchanged_word_is_the_same_object(english):
    word = "".join(["c", "a", "t"])
    assert english.stemWord(word) is word
    assert english.current is word
    assert english.stemWords([word])[0] is word


class Text(str):
    pass


@pytest.mark.parametrize(
    "word", [Text("cats"), "cats\ud800", b"cats", None, 7, ["c", "a", "t", "s"], ("c",), bytearray(b"cats")]
)
def test_other_words(english, word):
    reference = EnglishStemmer()
    assert not uses_rust(EnglishStemmer(), word)
    assert outcome(english.stemWord, word) == outcome(python_stem, reference, word)
    assert vars(english) == vars(reference)


@pytest.mark.parametrize(
    "make",
    [
        lambda: ["cats", "running", None, "skies"],
        lambda: ("cats", 7),
        lambda: ["cats", "a\ud800", "running"],
        lambda: ["cats", Text("running")],
        lambda: "running",
        lambda: (word for word in WORDS),
        lambda: {"cats": 1, "running": 2},
        lambda: ["a"] * 30000 + [None],
        lambda: 7,
    ],
)
def test_other_lists(english, make):
    reference = EnglishStemmer()
    expected = outcome(lambda: [python_stem(reference, word) for word in make()])
    assert outcome(english.stemWords, make()) == expected
    assert vars(english) == vars(reference)


def test_iterable_that_changes_the_stemmer(english):
    def changing():
        yield "cats"
        english.stemWord = str.upper
        yield "cats"

    assert english.stemWords(changing()) == ["cat", "CATS"]


def test_very_long_word(english):
    word = "ay" * 100_000
    assert not uses_rust(EnglishStemmer(), word)
    assert english.stemWord(word) == python_stem(EnglishStemmer(), word)


def test_copies_stay_fast(english):
    assert_as_python(pickle.loads(pickle.dumps(english)), rust=True)
    assert_as_python(copy.deepcopy(english), rust=True)
    getattr(EnglishStemmer, "__annotations__", None)
    assert_as_python(english, rust=True)


def test_unrelated_attribute(english):
    english.name = "mine"
    assert_as_python(english, rust=True)


def test_subclass():
    class Loud(EnglishStemmer):
        pass

    assert_as_python(Loud(), rust=False)


@pytest.mark.parametrize(
    ("owner", "name", "value"),
    [
        (EnglishStemmer, "g_v", {"a"}),
        (EnglishStemmer, "a_0", EnglishStemmer.a_1),
        (EnglishStemmer, "as_11", tuple("z" * 40)),
        (EnglishStemmer, "_EnglishStemmer__r_shortv", lambda self: False),
        (EnglishStemmer, "_stem", lambda self: True),
        (EnglishStemmer, "find_among", lambda self, table: 0),
        (BaseStemmer, "find_among_b", lambda self, table: 0),
        (BaseStemmer, "slice_from", lambda self, text: None),
        (english_stemmer, "EnglishStemmer", type("Other", (EnglishStemmer,), {"g_v": {"a"}})),
        (basestemmer, "len", lambda text: 2),
        (basestemmer, "ord", lambda character: 0),
    ],
)
def test_replaced(monkeypatch, english, owner, name, value):
    with monkeypatch.context() as patch:
        patch.setattr(owner, name, value, raising=False)
        assert_as_python(english, rust=False)
    if owner is not EnglishStemmer or name in vars(EnglishStemmer):
        assert_as_python(EnglishStemmer(), rust=True)


@pytest.mark.parametrize("name", ["set_current", "get_current", "_stem", "find_among", "stemWord"])
def test_replaced_on_the_object(english, name):
    replacements = {
        "set_current": lambda value: BaseStemmer.set_current(english, value.upper()),
        "get_current": lambda: "other",
        "_stem": lambda: True,
        "find_among": lambda table: 0,
        "stemWord": str.upper,
    }
    setattr(english, name, replacements[name])
    assert not uses_rust(english)
    if name == "stemWord":
        assert english.stemWords(["cats"]) == ["CATS"]


@pytest.mark.parametrize(
    ("table", "change"),
    [
        ("g_v", lambda table: table.remove("a")),
        ("g_v", lambda table: table.add("t")),
        ("a_11", lambda table: table.pop()),
        ("a_7", lambda table: table.__setitem__(0, table[-1])),
    ],
)
def test_changed_in_place(english, table, change):
    values = getattr(EnglishStemmer, table)
    before = values.copy()
    try:
        change(values)
        assert_as_python(english, rust=False)
    finally:
        values.clear()
        (values.extend if isinstance(values, list) else values.update)(before)
    assert_as_python(english, rust=True)


def test_deleted_from_module(monkeypatch, english):
    basestemmer.len = len
    assert not uses_rust(english)
    del basestemmer.len
    assert uses_rust(english)
    with monkeypatch.context() as patch:
        patch.delattr(english_stemmer, "Among")
        assert not uses_rust(english)
    assert uses_rust(english)


def set_result(entry):
    entry.result = 1


def set_names(entry):
    entry.__dict__ = {**vars(entry), "result": 1}


def set_class(entry):
    entry.__class__ = type("Other", (Among,), {})


@pytest.mark.parametrize("change", [set_result, set_names, set_class])
def test_changed_entry(english, change):
    entries = [entry for table in ("a_7", "a_8", "a_9") for entry in getattr(EnglishStemmer, table)]
    before = [vars(entry).copy() for entry in entries]
    for entry in entries:
        change(entry)
    assert_as_python(english, rust=False)
    for entry, names in zip(entries, before):
        entry.__class__ = Among
        for name, value in names.items():
            setattr(entry, name, value)
    assert_as_python(EnglishStemmer(), rust=True)


def test_deleted_from_entry(english):
    entry = EnglishStemmer.a_7[0]
    with pytest.raises(AttributeError):
        del entry.nope
    assert uses_rust(english)
    method = entry.method
    del entry.method
    assert not uses_rust(english)
    entry.method = method
    assert uses_rust(english)


def test_changed_entry_class(monkeypatch, english):
    with monkeypatch.context() as patch:
        patch.setattr(Among, "result", property(lambda entry: 1), raising=False)
        assert not uses_rust(english)
    assert uses_rust(english)


def test_own_entries_change_nothing(english):
    entry = Among("new", -1, 1)
    entry.result = 2
    assert entry.result == 2
    assert_as_python(english, rust=True)


def test_reloaded_modules(english):
    french = oxiport_snowballstemmer.stemmer("french")
    importlib.reload(sys.modules[type(french).__module__])
    assert not uses_rust(french)
    assert french.stemWord("continuation") == "continu"
    english_stemmer.__doc__ = english_stemmer.__doc__
    assert uses_rust(english)


def test_modules_are_plain():
    assert type(english_stemmer) is type(sys)
    assert type(basestemmer) is type(sys)


def test_words_that_call_a_routine_again_and_again():
    turkish = oxiport_snowballstemmer.stemmer("turkish")
    assert uses_rust(turkish, "a" + "kinin" * 40 + "ki")
    assert not uses_rust(turkish, "a" + "kinin" * 60 + "ki")
    with pytest.raises(RecursionError):
        turkish.stemWord("a" + "kinin" * 19_998 + "ki")


def test_imported_again():
    """An old copy of the library must not stay in memory."""
    code = """
import gc, sys, weakref
def load():
    for name in [name for name in sys.modules if name.startswith("oxiport_snowballstemmer")]:
        if not name.endswith("_core"):
            del sys.modules[name]
    import oxiport_snowballstemmer
    stemmer = oxiport_snowballstemmer.stemmer("english")
    assert stemmer.stemWord("cats") == "cat"
    return weakref.ref(type(stemmer))
old = load()
new = load()
gc.collect()
assert old() is None
assert new() is not None
"""
    subprocess.run([sys.executable, "-c", code], check=True)


def test_generated_files_are_up_to_date(tmp_path):
    if shutil.which("rustfmt") is None:
        pytest.skip("needs rustfmt")
    subprocess.run([sys.executable, str(ROOT / "generate" / "translate.py"), str(tmp_path)], check=True)
    made = {path.name: path.read_bytes() for path in tmp_path.iterdir()}
    assert made == {path.name: path.read_bytes() for path in (ROOT / "src" / "stemmers").iterdir()}


def test_words_are_varied():
    assert len(set(words("english", 1, 500))) > 400
