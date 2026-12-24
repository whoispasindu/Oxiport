"""Whole programs: versions, other programs that import `pycparser`, and several interpreters."""

from __future__ import annotations

import importlib
import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_pycparser

WORK = """
import oxiport_pycparser as port
from oxiport_pycparser import c_generator
text = "typedef struct S { int a : 2; } T; T *f(int b, ...) { return b ? &c[1] : (T *) 0; }"
tree = port.CParser().parse(text, "a.c")
print(c_generator.CGenerator().visit(tree))
tree.show(attrnames=True, showcoord=True)
"""

INTERPRETERS = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

def create(kind):
    if kind == "isolated":
        return interpreters.create()
    try:
        return interpreters.create("legacy")
    except TypeError:
        return interpreters.create(isolated=False)

code, kind, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(kind), code)
    print("=====", flush=True)
"""

RECIPE = """
import importlib, pkgutil, sys
import oxiport_pycparser

sys.modules["pycparser"] = oxiport_pycparser
for found in pkgutil.walk_packages(oxiport_pycparser.__path__, "oxiport_pycparser."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

PROGRAM = """
import pycparser
from pycparser import c_generator
from pycparser.c_ast import FileAST

tree = pycparser.CParser().parse("int a;")
print(isinstance(tree, FileAST), len(c_generator.CGenerator().visit(tree)), FileAST.__module__)
"""


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    assert oxiport_pycparser.__version__ == "3.12"
    assert oxiport_pycparser.__oxiport_version__ == version("oxiport-pycparser")
    assert importlib.import_module("oxiport_pycparser._core").__version__ == oxiport_pycparser.__oxiport_version__


def test_other_programs():
    assert run("-c", RECIPE + PROGRAM).split() == [b"True", b"7", b"oxiport_pycparser.c_ast"]


def test_the_original_is_not_imported():
    code = "import sys, oxiport_pycparser; print([name for name in sys.modules if name.startswith('pycparser')])"
    assert run("-c", code).strip() == b"[]"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.lstrip().startswith(b"typedef")
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()
