"""Whole programs: the command, cssbeautifier's way of using the package, Ctrl+C and several interpreters."""

from __future__ import annotations

import os
import signal
import subprocess
import sys
from typing import Any

import pytest

import oxiport_jsbeautifier

WORK = """
import oxiport_jsbeautifier as port
for _ in range(3):
    print(port.beautify("if(a){b(`${c}`)}"))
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


def run(*arguments: str, data: bytes = b"") -> subprocess.CompletedProcess[bytes]:
    command = [sys.executable, "-X", "utf8", *arguments]
    return subprocess.run(command, capture_output=True, input=data, check=False)


def command(library: str, *arguments: str, data: bytes = b"") -> tuple[int, bytes, bytes]:
    code = f"import sys, {library} as library; sys.argv[0] = 'js-beautify'; sys.exit(library.main())"
    found = run("-c", code, *arguments, data=data)
    return found.returncode, found.stdout, found.stderr


@pytest.mark.parametrize(
    "arguments",
    [[], ["-s", "2", "-j"], ["--brace-style=expand", "-X"], ["--version"], ["--help"], ["--nope"], ["missing.js"]],
)
@pytest.mark.usefixtures("original")
def test_command_like_the_original(arguments: list[str]):
    data = b"if(a){b}\r\nfunction(){}"
    assert command("oxiport_jsbeautifier", *arguments, data=data) == command("jsbeautifier", *arguments, data=data)


def test_command_on_files(tmp_path: Any):
    path = tmp_path / "a.js"
    path.write_bytes(b"a(  )")
    (tmp_path / ".editorconfig").write_text("root = true\n[*]\ninsert_final_newline = true\n", encoding="utf-8")
    code, out, err = command("oxiport_jsbeautifier", "--editorconfig", "-r", str(path))
    assert (code, path.read_bytes()) == (0, b"a()\n"), (out, err)


def test_in_place_of_the_original():
    code = """
import importlib, pkgutil, sys
import oxiport_jsbeautifier
sys.modules["jsbeautifier"] = oxiport_jsbeautifier
for found in pkgutil.walk_packages(oxiport_jsbeautifier.__path__, "oxiport_jsbeautifier."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
from jsbeautifier.core.tokenizer import Tokenizer
from jsbeautifier.core.output import Output
import jsbeautifier
print(Tokenizer.__module__, jsbeautifier.beautify("a(  )"))
"""
    assert run("-c", code).stdout.split() == [b"oxiport_jsbeautifier.core.tokenizer", b"a()"]


@pytest.mark.skipif(os.name == "nt" and not hasattr(signal, "raise_signal"), reason="no way to send a signal")
def test_ctrl_c():
    code = """
import signal, threading, time
import oxiport_jsbeautifier as port

def stop(*arguments):
    raise KeyboardInterrupt

signal.signal(signal.SIGINT, stop)
source = "a = [b, c];\\n" * 3_000_000
threading.Timer(0.3, signal.raise_signal, [signal.SIGINT]).start()
start = time.monotonic()
try:
    port.beautify(source)
    print("finished")
except KeyboardInterrupt:
    print("stopped")
"""
    assert run("-c", code).stdout.split() == [b"stopped"]


def test_version():
    assert oxiport_jsbeautifier.__version__ == "2.0.3"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    result = run("-c", INTERPRETERS, code, kind, order)
    assert result.returncode == 0, result.stderr
    first, second, third, rest = result.stdout.split(b"=====")
    assert first.count(b"\n") > 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()
