"""Whole programs: versions, Ctrl+C, other programs that import `pathspec`, and several interpreters."""

from __future__ import annotations

import importlib.util
import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_pathspec

WORK = """
import oxiport_pathspec as port
spec = port.GitIgnoreSpec.from_lines(["*.py[co]", "build/", "!keep.pyc", "docs/**/*.html"])
files = ["a.pyc", "keep.pyc", "x/build/y", "docs/a/b.html", "a.py"]
print(list(spec.match_files(files)) == ["a.pyc", "x/build/y", "docs/a/b.html"], spec)
print([(each.file, each.include, each.index) for each in spec.check_files(files)])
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
import oxiport_pathspec

sys.modules["pathspec"] = oxiport_pathspec
for found in pkgutil.walk_packages(oxiport_pathspec.__path__, "oxiport_pathspec."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

PROGRAM = """
import pathspec
from pathspec.patterns.gitwildmatch import GitWildMatchPattern

spec = pathspec.PathSpec.from_lines("gitignore", ["*.txt"])
print(isinstance(spec.patterns[0], pathspec.RegexPattern), spec.match_file("a.txt"), GitWildMatchPattern.__module__)
"""


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    assert oxiport_pathspec.__version__ == "1.1.1"
    assert oxiport_pathspec.__oxiport_version__ == version("oxiport-pathspec")
    assert importlib.import_module("oxiport_pathspec._core").__version__ == oxiport_pathspec.__oxiport_version__


def test_other_programs():
    assert run("-c", RECIPE + PROGRAM).split() == [b"True", b"True", b"oxiport_pathspec.patterns.gitwildmatch"]


def test_the_original_is_not_imported():
    code = "import sys, oxiport_pathspec; print([name for name in sys.modules if name.startswith('pathspec')])"
    assert run("-c", code).strip() == b"[]"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    if importlib.util.find_spec("re2"):
        pytest.skip("google-re2 hangs in such a program, also with the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.startswith(b"True")
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_interrupts():
    """Ctrl+C also stops the work when no file fits."""
    code = """
import _thread, threading
import oxiport_pathspec as port
spec = port.GitIgnoreSpec.from_lines(["*.py[co]"] * 50, backend="simple")
files = ["a/b/c/d/e/f"] * 5_000_000
threading.Timer(0.2, _thread.interrupt_main).start()
try:
    list(spec.match_files(files))
except KeyboardInterrupt:
    print("stopped")
"""
    assert run("-c", code).strip() == b"stopped"
