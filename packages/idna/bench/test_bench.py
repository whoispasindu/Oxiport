"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import contextlib
import importlib
import subprocess
import sys

import pytest

import oxiport_idna

original = pytest.importorskip("idna.core") and importlib.import_module("idna")

NAMES = {
    "ascii": "www.example.com",
    "latin": "m\u00fcnchen.example.com",
    "cyrillic": "\u043f\u0440\u0438\u043c\u0435\u0440.\u0438\u0441\u043f\u044b\u0442\u0430\u043d\u0438\u0435",
    "arabic": "\u067e\u0627\u06a9\u0633\u062a\u0627\u0646.\u067e\u0627\u06a9\u0633\u062a\u0627\u0646",
    "long": ".".join(["\u4f8b\u3048\u30c6\u30b9\u30c8" * 4] * 6),
}


@pytest.fixture(params=[original, oxiport_idna], ids=["original", "port"])
def module(request):
    return request.param


def often(work, *arguments):
    """Calls short work many times, because clocks are too coarse for one call."""

    def repeat():
        for _ in range(1000):
            work(*arguments)

    return repeat


@pytest.mark.parametrize("name", NAMES)
def test_encode(benchmark, module, name):
    benchmark(often(module.encode, NAMES[name]))


@pytest.mark.parametrize("name", ["ascii", "latin", "long"])
def test_decode(benchmark, module, name):
    benchmark(often(module.decode, original.encode(NAMES[name])))


def test_encode_uts46(benchmark, module):
    benchmark(often(lambda: module.encode("B\u00fccher.Example", uts46=True)))


@pytest.mark.parametrize(
    "domain", ["WWW.Example.com", "\u041f\u0440\u0438\u043c\u0435\u0440.\u0420\u0424"], ids=["ascii", "cyrillic"]
)
def test_uts46_remap(benchmark, module, domain):
    benchmark(often(module.uts46_remap, domain))


def test_check_label_short(benchmark, module):
    benchmark(often(module.check_label, "abc"))


def test_check_bidi_short(benchmark, module):
    benchmark(often(module.check_bidi, "abc"))


@pytest.mark.parametrize("name", ["a..b", "foo_bar.com", "m\u00fcnchen_.com"], ids=["empty", "ascii", "latin"])
def test_error(benchmark, module, name):
    def work():
        with contextlib.suppress(module.IDNAError):
            module.encode(name)

    benchmark(often(work))


@pytest.mark.parametrize("name", ["idna", "oxiport_idna"], ids=["original", "port"])
def test_import(benchmark, name):
    def work():
        code = f"import {name}; {name}.encode('example.com')"
        subprocess.run([sys.executable, "-c", code], check=True)

    benchmark.pedantic(work, rounds=20, warmup_rounds=1)
