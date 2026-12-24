"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_langdetect

original = pytest.importorskip("langdetect")

TEXTS = {
    "short": "War doesn't show who's right, just who's left.",
    "medium": "Alle Menschen sind frei und gleich an Würde und Rechten geboren. " * 8,
    "long": "Все люди рождаются свободными и равными в своем достоинстве и правах. " * 150,
    "arabic": "يولد جميع الناس أحرارًا متساوين في الكرامة والحقوق.",
    "japanese": "すべての人間は、生まれながらにして自由であり、かつ、尊厳と権利とについて平等である。",
    "vietnamese": "Tất cả mọi người sinh ra đều được tự do và bình đẳng về nhân phẩm và quyền.",
    "uncertain": "a b c",
}


@pytest.fixture(params=[original, oxiport_langdetect], ids=["original", "port"])
def module(request):
    request.param.DetectorFactory.seed = 0
    request.param.detector_factory.init_factory()
    yield request.param
    request.param.DetectorFactory.seed = None


def load(module) -> None:
    module.DetectorFactory().load_profile(module.PROFILES_DIRECTORY)


def append_and_detect(module, text: str) -> str:
    detector = module.detector_factory._factory.create()
    detector.append(text)
    return detector.detect()


def test_load_profiles(benchmark, module):
    benchmark(load, module)


@pytest.mark.parametrize("name", TEXTS)
def test_detect(benchmark, module, name):
    benchmark(module.detect, TEXTS[name])


@pytest.mark.parametrize("name", ["short", "medium"])
def test_detect_langs(benchmark, module, name):
    benchmark(module.detect_langs, TEXTS[name])


def test_detector(benchmark, module):
    benchmark(append_and_detect, module, TEXTS["short"])


def test_probabilities_again(benchmark, module):
    detector = module.detector_factory._factory.create()
    detector.append(TEXTS["short"])
    detector.detect()
    benchmark(detector.get_probabilities)


def test_first_call(benchmark, module):
    code = f"import {module.__name__} as library; library.detect('hello there')"
    command = [sys.executable, "-c", code]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=10, warmup_rounds=2)
