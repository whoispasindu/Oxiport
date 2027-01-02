"""Run identical workloads against both implementations."""

from __future__ import annotations

import itertools

import pytest

import oxiport_parso

FUNCTION = """def format_row(row, width=8):
    label, value = row
    if value is None:
        return label
    return f"{label}: {value:>{width}}"
"""
LARGE = FUNCTION * (40000 // len(FUNCTION))


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("parso")


@pytest.fixture(params=["original", "port"])
def module(request, original):
    return original if request.param == "original" else oxiport_parso


@pytest.mark.parametrize("source", ["x = y + 1\n", FUNCTION * 18, LARGE], ids=["short", "medium", "large"])
def test_parse(benchmark, module, source):
    benchmark(module.parse, source)


def test_parse_broken(benchmark, module):
    benchmark(module.parse, LARGE.replace("value is None:", "value is :"))


def test_grammar_parse(benchmark, module):
    grammar = module.load_grammar()
    benchmark(grammar.parse, LARGE, error_recovery=False)


def test_tokenize(benchmark, module):
    grammar = module.load_grammar()
    benchmark(lambda: list(grammar._tokenize(LARGE)))


def test_split_lines(benchmark, module):
    benchmark(module.split_lines, LARGE, keepends=True)


def test_get_code(benchmark, module):
    benchmark(module.parse(LARGE).get_code)


def test_get_leaf_for_position(benchmark, module):
    benchmark(module.parse(LARGE).get_leaf_for_position, (200, 3))


def test_iter_errors(benchmark, module):
    grammar = module.load_grammar()
    module_node = grammar.parse(LARGE)
    benchmark(lambda: list(grammar.iter_errors(module_node)))


def test_parse_again(benchmark, module):
    grammar = module.load_grammar()
    versions = itertools.cycle([LARGE, LARGE.replace("width=8", "width=9", 1)])
    benchmark(lambda: grammar.parse(next(versions), path="bench.py", diff_cache=True))
