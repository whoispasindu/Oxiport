"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_linkify_it

original = pytest.importorskip("linkify_it.main")

WORD = "nolink"
SENTENCE = "Hello there, this is a short sentence."
LINK = "http://example.com/some/path?q=1"
MIXED = "see http://a.com/x and b@c.de, //d.org www.e.net"
PAGE = (
    "# Notes\n\nRead the [docs](https://example.org/a/b?c=d#e) or write to team@example.com.\n"
    "Version 1.2.3 is out, e.g. from www.example.net. The rest of this page is text without any link.\n"
) * 40
PROSE = "A paragraph of plain words, with commas. And full stops; nothing that is a link here at all.\n" * 60
MANY = "http://example.com/a,b(c) foo@bar.com example.org " * 100


@pytest.fixture(params=["original", "port"])
def module(request):
    if request.param == "port":
        return oxiport_linkify_it
    import linkify_it

    return linkify_it


@pytest.fixture
def linkify(module):
    return module.LinkifyIt()


def often(work, *arguments):
    """Calls short work many times, because clocks are too coarse for one call."""

    def repeat():
        for _ in range(1000):
            work(*arguments)

    return repeat


def test_pretest_word(benchmark, linkify):
    benchmark(often(linkify.pretest, WORD))


def test_pretest_sentence(benchmark, linkify):
    benchmark(often(linkify.pretest, SENTENCE))


def test_test_sentence(benchmark, linkify):
    benchmark(often(linkify.test, SENTENCE))


def test_test_link(benchmark, linkify):
    benchmark(often(linkify.test, LINK))


def test_match_link(benchmark, linkify):
    benchmark(often(linkify.match, LINK))


def test_match_mixed(benchmark, linkify):
    benchmark(often(linkify.match, MIXED))


def test_match_at_start(benchmark, linkify):
    benchmark(often(linkify.match_at_start, LINK))


def test_match_at_start_nothing(benchmark, linkify):
    benchmark(often(linkify.match_at_start, SENTENCE))


def test_match_page(benchmark, linkify):
    benchmark(linkify.match, PAGE)


def test_match_prose(benchmark, linkify):
    benchmark(linkify.match, PROSE)


def test_match_many_links(benchmark, linkify):
    benchmark(linkify.match, MANY)


def test_create(benchmark, module):
    benchmark(often(module.LinkifyIt))


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.LinkifyIt().match('a.com')"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
