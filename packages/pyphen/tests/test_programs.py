"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import LIB
for lang in ("en_US", "nl_NL", "hu", "de"):
    d = LIB.Pyphen(lang=lang)
    print([ascii(d.inserted(w)) for w in ("hyphenation", "lettergrepen", "kulissza", "Donaudampfschiff")])
    print(len(d.hd.patterns), LIB.__version__, LIB.VERSION)
print([(int(point), point.data) for point in LIB.Pyphen(lang="hu").positions("kulissza")])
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
    "attributes": r"""
import LIB
hyphenator = LIB.Pyphen(lang="en_US")
print(hyphenator.inserted("hyphenation"), sorted(vars(hyphenator.hd)), LIB.name, LIB.short_name)
hyphenator.hd.patterns.clear()
hyphenator.hd.cache.clear()
print(hyphenator.inserted("hyphenation"))
""",
    "changed patterns": r"""
import LIB
h = LIB.HyphDict(LIB.LANGUAGES["en_US"])
patterns = h.patterns
patterns["hyp"] = (0, (0, 0, 9, 0))
print(patterns is h.patterns, h.positions("hyphenation"), h.positions("abchyp"))
h.patterns = {"ph": (0, (0, 1, 0))}
h.cache.clear()
print(h.positions("hyphenation"))
del h.patterns
try:
    h.positions("other")
except AttributeError as error:
    print(error)
""",
    "copies": r"""
import copy, pickle
import LIB
h = LIB.HyphDict(LIB.LANGUAGES["hu"])
print(copy.copy(h).patterns is h.patterns)
for other in (copy.deepcopy(h), pickle.loads(pickle.dumps(LIB.HyphDict(LIB.LANGUAGES["hu"])))):
    print(other.patterns == h.patterns, sorted(other.__dict__), other.positions("kulissza"))
""",
    "replaced helper": r"""
import LIB
class Two(int):
    data = None
    def __new__(cls, value, data=None, reference=None):
        return int.__new__(cls, 2)
LIB.DataInt = Two
print(LIB.Pyphen(lang="en_US", cache=False).inserted("hyphenation"))
""",
    "replaced method": r"""
import LIB
LIB.HyphDict.positions = lambda self, word: [LIB.DataInt(2)]
print(LIB.Pyphen(lang="en_US").inserted("hyphenation"))
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("pyphen"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_pyphen")).split()
    assert upstream == same == "0.19.0"
    assert own == version("oxiport-pyphen")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_pyphen") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_pyphen")).replace("oxiport_pyphen", "pyphen")
    assert ours == run(code.replace("LIB", "pyphen"))
