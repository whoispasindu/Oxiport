"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_sqlparse

original = pytest.importorskip("sqlparse")

QUERY = (
    "select a.id, b.name as n, count(*) from users a left join orders b on a.id = b.user_id "
    "where a.x > 10 and b.y in (1, 2, 3) group by a.id, b.name order by n desc;\n"
)
SCRIPT = QUERY * 100
INSERT = "insert into t (a, b, c) values " + ", ".join(f"({i}, 'name {i}', null)" for i in range(500)) + ";"
STYLE = {"reindent": True, "keyword_case": "upper"}


@pytest.fixture(params=[original, oxiport_sqlparse], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("text", [QUERY, SCRIPT], ids=["query", "script"])
def test_split(benchmark, module, text):
    benchmark(module.split, text)


@pytest.mark.parametrize("text", [QUERY, SCRIPT, INSERT], ids=["query", "script", "insert"])
def test_format(benchmark, module, text):
    benchmark(module.format, text, **STYLE)


@pytest.mark.parametrize("text", [QUERY, SCRIPT], ids=["query", "script"])
def test_format_keywords(benchmark, module, text):
    benchmark(module.format, text, keyword_case="upper")


@pytest.mark.parametrize("text", [QUERY, SCRIPT], ids=["query", "script"])
def test_parse(benchmark, module, text):
    benchmark(module.parse, text)


def test_tokenize(benchmark, module):
    benchmark(lambda: list(module.lexer.tokenize(SCRIPT)))


def test_format_fallback(benchmark, module):
    """Non-ASCII names with `identifier_case` go to the original code."""
    benchmark(module.format, "select größe from t;", identifier_case="upper")


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, (command,), {"check": True}, rounds=10)
