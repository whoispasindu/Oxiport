"""Whole programs: versions, the command, the codec, Ctrl+C and several interpreters."""

from __future__ import annotations

import importlib
import inspect
import pickle
import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_idna

WORK = """
import oxiport_idna as port
import oxiport_idna.codec
print(port.encode("m\\u00fcnchen.example"), port.decode(b"xn--mnchen-3ya.example") == "m\\u00fcnchen.example")
print(port.uts46_remap("\\u041f.EXAMPLE") == "\\u043f.example", "\\u05d0.com".encode("idna2008"))
try:
    port.encode("a_b")
except port.IDNAError as error:
    print(type(error).__name__, error.code, error.position)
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


def run(*arguments: str, given: str | None = None) -> str:
    result = subprocess.run(
        [sys.executable, "-X", "utf8", *arguments],
        capture_output=True,
        check=False,
        input=None if given is None else given.encode(),
        timeout=120,
    )
    assert result.returncode == 0, result.stderr
    return result.stdout.decode().replace("\r\n", "\n")


def test_versions():
    assert oxiport_idna.__version__ == "3.22"
    assert oxiport_idna.__oxiport_version__ == version("oxiport-idna")
    assert importlib.import_module("oxiport_idna._core").__version__ == oxiport_idna.__oxiport_version__


def test_command():
    assert run("-m", "oxiport_idna", "m\u00fcnchen.de") == "xn--mnchen-3ya.de\n"
    assert run("-m", "oxiport_idna", given="xn--mnchen-3ya.de\n") == "m\u00fcnchen.de\n"
    assert run("-m", "oxiport_idna", "--version").startswith("idna 3.22 (Unicode ")


def test_the_original_is_not_imported():
    code = WORK + "import sys; print([name for name in sys.modules if name.partition('.')[0] == 'idna'])"
    assert run("-c", code).splitlines()[-1] == "[]"


def test_nothing_is_loaded_early():
    code = """
import sys, oxiport_idna
print("oxiport_idna.uts46data" in sys.modules, "oxiport_idna.codec" in sys.modules)
oxiport_idna.encode("EXAMPLE.com", uts46=True)
print("oxiport_idna.uts46data" in sys.modules)
oxiport_idna.uts46_remap("\\u00fc")
print("oxiport_idna.uts46data" in sys.modules)
"""
    assert run("-c", code).split() == ["False", "False", "False", "True"]


@pytest.mark.parametrize("name", ["encode", "decode", "alabel", "ulabel", "check_label", "check_bidi", "uts46_remap"])
def test_functions_look_like_the_original(original, name: str):
    mine, theirs = getattr(oxiport_idna, name), getattr(original, name)
    assert type(mine) is type(theirs)
    assert inspect.signature(mine) == inspect.signature(theirs)
    assert mine.__doc__ == theirs.__doc__
    assert (mine.__name__, mine.__qualname__) == (theirs.__name__, theirs.__qualname__)
    assert mine.__module__ == "oxiport_" + theirs.__module__
    assert pickle.loads(pickle.dumps(mine)) is mine


def test_names(original):
    import oxiport_idna.core

    assert oxiport_idna.__all__ == original.__all__
    added = set(dir(oxiport_idna.core)) - set(dir(original.core))
    assert added == {"_fast"}
    assert set(dir(original.core)) <= set(dir(oxiport_idna.core))


def test_interrupt():
    code = """
import _thread, threading, oxiport_idna
timer = threading.Timer(0.2, _thread.interrupt_main)
timer.start()
try:
    while True:
        oxiport_idna.encode("m\\u00fcnchen.example")
except KeyboardInterrupt:
    print("interrupted")
"""
    assert run("-c", code) == "interrupted\n"


def test_small_thread_stack():
    code = """
import threading, oxiport_idna
threading.stack_size(256 * 1024)
def work():
    print(oxiport_idna.encode("m\\u00fcnchen." * 10)[:14].decode())
thread = threading.Thread(target=work)
thread.start()
thread.join()
"""
    assert run("-c", code) == "xn--mnchen-3ya\n"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split("=====")
    assert first.startswith("b'xn--mnchen-3ya.example' True")
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_python_with_another_unicode_version():
    code = """
import unicodedata
unicodedata.unidata_version = "99.0.0"
import oxiport_idna as port
rust = port.core._fast.library
print(rust.check_label("m\\u00fcnchen"), rust.check_label("abc"), rust.check_bidi("\\u05d0", False))
print(port.encode("m\\u00fcnchen.example"), port.uts46_remap("\\u00dc") == "\\u00fc")
"""
    assert run("-c", code) == "None True None\nb'xn--mnchen-3ya.example' True\n"
