"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import importlib
import subprocess
import sys
from pathlib import Path

import pytest

import oxiport_pycparser

pytest.importorskip("pycparser.c_parser")
original = importlib.import_module("pycparser")

FILES = Path(__file__).parent.parent / "tests" / "upstream" / "tests" / "c_files"
HEADERS = (FILES / "cppd_with_stdio_h.c").read_text(encoding="utf-8")
PROGRAM = (FILES / "memmgr_with_h.c").read_text(encoding="utf-8")
FFI = """
typedef unsigned long size_t;
typedef struct { unsigned char *data; size_t length; } buffer_t;
int buffer_new(buffer_t *buffer, size_t length);
void buffer_free(buffer_t *);
"""
TABLE = "int table[] = { " + ", ".join(str(value) for value in range(5000)) + " };"


@pytest.fixture(params=[original, oxiport_pycparser], ids=["original", "port"])
def module(request):
    return request.param


def often(work, *arguments):
    """Calls short work many times, because clocks are too coarse for one call."""

    def repeat():
        for _ in range(1000):
            work(*arguments)

    return repeat


def writer(module):
    return importlib.import_module(f"{module.__name__}.c_generator").CGenerator().visit


def test_headers(benchmark, module):
    benchmark(lambda: module.CParser().parse(HEADERS, "stdio.c"))


def test_program(benchmark, module):
    benchmark(lambda: module.CParser().parse(PROGRAM, "memmgr.c"))


def test_table(benchmark, module):
    benchmark(lambda: module.CParser().parse(TABLE))


def test_ffi(benchmark, module):
    benchmark(often(lambda: module.CParser().parse(FFI)))


def test_one_declaration(benchmark, module):
    benchmark(often(module.CParser().parse, "int a;"))


def test_error(benchmark, module):
    def work():
        with pytest.raises(module.c_parser.ParseError):
            module.CParser().parse(PROGRAM + "}")

    benchmark(work)


def test_write_program(benchmark, module):
    benchmark(writer(module), module.CParser().parse(PROGRAM))


def test_write_headers(benchmark, module):
    benchmark(writer(module), module.CParser().parse(HEADERS))


def test_write_one_declaration(benchmark, module):
    benchmark(often(writer(module), module.CParser().parse("int a;")))


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.CParser().parse('int a;')"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
