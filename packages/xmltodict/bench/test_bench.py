"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import io
import subprocess
import sys

import pytest

import oxiport_xmltodict

original = pytest.importorskip("xmltodict")

ITEM = '<item id="{0}"><name>product {0}</name><price cur="EUR">{1}</price><tag>a</tag><tag>b</tag></item>'
XML = "<root>" + "".join(ITEM.format(i, i * 1.5) for i in range(1000)) + "</root>"
TREE = original.parse(XML)
PRETTY = original.unparse(TREE, pretty=True)
NAMESPACES = '<r xmlns="http://a/" xmlns:x="http://b/">' + '<x:i x:k="1"><v>t</v></x:i>' * 1000 + "</r>"


@pytest.fixture(params=[original, oxiport_xmltodict], ids=["original", "port"])
def module(request):
    return request.param


def test_parse_small(benchmark, module):
    benchmark(module.parse, '<a id="1"><b>x</b></a>')


def test_parse(benchmark, module):
    benchmark(module.parse, XML)


def test_parse_pretty(benchmark, module):
    benchmark(module.parse, PRETTY)


def test_parse_file(benchmark, module):
    benchmark(lambda: module.parse(io.BytesIO(XML.encode())))


def test_parse_namespaces(benchmark, module):
    benchmark(module.parse, NAMESPACES, process_namespaces=True)


def test_parse_items(benchmark, module):
    benchmark(module.parse, XML, item_depth=2, item_callback=lambda path, item: True)


def test_parse_postprocessor(benchmark, module):
    benchmark(module.parse, XML, postprocessor=lambda path, key, value: (key, value))


def test_parse_items_from_file(benchmark, module):
    """The original Python code reads files piece by piece."""
    benchmark(lambda: module.parse(io.BytesIO(XML.encode()), item_depth=2, item_callback=lambda path, item: True))


def test_unparse_small(benchmark, module):
    benchmark(module.unparse, {"a": {"@id": "1", "b": "x"}})


def test_unparse(benchmark, module):
    benchmark(module.unparse, TREE)


def test_unparse_pretty(benchmark, module):
    benchmark(module.unparse, TREE, pretty=True)


def test_unparse_preprocessor(benchmark, module):
    """The original Python code does the work here."""
    benchmark(module.unparse, TREE, preprocessor=lambda key, value: (key, value))


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20)
