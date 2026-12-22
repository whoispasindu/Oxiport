"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import collections
import LIB
value = LIB.loads("{a: 1, 'b\u00e9': [1.5, -Infinity, 0x10, null, true], /* c */ c: 'x\\ty',}")
print(ascii(value), ascii(LIB.dumps(value)), ascii(LIB.dumps(value, indent=2, quote_keys=True)))
print(LIB.dumps(collections.OrderedDict(b=collections.defaultdict(int, a=1))), LIB.parse("[1"), LIB.VERSION)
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
        return interpreters.create(isolated=False) if sys.version_info >= (3, 10) else interpreters.create()

code, kind, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(kind), code)
    print("=====", flush=True)
"""

CHANGES = {
    "replaced parser": r"""
import LIB
from LIB import lib
class Parser(lib.Parser):
    def parse(self, **options):
        print("parse")
        return super().parse(**options)
old, lib.Parser = lib.Parser, Parser
print(LIB.loads("[1, {a: 2}]"))
lib.Parser = old
print(LIB.loads("[1]"))
""",
    "replaced functions": r"""
import LIB
from LIB import lib
lib.float = lambda text: "f" + text
print(LIB.loads("[1.5, 2]"))
lib.int = lambda text, base=10: "i"
print(LIB.loads("[1.5, 2, 0x10]"))
del lib.float, lib.int
print(LIB.loads("[1.5, 2]"))
lib.sorted = lambda items, **options: reversed(sorted(items, **options))
print(LIB.dumps({"a": 1, "b": 2}, sort_keys=True))
""",
    "options that change": r"""
import LIB
class Option:
    count = 0
    def __bool__(self):
        Option.count += 1
        return Option.count % 2 == 1
print(LIB.dumps({"a": [1, 2], "b": {"c": 3}}, indent=1, trailing_commas=Option()), Option.count)
print(LIB.dumps({"a": 1, "b": 2}, quote_keys=Option()), Option.count)
print(LIB.loads("[1, 'a']", strict=Option()), Option.count)
""",
    "replaced method": r"""
import LIB
LIB.JSON5Encoder.is_identifier = lambda self, key: False
print(LIB.dumps({"a": 1}))
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("json5"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_json5")).split()
    assert upstream == same == "0.17.3"
    assert own == version("oxiport-json5")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_json5") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_json5")).replace("oxiport_json5", "json5")
    assert ours == run(code.replace("LIB", "json5"))
