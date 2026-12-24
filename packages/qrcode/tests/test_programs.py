"""Whole programs: the command, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import hashlib
import LIB

def show(value):
    print(hashlib.sha256(repr(value).encode()).hexdigest())

for text in ["HELLO", "0123456789" * 9, "caf\\u00e9 " * 40]:
    qr = LIB.QRCode()
    qr.add_data(text)
    show(qr.get_matrix())
    show(qr.get_ascii())
print(qr.version, qr.modules_count)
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
    code = "import oxiport_qrcode; print(oxiport_qrcode.__oxiport_version__)"
    assert run("-c", code).decode().strip() == version("oxiport-qrcode")
    assert run("-m", "oxiport_qrcode", "--version").decode().strip() == "8.3.1"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_qrcode") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") == 7
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_only_the_first_interpreter_gets_the_rust_code():
    code = "from oxiport_qrcode import _fast; print(_fast.IS_HOME, flush=True)"
    printed = run("-c", INTERPRETERS, code, "shared", "main other main").decode().split()
    assert [word for word in printed if word != "====="] == ["True", "False", "True"]


def test_same_output_as_the_original():
    pytest.importorskip("qrcode")
    assert run("-c", WORK.replace("LIB", "oxiport_qrcode")) == run("-c", WORK.replace("LIB", "qrcode"))


@pytest.mark.parametrize(
    "arguments",
    [
        ["some text", "--ascii"],
        ["some text", "--factory", "svg"],
        ["some text", "--factory", "svg-path", "--factory-drawer", "gapped-circle"],
        ["some text", "--factory", "pil", "--error-correction", "H"],
        ["--factory", "png", "--optimize", "0"],
    ],
)
def test_command(arguments: list[str]):
    pytest.importorskip("qrcode")
    ours = run("-m", "oxiport_qrcode", *arguments, data=b"from a pipe")
    assert ours == run("-m", "qrcode", *arguments, data=b"from a pipe")
