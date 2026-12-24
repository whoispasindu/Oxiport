"""Compares the port with the original on random texts, seeds and settings."""

from __future__ import annotations

import random
from collections.abc import Callable
from functools import partial
from types import ModuleType
from typing import Any

import pytest

import oxiport_langdetect as port

original = pytest.importorskip("langdetect")

ALPHABETS = [
    "the quick brown fox jumps over lazy dog ",
    "der die das und ist über Straße ",
    "être où ça déjà élève ",
    "быстрая коричневая лиса и собака ",
    "στην Ελλάδα είναι καλά ",
    "العربية لغة جميلة ی ",
    "हिन्दी भाषा बहुत सुंदर है ",
    "ภาษาไทยง่ายมาก ",
    "漢字かなカナ交じり文한국어조선말ㄅㄆ",
    "tiếng Việt a\u0300e\u0301o\u0303u\u0309y\u0323\u0302 ",
    "ABCDEF GHIJ İǅⒶ\U00010400 ",
    "0123456789 .,;:!?-_@/#&=+~%\n\t\xa0\u2000\u3000 ",
    "\x00\ud800\udcff\U0001f600\u0219\u021b\u1ea1",
]
PIECES = ["http://a.b/c?d=1 ", "https://", "me@host.org ", "@", "x" * 70 + "@y.zz ", "http://" + "a" * 2077]
SEEDS = [0, 0, 7, -(2**80), 2**32, 1.5, float("inf"), "seed", "é", b"\0\1", None]


def text(rng: random.Random) -> str:
    parts = []
    for _ in range(rng.choice([0, 1, 2, 4, 8])):
        if rng.random() < 0.15:
            parts.append(rng.choice(PIECES))
        else:
            letters = rng.choice(ALPHABETS)
            parts.append("".join(rng.choice(letters) for _ in range(rng.randrange(1, 40))))
    return "".join(parts) * (500 if rng.random() < 0.005 else 1)


def outcome(function: Callable[[], Any]) -> tuple:
    try:
        return "ok", repr(function())
    except Exception as error:
        return type(error).__name__, str(error), getattr(error, "code", None)


def settings(rng: random.Random) -> dict[str, Any]:
    choices = {
        "alpha": [0.1, 1, 0.0, -0.5, 5.0],
        "n_trial": [0, 1, 3, 12],
        "max_text_length": [-1, 0, 5, 40, 10**30],
        "prior": [{"en": 1, "fr": 2.5}, {"ja": 1}, {"xx": 1}, {"de": -1}, {}],
    }
    return {name: rng.choice(values) for name, values in choices.items() if rng.random() < 0.15}


def scenario(library: ModuleType, case: int) -> list[Any]:
    rng = random.Random(case)
    seed = rng.choice(SEEDS)
    library.DetectorFactory.seed = seed
    try:
        library.detector_factory.init_factory()
        found = library.detector_factory._factory.create()
    finally:
        library.DetectorFactory.seed = None
    chosen = settings(rng)
    log: list[Any] = []
    if "prior" in chosen:
        prior = chosen.pop("prior")
        log.append(outcome(lambda: found.set_prior_map(prior)))
    for name, value in chosen.items():
        setattr(found, name, value)
    for _ in range(rng.choice([1, 1, 2, 3])):
        value = text(rng)
        log.append(outcome(partial(found.append, value)))
    result = outcome(found.get_probabilities)
    log += [result if seed is not None else result[0], found.text]
    if seed is not None and result[0] == "ok":
        log += [outcome(found.detect), repr(found.langprob), found.random.getstate()]
    return log


@pytest.mark.parametrize("batch", range(8))
def test_random_scenarios(batch: int):
    for case in range(batch * 100, batch * 100 + 100):
        assert scenario(port, case) == scenario(original, case), case


def test_module_functions():
    rng = random.Random(1)
    try:
        port.DetectorFactory.seed = original.DetectorFactory.seed = 0
        for _ in range(300):
            value = text(rng)
            for name in ("detect", "detect_langs"):
                ours = outcome(partial(getattr(port, name), value))
                assert ours == outcome(partial(getattr(original, name), value)), value
    finally:
        port.DetectorFactory.seed = original.DetectorFactory.seed = None


def test_loaded_factory():
    for library in (port, original):
        library.detector_factory.init_factory()
    ours, theirs = port.detector_factory._factory, original.detector_factory._factory
    assert ours.get_lang_list() == theirs.get_lang_list()
    made = port.DetectorFactory()
    made.load_profile(port.PROFILES_DIRECTORY)
    assert list(made.word_lang_prob_map.items()) == list(theirs.word_lang_prob_map.items())


def test_messages_and_tables():
    ours, theirs = port.utils.ngram.NGram, original.utils.ngram.NGram
    for name in ("LATIN1_EXCLUDED", "N_GRAM", "NORMALIZED_VI_CHARS", "TO_NORMALIZE_VI_CHARS", "CJK_CLASS", "CJK_MAP"):
        assert getattr(ours, name) == getattr(theirs, name), name
    for point in range(0, 0x110000, 7):
        assert ours.normalize(chr(point)) == theirs.normalize(chr(point)), point


def test_every_character():
    """`NGram.normalize` and `str.isupper` in the Rust code. The planes from 4 on are almost empty."""
    points = [*range(0x40000), *range(0x40000, 0x110000, 16)]
    for start in range(0, len(points), 0x400):
        letters = "ab ".join(["", "".join(f"{chr(point) * 2} " for point in points[start : start + 0x400]), ""])
        results = []
        for library in (port, original):
            library.DetectorFactory.seed = 0
            try:
                library.detector_factory.init_factory()
                found = library.detector_factory._factory.create()
                found.n_trial = 1
                found.max_text_length = 10**9
                found.append(letters)
                results.append((outcome(found.get_probabilities), repr(found.langprob), found.text))
            finally:
                library.DetectorFactory.seed = None
        assert results[0] == results[1], hex(points[start])
