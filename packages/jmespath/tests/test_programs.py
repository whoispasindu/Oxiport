"""Whole programs: the command, versions, Ctrl+C and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

import oxiport_jmespath

WORK = """
import oxiport_jmespath as port
for _ in range(3):
    print(port.search("a[?b > `1`].{c: b, d: sum(e)}", {"a": [{"b": n, "e": [n] * 270} for n in range(40)]}))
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


def run(*arguments: str, data: bytes = b"") -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, input=data, check=False)


def test_version():
    assert oxiport_jmespath.__version__ == "1.1.0"
    assert oxiport_jmespath.__oxiport_version__ == "0.1.0"


def test_command():
    result = run("-m", "oxiport_jmespath.jp", "a[*].b", data=b'{"a": [{"b": 1}]}')
    assert result.stdout.split() == [b"[", b"1", b"]"]


@pytest.mark.parametrize("arguments", [["sum(a)"], ["a(", "--ast"], ["nope(a)"], ["--ast", "a.b"], ["abs(a)"]])
def test_command_like_the_original(original, arguments: list[str]):
    ours = run("-m", "oxiport_jmespath.jp", *arguments, data=b'{"a": [1]}')
    path = Path(__file__).parent / ".." / "python" / "oxiport_jmespath" / "jp.py"
    source = path.read_text(encoding="utf-8").replace("oxiport_jmespath", "jmespath")
    theirs = run("-c", source, *arguments, data=b'{"a": [1]}')
    assert (ours.returncode, ours.stdout) == (theirs.returncode, theirs.stdout)


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    result = run("-c", INTERPRETERS, code, kind, order)
    assert result.returncode == 0, result.stderr
    first, second, third, rest = result.stdout.split(b"=====")
    assert first.count(b"\n") == 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()
