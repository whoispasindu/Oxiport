"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_ftfy

original = pytest.importorskip("ftfy")

ENGLISH = "The quick brown fox jumps over the lazy dog, again and again and again.\n" * 100
FRENCH = "Le cœur déçu mais l'âme plutôt naïve, Louÿs rêva de crapaüter en canoë.\n" * 100
JAPANESE = "これは日本語の文章です。東京は大きい都市です。\n" * 100
GARBLED = "schÃ¶n â€” l’humanitÃ© voilÃ  le travail\n" * 100
HTML = "Caf&eacute; &amp; cr&egrave;me &#39;br&ucirc;l&eacute;e&#39;\n" * 100
FULLWIDTH = "ＬＯＵＤ　ＮＯＩＳＥＳ\n" * 100
SURROGATE = "sÃ³ \ud800\n" * 100


@pytest.fixture(params=[original, oxiport_ftfy], ids=["original", "port"])
def module(request):
    return request.param


def test_short(benchmark, module):
    benchmark(module.fix_text, "hello world")


def test_short_garbled(benchmark, module):
    benchmark(module.fix_text, "schÃ¶n")


def test_english(benchmark, module):
    benchmark(module.fix_text, ENGLISH)


def test_french(benchmark, module):
    benchmark(module.fix_text, FRENCH)


def test_japanese(benchmark, module):
    benchmark(module.fix_text, JAPANESE)


def test_garbled(benchmark, module):
    benchmark(module.fix_text, GARBLED)


def test_html(benchmark, module):
    benchmark(module.fix_text, HTML)


def test_fullwidth(benchmark, module):
    benchmark(module.fix_text, FULLWIDTH)


def test_explain(benchmark, module):
    benchmark(module.fix_and_explain, "voilÃ  le travail")


def test_is_bad(benchmark, module):
    benchmark(module.badness.is_bad, FRENCH)


def test_surrogate(benchmark, module):
    """The original Python code handles text with half of a surrogate pair."""
    benchmark(module.fix_text, SURROGATE)


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20)
