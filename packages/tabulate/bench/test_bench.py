"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_tabulate

original = pytest.importorskip("tabulate")

HEADERS = ["id", "name", "price", "change"]
ROWS = [[i, f"product {i}", i * 1.37, None if i % 9 == 0 else -i / 7] for i in range(1000)]
RECORDS = [dict(zip(HEADERS, row)) for row in ROWS]
TEXTS = [[i, "The quick brown fox jumps over the lazy dog and runs away from it."] for i in range(200)]
COLORS = [[i, f"\x1b[32mproduct {i}\x1b[0m", i * 1.37] for i in range(1000)]


@pytest.fixture(params=[original, oxiport_tabulate], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("count", [3, 100, 1000])
def test_simple(benchmark, module, count):
    benchmark(module.tabulate, ROWS[:count], HEADERS)


@pytest.mark.parametrize("name", ["grid", "github", "html", "latex", "pretty"])
def test_format(benchmark, module, name):
    benchmark(module.tabulate, ROWS, HEADERS, tablefmt=name)


def test_dictionaries(benchmark, module):
    benchmark(module.tabulate, RECORDS, "keys")


def test_wrap(benchmark, module):
    benchmark(module.tabulate, TEXTS, ["id", "text"], maxcolwidths=20)


def test_colors(benchmark, module):
    benchmark(module.tabulate, COLORS, HEADERS[:3])


def test_generator(benchmark, module):
    """Python reads the rows here, and Rust draws them."""
    benchmark(lambda: module.tabulate((row for row in ROWS), HEADERS))


def test_fallback(benchmark, module):
    """Formats written as Python functions go to the original code."""

    def draw(cells, widths, aligns):
        return " ".join(cells)

    style = module.TableFormat(None, None, None, None, draw, draw, 0, None)
    benchmark(module.tabulate, ROWS[:100], HEADERS, tablefmt=style)


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, (command,), {"check": True}, rounds=10)
