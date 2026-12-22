"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import LIB
c = LIB.SpellChecker()
print(sorted(c.candidates("speling")), c.correction("korrectud"), sorted(c.known(["a", "hapy", "The"])))
print(sorted(c.unknown(["hapy", "to"])), len(c.edit_distance_1("ab")), len(c.edit_distance_2("ab")))
print(c.word_frequency["the"], LIB.__version__)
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
    "replaced helper": r"""
import LIB.spellchecker as module
module.ensure_unicode = lambda text, encoding="utf-8": text.replace("q", "k")
c = module.SpellChecker()
print(c.correction("qat"), "qat" in c, sorted(c.known(["qat"])))
""",
    "changed dictionary": r"""
from LIB import SpellChecker
c = SpellChecker(language=None)
c.word_frequency.load_words(["abc", "abd", "abd"])
print(c.correction("abx"))
words = c.word_frequency.dictionary
words["abz"] = 50
print(c.correction("abx"), sorted(c.candidates("abx")))
del words["abz"]
print(c.correction("abx"))
words["abe"] = words.pop("abd")
print(c.correction("abx"), sorted(c.candidates("abx")))
""",
    "replaced method": r"""
from LIB import SpellChecker
SpellChecker.edit_distance_1 = lambda self, word: {"the"}
c = SpellChecker()
print(c.correction("zzxq"), c.candidates("zzxq"))
""",
    "equally common words": r'''
import os, subprocess, sys
code = """
from LIB import SpellChecker
c = SpellChecker(language=None)
c.word_frequency.load_words(["cat", "cot", "cut", "bat", "hat", "mat"])
print([(word, c.correction(word), list(c.candidates(word))) for word in ("cxt", "xat", "catt", "aat", "ct")])
"""
for seed in "0123":
    environment = {**os.environ, "PYTHONHASHSEED": seed}
    print(subprocess.run([sys.executable, "-c", code], env=environment, capture_output=True, text=True).stdout)
''',
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("pyspellchecker"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_pyspellchecker")).split()
    assert upstream == same == "0.9.1"
    assert own == version("oxiport-pyspellchecker")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_pyspellchecker") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_pyspellchecker")).replace("oxiport_pyspellchecker", "spellchecker")
    assert ours == run(code.replace("LIB", "spellchecker"))
