"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
from decimal import Decimal
from LIB import CONVERTER_CLASSES, num2words
for lang in ("ar", "en", "fr", "hu", "ja", "ko", "pt", "ro", "ru", "tg", "tr", "uk"):
    for number in (0, 21, 1234, 3.5, Decimal("12.25")):
        for to in ("cardinal", "ordinal"):
            try:
                print(ascii(num2words(number, lang=lang, to=to)))
            except Exception as error:
                print(type(error).__name__)
print(ascii([converter.to_cardinal(345) for converter in CONVERTER_CLASSES.values()]))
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
    "changed words of a module": r"""
from LIB import lang_PL, lang_RU, num2words
print(ascii([num2words(5000, lang="ru"), num2words(21, lang="pl")]))
lang_RU.THOUSANDS[1][0] = ["a", "b", "c"]
lang_RU.ONES[5] = ["Y"] * 6
lang_PL.ONES[1] = ("X",)
print(ascii([num2words(number, lang="ru") for number in (5, 6, 1000, 5000)]))
print(ascii([num2words(21, lang="pl"), num2words(321, lang="pl", to="ordinal")]))
""",
    "replaced words of a module": r"""
from LIB import lang_CS, num2words
old = lang_CS.ONES
print(ascii(num2words(25, lang="cs")))
lang_CS.ONES = {number: ("X",) for number in range(1, 10)}
print(ascii(num2words(25, lang="cs")))
lang_CS.ONES = old
print(ascii(num2words(25, lang="cs")))
""",
    "changed words of a converter": r"""
from LIB import CONVERTER_CLASSES as c, num2words
def show(*langs):
    print(ascii([num2words(number, lang=lang) for lang in langs for number in (200, 345, 1021)]))
show("pt", "pt_BR", "tet", "kn", "te", "tg", "ar", "tr", "th")
for lang in ("pt", "pt_BR", "tet"):
    c[lang].hundreds[3] = "X"
c["kn"].modifiers.clear()
c["te"].modifiers.clear()
c["tg"].low_numwords.clear()
c["ar"].arabicTens[2] = "X"
c["tr"].CARDINAL_TENS["4"] = "X"
c["th"].low_numwords[5] = "X"
show("pt", "pt_BR", "tet", "kn", "te", "tg", "ar", "tr", "th")
c["ar"].arabicHundreds = ["H"] * 10
c["tr"].HUNDREDS = dict.fromkeys("23456789", "H")
c["tr"].ZERO = "Z"
c["th"].mid_numwords = ["", "T", "H", "K"]
show("ar", "tr", "th")
print(num2words(0, lang="tr"))
""",
    "changed words of a class": r"""
from LIB import num2words
from LIB.lang_AZ import Num2Word_AZ
from LIB.lang_RO import Num2Word_RO
def show():
    print(ascii([num2words(n, lang=lang) for lang in ("az", "ro") for n in (345, 5000000, 5 * 10**9)]))
show()
Num2Word_AZ.DIGITS[5] = "X"
Num2Word_RO.MEGA_SUFFIX_I = "Y"
show()
Num2Word_RO.GIGA_SUFFIX_I = "Z"
show()
""",
    "copied words": r"""
import copy, pickle
from LIB import CONVERTER_CLASSES as c, lang_CY, lang_SK, num2words
for table in (lang_CY.CARDINAL_WORDS, lang_SK.ONES, c["tr"].HUNDREDS):
    copies = [copy.copy(table), copy.deepcopy(table), pickle.loads(pickle.dumps(table))]
    print([(other == table, type(other).__name__, ascii(other)) for other in copies], ascii(table))
other = copy.deepcopy(c["tr"])
other.HUNDREDS["3"] = "H"
print(ascii([other.to_cardinal(300), num2words(300, lang="tr")]))
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("num2words"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_num2words")).split()
    assert upstream == same == "0.5.14"
    assert own == version("oxiport-num2words")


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
    code = WORK.replace("LIB", "oxiport_num2words") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_num2words")).replace("oxiport_num2words", "num2words")
    assert ours == run(code.replace("LIB", "num2words"))
