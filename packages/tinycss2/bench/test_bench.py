"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import importlib
import subprocess
import sys

import pytest

import oxiport_tinycss2

original = pytest.importorskip("tinycss2")

RULES = """.card > .title:hover, #main { color: rgb(1, 2, 3); margin: 0 auto 1.5em; background: url(x.png) no-repeat }
/* small screens */
@media (max-width: 40rem) { .card { width: calc(100% - 2px); font: 700 14px/1.5 "Open Sans", sans-serif } }
"""
SHEET = RULES * 150
STYLE = "color: red; margin: 0 auto; width: 50%"
COLOR = "rgb(10, 20, 30)"


@pytest.fixture(params=[original, oxiport_tinycss2], ids=["original", "port"])
def module(request):
    return request.param


def often(work, *arguments):
    """Calls short work many times, because clocks are too coarse for one call."""

    def repeat():
        for _ in range(1000):
            work(*arguments)

    return repeat


def test_stylesheet(benchmark, module):
    benchmark(module.parse_stylesheet, SHEET)


def test_contents(benchmark, module):
    rules = [rule for rule in module.parse_stylesheet(SHEET, True, True) if rule.type == "qualified-rule"]
    benchmark(lambda: [module.parse_blocks_contents(rule.content, True, True) for rule in rules])


def test_serialize(benchmark, module):
    benchmark(module.serialize, module.parse_stylesheet(SHEET))


def test_style_attribute(benchmark, module):
    benchmark(often(module.parse_blocks_contents, STYLE))


def test_one_value(benchmark, module):
    benchmark(often(module.parse_one_component_value, "red"))


def test_serialize_value(benchmark, module):
    benchmark(often(module.serialize, module.parse_component_value_list("1px solid red")))


def test_identifier(benchmark, module):
    benchmark(often(module.serialize_identifier, "main-title"))


def test_color(benchmark, module):
    colors = importlib.import_module(f"{module.__name__}.color3")
    benchmark(often(colors.parse_color, COLOR))


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.parse_stylesheet('a {{ b: c }}')"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
