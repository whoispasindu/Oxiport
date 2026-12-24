"""Results that the original gives, for cases that its own tests leave out."""

from __future__ import annotations

import builtins
import contextlib
import copy
import io
import json
import os
import pickle
import random
import subprocess
import sys
import threading
import typing
from collections.abc import Callable
from pathlib import Path

import pytest

import oxiport_langdetect as langdetect
from oxiport_langdetect import _fast, detector, detector_factory, language
from oxiport_langdetect.utils import lang_profile, ngram, unicode_block

Detector = detector.Detector
DetectorFactory = detector_factory.DetectorFactory
NGram = ngram.NGram
OPEN = io.open
TEXT = "War doesn't show who's right, just who's left. Ça dépend où? Привет мир 日本語 https://x.org a@b.cd"
JSON_1 = '{"freq":{"A":3,"B":6,"AB":2,"ABC":2,"a":5,"b":1},"n_words":[12,3,4],"name":"one"}'
JSON_2 = '{"freq":{"A":6,"B":3,"AA":3,"ABA":1,"a":1,"b":5},"n_words":[12,5,3],"name":"two"}'


class Python(Detector):
    """A subclass, which the original Python code serves."""


@pytest.fixture(autouse=True)
def seeded():
    DetectorFactory.seed = 0
    yield
    DetectorFactory.seed = None


@pytest.fixture(scope="module")
def factory() -> DetectorFactory:
    made = DetectorFactory()
    made.load_profile(langdetect.PROFILES_DIRECTORY)
    return made


def spy(function: Callable[..., bool], record: list[bool]) -> Callable[..., bool]:
    def call(*arguments: object) -> bool:
        record.append(True)
        record[-1] = function(*arguments)
        return record[-1]

    return call


@pytest.fixture
def used(monkeypatch: pytest.MonkeyPatch) -> dict[str, list[bool]]:
    """Which calls the Rust code served."""
    calls: dict[str, list[bool]] = {"append": [], "detect": [], "load_files": [], "load_texts": []}
    for name, record in calls.items():
        monkeypatch.setattr(_fast, name, spy(getattr(_fast, name), record))
    return calls


def state(found: Detector) -> tuple:
    """Everything a program can read after detection."""
    try:
        result = repr(found.get_probabilities())
    except Exception as error:
        result = (type(error).__name__, str(error), getattr(error, "code", None))
    random_state = found.random.getstate() if found.langprob is not None and found.seed is not None else None
    return result, found.text, repr(found.langprob), random_state


def run(cls: type, factory: DetectorFactory, *texts: str, **settings: object) -> tuple:
    found = cls(factory)
    for name, value in settings.items():
        setattr(found, name, value)
    for text in texts:
        found.append(text)
    return state(found)


def same(factory: DetectorFactory, *texts: str, **settings: object) -> tuple:
    """The result, which must not depend on who computes it."""
    ours = run(Detector, factory, *texts, **settings)
    assert ours == run(Python, factory, *texts, **settings)
    return ours


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("War doesn't show who's right, just who's left.", [("en", 0.9999985859701)]),
        ("Ein, zwei, drei, vier", [("de", 0.9999966625477)]),
        ("すべての人間は、生まれながらにして自由である。", [("ja", 0.9999999998730)]),
        ("Otec matka syn.", [("pl", 0.8571394483838), ("fi", 0.1428578795890)]),
    ],
)
def test_known_results(text: str, expected: list[tuple[str, float]], used):
    """The last digits depend on how the running Python adds floats."""
    result = langdetect.detect_langs(text)
    assert [(item.lang, round(item.prob, 13)) for item in result] == expected
    assert used["append"] == used["detect"] == [True]
    found = Python(detector_factory._factory)
    found.append(text)
    assert repr(found.get_probabilities()) == repr(result)
    assert langdetect.detect(text) == expected[0][0]


@pytest.mark.parametrize(
    "seed", [0, 1, -7, 2**70, -(2**32), 2**32 - 1, 0.0, -1.5, 1e300, float("inf"), "", "é 日", b"\0ab", None]
)
def test_seeds(factory: DetectorFactory, seed: object, used):
    DetectorFactory.seed = seed
    found = factory.create()
    found.append(TEXT)
    found.get_probabilities()
    assert used["detect"] == [True]
    if seed is not None:
        same(factory, TEXT)
        same(factory, "ab")


@pytest.mark.parametrize("seed", [float("nan"), True, bytearray(b"a")])
def test_seeds_left_to_python(factory: DetectorFactory, seed: object, used):
    DetectorFactory.seed = seed
    found = copy.deepcopy(factory).create()
    found.append(TEXT)
    assert found.get_probabilities()
    assert used["detect"] == [False]


def test_seed_of_a_type_that_random_refuses(used):
    made = DetectorFactory()
    made.load_json_profile([JSON_1, JSON_2])
    made.seed = (1,)
    found = made.create()
    found.append("A")
    try:
        found.get_probabilities()
    except TypeError:
        assert found.langprob == [0.0, 0.0]
    assert used["detect"] == [False]


@pytest.mark.parametrize("text", ["", "   ", "123 456", "http://example.com/x", "me@example.com"])
def test_no_features(factory: DetectorFactory, text: str, used):
    with pytest.raises(langdetect.LangDetectException) as error:
        langdetect.detect(text)
    assert (str(error.value), error.value.get_code()) == ("No features in text.", 5)
    assert used["detect"] == [True]
    same(factory, text)


@pytest.mark.parametrize("value", [None, 1, b"abc", ["a"]])
def test_not_a_text(value: object):
    with pytest.raises(TypeError) as ours:
        langdetect.detect(value)
    with pytest.raises(TypeError) as theirs:
        Detector.URL_RE.sub(" ", value)
    assert str(ours.value) == str(theirs.value)


@pytest.mark.parametrize(
    "text",
    [
        "http://" + "a" * 2075,
        "http://" + "a" * 2076 + "b",
        "http://" + "a" * 2077 + " https:/x httpss://y hhttps://z http:// é",
        "a" * 70 + "@bb.cc",
        "x@" + "b" * 255 + "." + "c" * 260,
        "x@b" + "." * 300,
        "x@" + "b" * 600,
        "x@b x@b. @bb a@@bb a@bb@cc.dd@ee",
        "A\u0300 e\u0301\u0301 \u01b0\u0323 b\u0300 \u0300 a",
        "a \xa0  \u2000 b\t\t\ud800\udc00 c",
        "\udcff\ud800 abc \U0001f600\x00",
        "ab " * 4000,
    ],
)
def test_cleaning(factory: DetectorFactory, text: str, used):
    ours, theirs = Detector(factory), Python(factory)
    for found in (ours, theirs):
        found.append(text)
        found.append(text)
    assert ours.text == theirs.text
    assert used["append"] == [True, True, False, False]
    assert state(ours) == state(theirs)


@pytest.mark.parametrize("limit", [-3, 0, 1, 4, 10**30])
def test_max_text_length(factory: DetectorFactory, limit: int):
    same(factory, "a  b  c  d", "  e", max_text_length=limit)


@pytest.mark.parametrize(
    "text",
    [
        "İİ ab ǅǅ ab \u1c89\u1c89 ab Ⓐ Ⓐ ab \U00010400\U00010400 ab",
        "ABC def GHi jKL ΓΔ Δε ДЖжж",
        "abc " * 3 + "бвгдежз " * 3,
        "一丁丂七 ぁアㄅㆠ가 ạẠḀỹ șț ی « » ° ",
    ],
)
def test_letters(factory: DetectorFactory, text: str):
    same(factory, text)


def test_long_text(factory: DetectorFactory):
    same(factory, "Все люди рождаются свободными и равными. " * 200, "I the you " * 100)


@pytest.mark.parametrize(
    "settings",
    [
        {"alpha": 1},
        {"alpha": -0.0},
        {"alpha": -1.0},
        {"alpha": 1e308},
        {"alpha": float("nan")},
        {"n_trial": 0},
        {"n_trial": -2},
        {"n_trial": 1},
        {"n_trial": 4},
        {"prior_map": [1.0] + [0.0] * 54},
        {"prior_map": [-1.0] * 55},
        {"prior_map": [float("inf")] * 55},
    ],
)
def test_settings(factory: DetectorFactory, settings: dict[str, object], used):
    same(factory, TEXT, **settings)
    assert used["detect"][0]


@pytest.mark.parametrize(
    "settings",
    [
        {"alpha": 2**60},
        {"n_trial": True},
        {"n_trial": 7.0},
        {"prior_map": [1] * 55},
        {"prior_map": [1.0] * 56},
        {"prior_map": [1.0] * 3},
        {"prior_map": (1.0,) * 55},
        {"prior_map": [0.0] * 55},
        {"langlist": ("en",) * 55},
        {"langlist": []},
        {"text": b"abc"},
        {"PROB_THRESHOLD": 0.0},
        {"_extract_ngrams": lambda: ["the"]},
    ],
)
def test_settings_left_to_python(factory: DetectorFactory, settings: dict[str, object], used):
    own = copy.deepcopy(factory)
    found = own.create()
    found.append(TEXT)
    for name, value in settings.items():
        setattr(found, name, value)
    state(found)
    assert used["detect"] == [False]


def test_too_many_languages(factory: DetectorFactory, used):
    found = copy.deepcopy(factory).create()
    found.langlist = found.langlist + ["xx"]
    found.append(TEXT)
    with pytest.raises(IndexError):
        found.detect()
    assert used["detect"] == [False]


def test_fewer_languages(factory: DetectorFactory, used):
    same(factory, TEXT, langlist=factory.langlist[:20])
    assert used["detect"][0]


def test_zero_probabilities(factory: DetectorFactory):
    found = copy.deepcopy(factory).create()
    found.prior_map = [0.0] * 55
    found.append(TEXT)
    with pytest.raises(ZeroDivisionError):
        found.detect()


@pytest.mark.parametrize("prior", [{"en": 1, "fr": 3}, {"en": 0.5, "xx": 9}])
def test_prior_map(factory: DetectorFactory, prior: dict[str, float]):
    found = factory.create()
    found.set_prior_map(prior)
    same(factory, TEXT, prior_map=found.prior_map)


@pytest.mark.parametrize(
    ("prior", "message"),
    [
        ({"en": -1}, "Prior probability must be non-negative."),
        ({"xx": 1}, "More one of prior probability must be non-zero."),
    ],
)
def test_prior_map_errors(factory: DetectorFactory, prior: dict[str, float], message: str):
    with pytest.raises(langdetect.LangDetectException, match=message):
        factory.create().set_prior_map(prior)


def test_python_path_keeps_the_others_in_rust(factory: DetectorFactory, used):
    for found in (Python(factory), factory.create()):
        found.append(TEXT)
        found.detect()
    assert used["detect"] == [False, True]


def test_verbose(factory: DetectorFactory, capsys: pytest.CaptureFixture[str], used):
    found = copy.deepcopy(factory).create()
    found.set_verbose()
    found.append("the é")
    found.detect()
    assert used["detect"] == [False]
    assert "\n==> [en:" in capsys.readouterr().out


@pytest.mark.parametrize(
    ("target", "name", "value"),
    [
        (Detector, "PROB_THRESHOLD", 0.0),
        (Detector, "ITERATION_LIMIT", 0),
        (Detector, "ALPHA_WIDTH", 5.0),
        (Detector, "BASE_FREQ", 10),
        (Detector, "CONV_THRESHOLD", 0.2),
        (Detector, "URL_RE", ngram.re.compile("who")),
        (Detector, "MAIL_RE", ngram.re.compile("who")),
        (Detector, "_init_probability", lambda self: [1.0] + [0.0] * 54),
        (Detector, "_normalize_prob", lambda self, prob: 1.0),
        (Detector, "cleaning_text", lambda self: None),
        (NGram, "N_GRAM", 2),
        (NGram, "LATIN1_EXCLUDED", "é"),
        (NGram, "TO_NORMALIZE_VI_CHARS", "a"),
        (NGram, "normalize", classmethod(lambda cls, ch: "a")),
        (NGram, "add_char", lambda self, ch: None),
        (detector, "NGram", type("Other", (NGram,), {"N_GRAM": 1})),
        (detector, "unicode_block", lambda ch: 0),
        (ngram, "unicode_block", lambda ch: 0),
        (unicode_block, "NUM_BLOCKS", 1),
    ],
)
def test_replaced(factory: DetectorFactory, monkeypatch: pytest.MonkeyPatch, used, target, name: str, value: object):
    with monkeypatch.context() as patch:
        patch.setattr(target, name, value)
        found = factory.create()
        found.append(TEXT)
        with contextlib.suppress(Exception):
            found.detect()
        assert used["append"] == used["detect"] == [False]
    fresh = factory.create()
    fresh.append(TEXT)
    assert fresh.detect() == "en"
    assert used["append"][-1] and used["detect"][-1]


@pytest.mark.parametrize(
    ("items", "index", "value", "text"),
    [
        (NGram.NORMALIZED_VI_CHARS, 0, "x" * 24, "a\u0300n a\u0300n"),
        (unicode_block._unicode_blocks, 8, (0, 0x400, 0x4FF), "привет"),
    ],
)
def test_changed_lists(factory: DetectorFactory, used, items: list, index: int, value: object, text: str):
    before = items[index]
    items[index] = value
    try:
        same(factory, text)
    finally:
        items[index] = before
    assert used["append"] == [False, False]


def test_changed_kanji_map(factory: DetectorFactory, monkeypatch: pytest.MonkeyPatch, used):
    monkeypatch.setitem(NGram.CJK_MAP, "龘", "一")
    same(factory, "龘龘 龘")
    assert used["detect"][0]
    monkeypatch.setitem(NGram.CJK_MAP, "龘", "一一")
    used["detect"].clear()
    same(factory, "龘龘 龘")
    assert used["detect"] == [False, False]


@pytest.mark.parametrize("name", ["seed", "gauss", "choice", "random", "_randbelow", "getrandbits"])
def test_replaced_random_methods(factory: DetectorFactory, monkeypatch: pytest.MonkeyPatch, used, name: str):
    original = getattr(random.Random, name)
    calls = []
    monkeypatch.setattr(random.Random, name, lambda *args: calls.append(name) or original(*args))
    found = copy.deepcopy(factory).create()
    found.append(TEXT)
    assert found.detect()
    assert calls and used["detect"] == [False]


def test_replaced_random_module(factory: DetectorFactory, monkeypatch: pytest.MonkeyPatch, used):
    class Module:
        class Random(random.Random):
            pass

    monkeypatch.setattr(detector, "random", Module)
    found = copy.deepcopy(factory).create()
    assert type(found.random) is Module.Random
    found.append(TEXT)
    found.detect()
    assert used["detect"] == [False]


def test_own_random(factory: DetectorFactory, used):
    class Own(random.Random):
        pass

    found = copy.deepcopy(factory).create()
    found.random = Own()
    found.append(TEXT)
    found.detect()
    assert used["detect"] == [False]


def test_random_that_was_read(factory: DetectorFactory, used):
    ours, theirs = factory.create(), Python(factory)
    kept = ours.random
    for found in (ours, theirs):
        found.append(TEXT)
        found.detect()
    assert used["detect"] == [True, False]
    assert ours.random is kept
    assert kept.getstate() == theirs.random.getstate()
    kept.random = lambda: 0.5
    ours.langprob = None
    ours.detect()
    assert used["detect"][-1] is False


def test_replaced_language(factory: DetectorFactory, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(language.Language, "__lt__", lambda self, other: self.lang < other.lang)
    monkeypatch.setattr(Detector, "PROB_THRESHOLD", Detector.PROB_THRESHOLD)
    found = factory.create()
    found.append(TEXT)
    names = [item.lang for item in found.get_probabilities()]
    assert names == sorted(names, reverse=True)


def test_word_map(factory: DetectorFactory, used):
    own = copy.deepcopy(factory)
    before = own.create()
    table = own.word_lang_prob_map
    assert table is own.word_lang_prob_map is before.word_lang_prob_map is own.create().word_lang_prob_map
    assert len(table["the"]) == 55 and table["the"][own.langlist.index("en")] > 0
    table.clear()
    table["the"] = [1.0 if name == "fi" else 0.0 for name in own.langlist]
    before.append("the")
    assert before.detect() == "fi"
    assert used["detect"] == [False]


def test_word_map_assigned(factory: DetectorFactory, used):
    own = copy.deepcopy(factory)
    old = own.create()
    own.word_lang_prob_map = {"z": [1.0] + [0.0] * 54}
    new = own.create()
    for found in (old, new):
        found.append("z the")
    assert new.detect() == own.langlist[0]
    assert old.detect() == "en"
    assert used["detect"] == [False, True]


def test_clear(factory: DetectorFactory, used):
    own = copy.deepcopy(factory)
    old = own.create()
    own.clear()
    assert own.langlist == [] and own.word_lang_prob_map == {}
    with pytest.raises(langdetect.LangDetectException, match="Need to load profiles."):
        own.create()
    old.append("the")
    assert old.detect()
    own.clear()
    own.load_profile(langdetect.PROFILES_DIRECTORY)
    assert used["load_files"] == [True]


@pytest.mark.parametrize("duplicate", [copy.copy, copy.deepcopy, lambda value: pickle.loads(pickle.dumps(value))])
def test_copies(factory: DetectorFactory, duplicate, used):
    expected = run(Detector, factory, TEXT)
    second = duplicate(factory)
    assert run(Detector, second, TEXT) == expected
    found = factory.create()
    found.append(TEXT)
    clone = duplicate(found)
    assert state(clone) == expected
    found.get_probabilities()
    assert state(duplicate(found)) == expected


def test_deep_copy_stays_in_rust(factory: DetectorFactory, used):
    found = factory.create()
    found.append(TEXT)
    found.detect()
    clone = copy.deepcopy(found)
    clone.langprob = None
    clone.detect()
    assert used["detect"] == [True, True]
    assert clone.random.getstate() == found.random.getstate()


def write(directory: Path, *profiles: str) -> str:
    for index, text in enumerate(profiles):
        (directory / f"{index}").write_text(text, encoding="utf-8")
    return str(directory)


def load(how: str, profiles: list[str], directory: Path) -> tuple:
    made = DetectorFactory()
    try:
        if how == "texts":
            made.load_json_profile(profiles)
        else:
            made.load_profile(write(directory, *profiles))
    except Exception as error:
        outcome = (type(error).__name__, str(error).replace(str(directory), "DIR"), getattr(error, "code", None))
    else:
        outcome = None
    return outcome, made.langlist, made.word_lang_prob_map


@pytest.mark.parametrize("how", ["texts", "files"])
@pytest.mark.parametrize(
    "second",
    [
        JSON_2,
        JSON_1,
        JSON_2[:-1],
        JSON_2 + "x",
        "\ufeff" + JSON_2,
        JSON_2.replace('"name"', '"nam"'),
        JSON_2.replace("[12,5,3]", "[0,5,3]"),
        JSON_2.replace("[12,5,3]", "[12]"),
        JSON_2.replace("[12,5,3]", "[12.5,5,3]"),
        JSON_2.replace('"A":6', '"A":6.5'),
        JSON_2.replace('"A":6', '"A":-6,"A":-0'),
        JSON_2.replace('"A":6', '"":1,"abcd":2,"\\u0041":7'),
        JSON_2.replace('"two"', '"\\u0074wo\\n"'),
        JSON_2.replace('"two"', "2"),
        " \n\t" + JSON_2.replace(",", " ,\r\n "),
    ],
)
def test_profiles(how: str, second: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, used):
    (tmp_path / "fast").mkdir()
    (tmp_path / "slow").mkdir()
    ours = load(how, [JSON_1, second], tmp_path / "fast")
    monkeypatch.setattr(_fast, "_core", None)
    theirs = load(how, [JSON_1, second], tmp_path / "slow")
    assert ours == theirs
    assert list(ours[2]) == list(theirs[2])
    assert repr(ours[2]) == repr(theirs[2])


def test_listing(tmp_path: Path, used):
    write(tmp_path, JSON_1, JSON_2)
    (tmp_path / ".hidden").write_text("junk")
    (tmp_path / "folder").mkdir()
    made = DetectorFactory()
    made.load_profile(tmp_path)
    assert used["load_files"] == [True]
    names = {"0": "one", "1": "two"}
    assert made.langlist == [names[file] for file in os.listdir(tmp_path) if file in names]
    assert {len(row) for row in made.word_lang_prob_map.values()} == {4}
    for seed in (0, 1):
        made.seed = seed
        same(made, "A B AB ab")


def test_missing_and_empty_directories(tmp_path: Path):
    with pytest.raises(FileNotFoundError):
        DetectorFactory().load_profile(str(tmp_path / "none"))
    with pytest.raises(langdetect.LangDetectException) as error:
        DetectorFactory().load_profile(str(tmp_path))
    assert (str(error.value), error.value.code) == ("Not found profile: " + str(tmp_path), 4)
    with pytest.raises(langdetect.LangDetectException, match="Need more than 2 profiles."):
        DetectorFactory().load_json_profile([JSON_1])


def test_second_load(factory: DetectorFactory, used):
    own = copy.deepcopy(factory)
    with pytest.raises(langdetect.LangDetectException) as error:
        own.load_profile(langdetect.PROFILES_DIRECTORY)
    assert error.value.code == 1
    assert used["load_files"] == [False]


def opened_by_another(*args: object, **kwargs: object):
    return OPEN(*args, **kwargs)


@pytest.mark.parametrize(
    ("target", "name", "value"),
    [
        (DetectorFactory, "add_profile", lambda self, profile, index, langsize: self.langlist.append("x")),
        (lang_profile.LangProfile, "MINIMUM_FREQ", 3),
        (detector_factory, "LangProfile", lambda **data: lang_profile.LangProfile(**data)),
        (detector_factory, "json", type("Json", (), {"load": staticmethod(json.load), "loads": json.loads})),
        (detector_factory, "os", type("Os", (), {"listdir": staticmethod(os.listdir)})),
        (detector_factory, "path", type("Path", (), {"join": os.path.join, "isfile": os.path.isfile})),
        (io, "open", opened_by_another),
        (builtins, "open", opened_by_another),
    ],
)
def test_loading_left_to_python(monkeypatch: pytest.MonkeyPatch, used, target, name: str, value: object):
    monkeypatch.setattr(target, name, value, raising=False)
    DetectorFactory().load_profile(langdetect.PROFILES_DIRECTORY)
    assert used["load_files"] == [False]


def test_open_in_the_module(monkeypatch: pytest.MonkeyPatch, used):
    monkeypatch.setattr(detector_factory, "open", open, raising=False)
    DetectorFactory().load_profile(langdetect.PROFILES_DIRECTORY)
    assert used["load_files"] == [False]


def test_factory_with_additions(used):
    class Own(DetectorFactory):
        pass

    taken = DetectorFactory()
    table = taken.word_lang_prob_map
    extra = DetectorFactory()
    extra.extra = 1
    for made in (Own(), taken, extra):
        made.load_profile(langdetect.PROFILES_DIRECTORY)
        assert made.create()
    assert used["load_files"] == [False, False, False]
    assert table is taken.word_lang_prob_map and "the" in table


def test_interrupted_loading(monkeypatch: pytest.MonkeyPatch):
    calls = []

    def isfile(name: str) -> bool:
        calls.append(name)
        if len(calls) == 3:
            raise KeyboardInterrupt
        return True

    monkeypatch.setattr(os.path, "isfile", isfile)
    made = DetectorFactory()
    with pytest.raises(KeyboardInterrupt):
        made.load_profile(langdetect.PROFILES_DIRECTORY)
    assert len(made.langlist) == 2
    assert made.create()


def test_attributes():
    assert not hasattr(Detector, "word_lang_prob_map") and not hasattr(Detector, "random")
    assert not hasattr(DetectorFactory, "word_lang_prob_map")
    found = Detector.__new__(Detector)
    assert not hasattr(found, "word_lang_prob_map") and not hasattr(found, "random")


JSON_3 = '{"freq":{"x":3,"xy":1},"n_words":[4,1,1],"name":"three"}'
JSON_4 = '{"freq":{"y":3,"yx":1},"n_words":[4,1,1],"name":"four"}'


def test_replaced_gram_length_of_the_same_value(factory: DetectorFactory, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(NGram, "N_GRAM", 3.0)
    found = factory.create()
    found.append("the")
    with pytest.raises(TypeError):
        found.detect()


def test_replaced_random_class(factory: DetectorFactory, monkeypatch: pytest.MonkeyPatch, used):
    class Own(random.Random):
        pass

    monkeypatch.setattr(random, "Random", Own)
    found = factory.create()
    found.append(TEXT)
    found.detect()
    assert type(found.random) is Own and used["detect"] == [False]


class Other(str):
    pass


def test_text_of_another_type(factory: DetectorFactory, used):
    found = factory.create()
    found.text = Other()
    found.append("the")
    assert found.text == "the" and used["append"] == [False]


@pytest.mark.parametrize(("limit", "expected"), [(3.5, "ab"), (True, "a")])
def test_limit_of_another_type(factory: DetectorFactory, limit: object, expected: str, used):
    found = factory.create()
    found.set_max_text_length(limit)
    found.append("ab")
    assert found.text == expected and used["append"] == [False]


def test_seed_that_cannot_be_encoded(factory: DetectorFactory):
    found = copy.deepcopy(factory).create()
    found.seed = "\ud800"
    found.append("the")
    with pytest.raises(UnicodeEncodeError):
        found.detect()


def test_languages_without_words():
    made = DetectorFactory()
    made.langlist.append("none")
    found = made.create()
    found.append("the")
    with pytest.raises(langdetect.LangDetectException, match="No features in text."):
        found.detect()


def test_languages_that_were_there_before(used):
    made = DetectorFactory()
    made.langlist.append("zz")
    made.load_json_profile([JSON_1, JSON_2])
    assert used["load_texts"] == [False]
    assert made.langlist == ["zz", "one", "two"]


def test_languages_that_are_not_a_list():
    made = DetectorFactory()
    made.langlist = ()
    with pytest.raises(langdetect.LangDetectException) as error:
        made.load_profile(langdetect.PROFILES_DIRECTORY)
    assert error.value.code == 1


def test_factory_without_init():
    made = DetectorFactory.__new__(DetectorFactory)
    made.langlist = []
    with pytest.raises(langdetect.LangDetectException) as error:
        made.load_profile(langdetect.PROFILES_DIRECTORY)
    assert error.value.code == 1


def test_loading_keeps_the_old_words(used):
    made = DetectorFactory()
    made.load_json_profile([JSON_1, JSON_2])
    made.langlist.clear()
    made.load_json_profile([JSON_3, JSON_4])
    assert used["load_texts"] == [True, False]
    assert {"A", "x"} <= made.word_lang_prob_map.keys()


class BytesPath(os.PathLike):
    def __fspath__(self) -> bytes:
        return os.fsencode(langdetect.PROFILES_DIRECTORY)


@pytest.mark.parametrize("directory", [os.fsencode(langdetect.PROFILES_DIRECTORY), BytesPath()])
def test_directory_as_bytes(directory: object):
    with pytest.raises(TypeError):
        DetectorFactory().load_profile(directory)


@pytest.mark.parametrize(("second", "expected"), [(JSON_2, ["one", "two"]), ("junk", None)])
def test_profiles_that_can_be_read_once(second: str, expected: list[str] | None):
    class Once:
        items = iter([JSON_1, second])

        def __len__(self) -> int:
            return 2

        def __iter__(self):
            return self.items

    made = DetectorFactory()
    if expected is None:
        with pytest.raises(langdetect.LangDetectException, match="Profile format error."):
            made.load_json_profile(Once())
    else:
        made.load_json_profile(Once())
        assert made.langlist == expected


class Words:
    """A `word_lang_prob_map` of a subclass, which knows one word."""

    def __get__(self, instance: object, owner: type | None = None) -> dict:
        return {"q": [1.0, 0.0]}

    def __set__(self, instance: object, value: object) -> None:
        instance.__dict__["assigned"] = value


@pytest.mark.parametrize("base", [DetectorFactory, Detector])
def test_word_map_of_a_subclass(base: type):
    made = DetectorFactory()
    made.load_json_profile([JSON_1, JSON_2])
    cls = type("Own", (base,), {"word_lang_prob_map": Words()})
    if base is Detector:
        found = cls(made)
    else:
        made.__class__ = cls
        found = Python(made)
    found.append("q")
    assert found.detect() == "one"


def test_clearing_a_subclass():
    made = type("Own", (DetectorFactory,), {"word_lang_prob_map": Words()})()
    made.clear()
    assert made.__dict__["assigned"] == {}


def test_loading_after_words_were_looked_up(used):
    made = DetectorFactory()
    made.langlist.append("none")
    found = Python(made)
    found.append("A")
    with contextlib.suppress(langdetect.LangDetectException):
        found.detect()
    made.langlist.clear()
    made.load_json_profile([JSON_1, JSON_2])
    assert used["load_texts"] == [True]
    assert "A" in found.word_lang_prob_map


def fresh_python(code: str) -> str:
    """What a new Python prints for this code."""
    result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=120)
    assert result.returncode == 0, result.stderr
    return result.stdout.strip()


@pytest.mark.parametrize("name", ["detector", "detector_factory"])
def test_reloading_a_module(name: str):
    code = f"""
import importlib, oxiport_langdetect as package
importlib.reload(package.{name})
package.detector_factory.DetectorFactory.seed = 0
print(package.detector_factory.detect('Hello my friend, how are you today?'))
"""
    assert fresh_python(code) == "en"


def test_another_name_in_sys_modules():
    code = """
import sys, oxiport_langdetect
sys.modules['alias'] = oxiport_langdetect
from alias.detector_factory import DetectorFactory, PROFILES_DIRECTORY
DetectorFactory.seed = 0
factory = DetectorFactory()
factory.load_profile(PROFILES_DIRECTORY)
found = factory.create()
found.append('Hello my friend, how are you today?')
print(found.detect())
"""
    assert fresh_python(code) == "en"


def test_threads_that_use_a_factory_while_it_loads():
    made = DetectorFactory()
    stop = threading.Event()

    def look() -> None:
        while not stop.is_set():
            with contextlib.suppress(langdetect.LangDetectException, IndexError):
                found = made.create()
                found.append("Hello my friend")
                found.detect()

    threads = [threading.Thread(target=look) for _ in range(3)]
    interval = sys.getswitchinterval()
    sys.setswitchinterval(1e-5)
    try:
        for thread in threads:
            thread.start()
        made.load_profile(langdetect.PROFILES_DIRECTORY)
    finally:
        stop.set()
        for thread in threads:
            thread.join()
        sys.setswitchinterval(interval)
    assert len(made.langlist) == 55
    assert len(made.word_lang_prob_map) == 87598


def test_verbose_output_goes_past_a_replaced_print(factory, monkeypatch, capsys):
    calls = []
    monkeypatch.setattr(builtins, "print", lambda *arguments: calls.append(arguments))
    found = factory.create()
    found.set_verbose()
    found.append("Hello my friend")
    found.detect()
    assert not calls
    assert "==>" in capsys.readouterr().out


@pytest.mark.parametrize("name", ["load", "loads"])
def test_replaced_json(tmp_path: Path, monkeypatch, name: str):
    for number, text in enumerate([JSON_1, JSON_2]):
        (tmp_path / str(number)).write_text(text, encoding="utf-8")
    original, calls = getattr(json, name), []

    def counted(*arguments: object, **options: object) -> object:
        calls.append(name)
        return original(*arguments, **options)

    monkeypatch.setattr(json, name, counted)
    made = DetectorFactory()
    if name == "load":
        made.load_profile(str(tmp_path))
    else:
        made.load_json_profile([JSON_1, JSON_2])
    assert len(calls) == 2


@pytest.mark.parametrize("error", [ValueError("boom"), KeyboardInterrupt()])
def test_errors_while_looking_for_files(tmp_path: Path, monkeypatch, error: BaseException):
    for number, text in enumerate([JSON_1, JSON_2]):
        (tmp_path / str(number)).write_text(text, encoding="utf-8")

    def isfile(name: str) -> bool:
        if name.endswith("1"):
            raise error
        return True

    monkeypatch.setattr(detector_factory.path, "isfile", isfile)
    monkeypatch.setattr(detector_factory.os, "listdir", lambda _: ["0", "1"])
    made = DetectorFactory()
    with pytest.raises(type(error)) as caught:
        made.load_profile(str(tmp_path))
    assert caught.value is error
    assert made.langlist == ["one"]


def test_messages_for_missing_attributes(factory):
    found = factory.create()
    del found.random
    del found.word_lang_prob_map
    for name in ("random", "word_lang_prob_map"):
        with pytest.raises(AttributeError) as caught:
            getattr(found, name)
        assert str(caught.value) == f"'Detector' object has no attribute '{name}'"
        with pytest.raises(AttributeError) as caught:
            getattr(Detector, name)
        assert str(caught.value) == f"type object 'Detector' has no attribute '{name}'"
        with pytest.raises(AttributeError) as caught:
            delattr(found, name)
        expected = name if sys.version_info < (3, 11) else f"'Detector' object has no attribute '{name}'"
        assert str(caught.value) == expected


def test_subclasses_with_a_random_of_their_own(factory):
    class Slots(Detector):
        __slots__ = ("random",)

    class Text(Detector):
        random = "x"

    class Fixed(Detector):
        random = property(lambda self: None)

    for cls in (Slots, Text):
        found = cls(factory)
        found.append("Hello my friend, how are you today?")
        assert found.detect() == "en"
    with pytest.raises(AttributeError):
        Fixed(factory)


def test_subclass_that_watches_its_attributes(factory):
    seen = []

    class Watching(Detector):
        def __setattr__(self, name: str, value: object) -> None:
            seen.append(name)
            super().__setattr__(name, value)

    made = DetectorFactory()
    made.load_json_profile([JSON_1, JSON_2])
    Watching(made)
    assert seen[:4] == ["word_lang_prob_map", "langlist", "seed", "random"]


def test_factory_without_languages_attribute():
    made = DetectorFactory()
    del made.langlist
    with pytest.raises(langdetect.LangDetectException, match="Profile format error."):
        made.load_json_profile([JSON_1, JSON_2])


def test_annotations_keep_the_fast_path(factory, used):
    typing.get_type_hints(Detector)
    found = factory.create()
    found.append("Hello my friend")
    found.detect()
    assert used["detect"] == [True]


def test_negative_zero_in_the_word_map():
    made = DetectorFactory()
    made.load_json_profile(['{"freq":{"a":0},"n_words":[-1,1,1],"name":"one"}', JSON_2])
    assert repr(made.word_lang_prob_map["a"][0]) == "-0.0"


@pytest.mark.parametrize("filler", ["a", " ", "a\u0300", "http://x.org/a?b ", "me@x.org ", "Đ\u0309"])
def test_long_texts_keep_the_same_part(factory, filler: str):
    limit = 50
    for shift in range(0, 60, 7):
        text = "b" * shift + filler * 9000 + " end"
        found, checked = factory.create(), Python(factory)
        for each in (found, checked):
            each.set_max_text_length(limit)
            each.append(text)
        assert found.text == checked.text
