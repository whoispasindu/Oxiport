"""Benchmarks of the port against the original on the same pages."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

import oxiport_trafilatura

original = pytest.importorskip("trafilatura")

RESOURCES = Path(__file__).parents[1] / "tests" / "upstream" / "resources"
NAMES = ["apache", "exotic_tags", "http_sample", "mozilla.org.firefox.developer", "scam", "utf8"]
PAGES = [(RESOURCES / f"{name}.html").read_text(encoding="utf-8") for name in NAMES]
SENTENCE = (
    "This is sentence {} of a long page, <b>with</b> some <a href='/{}'>links</a>, commas and <i>other</i> marks. "
)
PARAGRAPHS = "".join(f"<p>{''.join(SENTENCE.format(i, i) for i in range(n, n + 5))}</p>" for n in range(0, 5000, 5))
LONG_PAGE = f"<html><head><title>A long page</title></head><body><article>{PARAGRAPHS}</article></body></html>"
OPTIONS = {
    "text": {},
    "fast": {"fast": True},
    "precision": {"favor_precision": True},
    "recall": {"favor_recall": True},
    "links_and_images": {"include_links": True, "include_images": True},
    "markdown": {"output_format": "markdown"},
    "json": {"output_format": "json"},
    "xml": {"output_format": "xml"},
    "tei": {"output_format": "xmltei"},
    "metadata": {"with_metadata": True},
    "deduplicate": {"deduplicate": True},
}
PAGE = f"<html><body><article><p>{'Some text, with a comma. ' * 20}</p></article></body></html>"
RUN = f"import {{0}}; {{0}}.extract({PAGE!r})"


@pytest.fixture(params=[original, oxiport_trafilatura], ids=["original", "port"])
def module(request):
    return request.param


def call_each(function, pages, options):
    for page in pages:
        function(page, **options)


@pytest.mark.parametrize("name", OPTIONS)
def test_extract(benchmark, module, name):
    benchmark(call_each, module.extract, PAGES, OPTIONS[name])


def test_long_page(benchmark, module):
    benchmark(module.extract, LONG_PAGE)


def test_bare_extraction(benchmark, module):
    benchmark(call_each, module.bare_extraction, PAGES, {})


def test_html2txt(benchmark, module):
    benchmark(call_each, module.html2txt, PAGES, {})


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)


def test_program(benchmark, module):
    command = [sys.executable, "-c", RUN.format(module.__name__)]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)
