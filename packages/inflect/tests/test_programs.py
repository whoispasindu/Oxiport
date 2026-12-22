"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import LIB
e = LIB.engine()
print(e.plural("child"), e.singular_noun("geese"), e.a("hour"), e.number_to_words(12345), e.ordinal(3))
print(e.compare("index", "indices"), e.present_participle("runs"), e.join(["a", "b", "c"]), e.no("cat", 0))
e.defnoun("foo", "fooz")
print(e.plural("foo"), e.plural_verb("is"), e.plural_adj("my"), e.number_to_words("1.5", wantlist=True))
"""

INTERPRETERS = """
import os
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
kept = []
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        kept.append(create(kind))
        interpreters.run_string(kept[-1], code)
    print("=====", flush=True)
os._exit(0)
"""

CHANGES = {
    "number attributes": r"""
import LIB
e = LIB.engine()
for number in ("0", "1", "01", "12", "123", "1234", "12.5", ".5", "-3", "1st", "0.12", "100000000", "1,234", "x"):
    for group in (0, 1, 2, 3):
        e.mill_count = 77
        try:
            print(e.number_to_words(number, group=group), e.mill_count, e._number_args)
        except Exception as error:
            print(type(error).__name__)
print(e.number_to_words(12, andword="&", zero="z"), e._number_args, e.hundfn(1, 2, 3, 0))
print(e.number_to_words(5000, threshold=10, one="o"), e._number_args)
print(e.number_to_currency(1234.5), e.mill_count, e._number_args)
""",
    "replaced methods": r"""
import LIB
engine = LIB.engine
e = engine()
old = engine.plural_noun
print(e.compare("cat", "cats"))
engine.plural_noun = lambda self, text, count=None: "x"
print(e.compare("cat", "cats"), e.compare("cat", "x"))
engine.plural_noun = old
engine.number_to_words = lambda self, *args, **kwargs: "n"
engine.plural_verb = lambda self, text, count=None: "runs"
print(e.compare("cat", "cats"), e.number_to_currency(12), e.present_participle("is"))
""",
    "replaced helpers": r"""
import LIB
engine = LIB.engine
e = engine()
print(e.plural("cat"), e.a("cat"))
engine.postprocess = lambda self, original, inflected: "post"
engine._indef_article = lambda self, word, count: "the " + word
print(e.plural("cat"), e.singular_noun("cats"), e.a("cat"), e.inflect("a('cat')"))
""",
    "abstract subclass": r"""
import abc
import LIB
class Mine(LIB.engine, abc.ABC):
    pass
print(Mine().plural("cat"))
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("inflect"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_inflect")).split()
    assert upstream == same == "7.6.0"
    assert own == version("oxiport-inflect")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize(
    "kind",
    [
        "shared",
        pytest.param(
            "isolated",
            marks=pytest.mark.skipif(
                sys.version_info[:2] == (3, 12),
                reason="Python 3.12's own `decimal` does not support isolated interpreters",
            ),
        ),
    ],
)
def test_subinterpreters(kind: str, order: str):
    """The interpreters stay until the end, because Python's own `decimal` crashed after one ended before 3.13."""
    code = WORK.replace("LIB", "oxiport_inflect") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_inflect")).replace("oxiport_inflect", "inflect")
    assert ours == run(code.replace("LIB", "inflect"))
