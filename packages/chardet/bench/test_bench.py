"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_chardet

original = pytest.importorskip("chardet")

ENGLISH = b"The quick brown fox jumps over the lazy dog, again and again.\n" * 150
FRENCH = "Le cœur déçu mais l'âme plutôt naïve, Louÿs rêva de crapaüter en canoë.\n" * 10
RUSSIAN = "Съешь же ещё этих мягких французских булок, да выпей чаю.\n" * 10
JAPANESE = "これは日本語の文章です。東京は大きい都市で、カタカナもあります。\n" * 10
HTML = '<!DOCTYPE html><html><head><meta charset="utf-8"></head>' + "<p>Größe und Übung</p>\n" * 500


@pytest.fixture(params=[original, oxiport_chardet], ids=["original", "port"])
def module(request):
    module = request.param
    module.detect(FRENCH.encode("cp1252"))
    return module


def test_short(benchmark, module):
    benchmark(module.detect, b"hello world")


def test_english(benchmark, module):
    benchmark(module.detect, ENGLISH)


def test_utf8(benchmark, module):
    benchmark(module.detect, RUSSIAN.encode())


def test_utf8_long(benchmark, module):
    benchmark(module.detect, RUSSIAN.encode() * 180)


def test_french(benchmark, module):
    benchmark(module.detect, FRENCH.encode("cp1252"))


def test_russian(benchmark, module):
    benchmark(module.detect, RUSSIAN.encode("cp1251"))


def test_russian_long(benchmark, module):
    benchmark(module.detect, RUSSIAN.encode("cp1251") * 350)


def test_japanese(benchmark, module):
    benchmark(module.detect, JAPANESE.encode("shift_jis"))


def test_all(benchmark, module):
    benchmark(module.detect_all, RUSSIAN.encode("cp1251"))


def test_html(benchmark, module):
    benchmark(module.detect, HTML.encode())


def test_png(benchmark, module):
    benchmark(module.detect, b"\x89PNG\r\n\x1a\n" + bytes(1000))


def start(benchmark, code: str):
    benchmark.pedantic(subprocess.run, args=([sys.executable, "-c", code],), kwargs={"check": True}, rounds=20)


def test_import(benchmark, module):
    start(benchmark, f"import {module.__name__}")


def test_first(benchmark, module):
    """The original reads its models when it first needs them."""
    start(benchmark, f"import {module.__name__} as chardet; chardet.detect(b'caf\\xe9 au lait')")
