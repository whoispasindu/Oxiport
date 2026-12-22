"""Whole programs: the command, several interpreters, and changes to the library."""

from __future__ import annotations

import marshal
import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import LIB
print(LIB.parse("<a k='1'><b>x</b><b/><!--c--></a>", process_comments=True, force_list=("b",)))
print(LIB.parse("<n:a xmlns:n='u'>t</n:a>", process_namespaces=True, namespaces={"u": "v"}))
print(LIB.parse("<a><b>1</b></a>", item_depth=2, item_callback=lambda path, item: print(path, item) or True))
print(LIB.unparse({"a": {"@k": 1, "b": [None, "<", 2.5]}}, pretty=True))
for call in [lambda: LIB.parse("<a>"), lambda: LIB.unparse({"a b": 1}), lambda: LIB.parse("<a/>", x=1)]:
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
    code = "import oxiport_xmltodict; print(oxiport_xmltodict.__oxiport_version__)"
    assert run("-c", code).decode().strip() == version("oxiport-xmltodict")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_xmltodict") + "__import__('sys').stdout.flush()"
    if kind == "isolated" and sys.version_info < (3, 13):
        pytest.skip("Python's own XML parser does not support this here")
    if kind == "isolated" and order == "other main other" and sys.version_info < (3, 14):
        pytest.skip("Python 3.13 itself crashes at the end of such a program if it imports datetime")
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 10
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("xmltodict")
    ours = run("-c", WORK.replace("LIB", "oxiport_xmltodict"))
    assert ours == run("-c", WORK.replace("LIB", "xmltodict"))


def test_command():
    document = b'<a><b i="1">x</b><b>y</b></a>'
    whole = run("-m", "oxiport_xmltodict", "0", data=document)
    assert marshal.loads(whole) == ([], {"a": {"b": [{"@i": "1", "#text": "x"}, "y"]}})
    items = run("-m", "oxiport_xmltodict", "2", data=document)
    assert marshal.loads(items) == ([("a", None), ("b", {"i": "1"})], {"@i": "1", "#text": "x"})
