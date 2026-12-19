"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_num2words

original = pytest.importorskip("num2words")

MODULES = {"original": original, "port": oxiport_num2words}
CALLS = {
    "1,234,567 in French": {"number": 1234567, "lang": "fr"},
    "1,234,567 in German": {"number": 1234567, "lang": "de"},
    "1,234,567 in English": {"number": 1234567},
    "1,234,567 in Portuguese": {"number": 1234567, "lang": "pt"},
    "1,234,567 in Spanish": {"number": 1234567, "lang": "es"},
    "1,234,567 in Italian": {"number": 1234567, "lang": "it"},
    "1,234,567 in Russian": {"number": 1234567, "lang": "ru"},
    "1,234,567 in Japanese": {"number": 1234567, "lang": "ja"},
    "1,234,567 in Finnish": {"number": 1234567, "lang": "fi"},
    "1,234,567 in Arabic": {"number": 1234567, "lang": "ar"},
    "1,234,567 in Polish": {"number": 1234567, "lang": "pl"},
    "1,234,567 in Turkish": {"number": 1234567, "lang": "tr"},
    "7 in English": {"number": 7},
    "3.14 in English": {"number": 3.14},
    "3.14 in Hungarian": {"number": 3.14, "lang": "hu"},
    "3.14 in Japanese": {"number": 3.14, "lang": "ja"},
    "ordinal 1,234,567 in English": {"number": 1234567, "to": "ordinal"},
    "year 1987 in English": {"number": 1987, "to": "year"},
    "currency 1,234.56 in English": {"number": 1234.56, "to": "currency"},
    "10**45 in English": {"number": 10**45},
}


@pytest.fixture(params=MODULES)
def library(request):
    return MODULES[request.param]


@pytest.mark.parametrize("name", CALLS)
def test_call(benchmark, library, name):
    benchmark.group = name
    library.num2words(**CALLS[name])
    benchmark.pedantic(library.num2words, kwargs=CALLS[name], rounds=200, iterations=50, warmup_rounds=5)


@pytest.mark.parametrize("code", ["pass", "from {} import num2words; num2words(42)"], ids=["python", "first-call"])
def test_process(benchmark, library, code):
    benchmark.group = "start Python" if code == "pass" else "start Python, import and convert one number"
    command = [sys.executable, "-c", code.format(library.__name__)]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=15, warmup_rounds=1)
