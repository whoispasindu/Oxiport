"""Whole programs: the command, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import LIB
from LIB.badness import badness
print(LIB.fix_text("schÃ¶n &amp; ﬁne \\u201cquotes\\u201d\\r\\n"), LIB.fix_and_explain("voilÃ  le travail"))
print(LIB.fix_encoding("âœ”"), badness("âœ”"), LIB.guess_bytes(b"\\xc0\\x80"), LIB.fix_text("ＬＯＵＤ", explain=False))
for call in [lambda: LIB.fix_text(b"x"), lambda: LIB.fix_text("x", bogus=1)]:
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
    code = "import oxiport_ftfy; print(oxiport_ftfy.__oxiport_version__, oxiport_ftfy.__version__)"
    assert run("-c", code).decode().split() == [version("oxiport-ftfy"), "6.3.1"]


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if order == "other main other" and sys.version_info[:2] == (3, 10):
        pytest.skip("Python 3.10 itself crashes in such a program, also with the original")
    code = WORK.replace("LIB", "oxiport_ftfy") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 4
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("ftfy")
    ours = run("-c", WORK.replace("LIB", "oxiport_ftfy"))
    assert ours == run("-c", WORK.replace("LIB", "ftfy"))


def test_command():
    code = "from oxiport_ftfy.cli import main; main()"
    assert run("-c", code, data="schÃ¶n\n".encode()).split() == ["schön".encode()]
