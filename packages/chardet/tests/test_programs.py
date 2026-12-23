"""Whole programs: the command, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import LIB
print(LIB.detect("Съешь же ещё этих мягких булок".encode("cp1251")), LIB.detect_all("Größe".encode("latin-1")))
detector = LIB.UniversalDetector()
detector.feed("日本語の文章です。".encode("shift_jis"))
print(detector.close(), LIB.detect(b"plain"), LIB.detect(b"caf\\xe9 au lait", exclude_encodings=["cp1252"]))
for call in [lambda: LIB.detect("x"), lambda: LIB.detect(b"x", include_encodings=["bogus"])]:
    try:
        call()
    except Exception as error:
        print(type(error).__name__, error)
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


def run(*arguments: str, data: bytes = b"") -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, input=data)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_version():
    code = "import oxiport_chardet; print(oxiport_chardet.__oxiport_version__, oxiport_chardet.__version__)"
    assert run("-c", code).decode().split() == [version("oxiport-chardet"), "7.7.0"]


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if order == "other main other" and sys.version_info[:2] == (3, 10):
        pytest.skip("Python 3.10 itself crashes in such a program, also with the original")
    code = WORK.replace("LIB", "oxiport_chardet") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("chardet")
    ours = run("-c", WORK.replace("LIB", "oxiport_chardet"))
    assert ours == run("-c", WORK.replace("LIB", "chardet"))


def test_command():
    code = "from oxiport_chardet.cli import main; main()"
    found = run("-c", code, data="Съешь же ещё этих мягких булок".encode("cp1251"))
    assert found.decode().startswith("stdin: Windows-1251 with confidence")
