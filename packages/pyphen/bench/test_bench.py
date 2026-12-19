"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_pyphen

original = pytest.importorskip("pyphen")

MODULES = {"original": original, "port": oxiport_pyphen}
WORDS = {
    "en_US": """
        the quick development of a reliable hyphenation library requires careful measurement because every paragraph
        contains many ordinary words and several unusually complicated ones such as internationalization responsibility
        electromagnetic characteristically and unquestionably readers rarely notice good typography but narrow columns
        without hyphens leave distracting gaps between words publishers therefore prepare dictionaries with thousands
        of patterns describing where different languages allow a break computers apply those patterns whenever they
        arrange text into lines newspapers magazines invoices reports presentations
    """,
    "de_DE": """
        die zuverlässige silbentrennung verbessert das schriftbild deutscher texte besonders in schmalen spalten weil
        zusammengesetzte wörter wie geschwindigkeitsbegrenzung donaudampfschifffahrtsgesellschaft versicherungsvertrag
        krankenhausverwaltung und wissenschaftlerinnen sonst große lücken hinterlassen jede zeitung benötigt deshalb
        ein wörterbuch mit vielen tausend mustern für mögliche trennstellen programme wenden diese muster beim
        umbrechen eines absatzes an damit rechnungen berichte zeitschriften und präsentationen ordentlich aussehen
    """,
}


@pytest.fixture(params=MODULES)
def library(request):
    return MODULES[request.param]


@pytest.mark.parametrize("lang", ["de_DE", "hu_HU", "en_US", "fr"])
def test_load(benchmark, library, lang):
    benchmark.group = f"load {lang}"
    benchmark.pedantic(library.HyphDict, args=(library.LANGUAGES[lang],), rounds=20, warmup_rounds=2)


@pytest.mark.parametrize("lang", WORDS)
def test_new_words(benchmark, library, lang):
    benchmark.group = f"new words {lang}"
    hyphenator = library.Pyphen(lang=lang)
    words = sorted(set(WORDS[lang].split()))
    benchmark.extra_info["words"] = len(words)

    def insert_all():
        for word in words:
            hyphenator.inserted(word)

    benchmark.pedantic(insert_all, setup=hyphenator.hd.cache.clear, rounds=1000, warmup_rounds=20)


@pytest.mark.parametrize("method", ["inserted", "wrap"])
def test_repeated_words(benchmark, library, method):
    benchmark.group = f"repeated words {method}"
    hyphenator = library.Pyphen(lang="en_US")
    call = getattr(hyphenator, method)
    arguments = [(word, 8)[: 1 + (method == "wrap")] for word in sorted(set(WORDS["en_US"].split()))]
    benchmark.extra_info["words"] = len(arguments)

    def call_all():
        for args in arguments:
            call(*args)

    benchmark.pedantic(call_all, rounds=500, iterations=5, warmup_rounds=20)


@pytest.mark.parametrize("lang", ["", "en_US", "de_DE"])
def test_process(benchmark, library, lang):
    benchmark.group = f"start Python {lang}".strip()
    code = f"import {library.__name__} as p; p.Pyphen(lang={lang!r}).inserted('hyphenation')" if lang else "pass"
    command = [sys.executable, "-c", code]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=15, warmup_rounds=1)
