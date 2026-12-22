"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import datetime
import LIB
SETTINGS = {"RELATIVE_BASE": datetime.datetime(2026, 1, 1)}
def show(*texts):
    for text in texts:
        try:
            print(LIB.parse(text, settings=SETTINGS))
        except ZeroDivisionError as error:
            print(error)
show("12 March 2024 10:15 PM EST", "vor 2 Tagen", "yesterday", "nothing")
show("13 \u044f\u043d\u0432\u0430\u0440\u044f 2015 \u0433. \u0432 13:34")
print(LIB.__version__)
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
    "changed tokens": r"""
import datetime
import LIB
SETTINGS = {"RELATIVE_BASE": datetime.datetime(2026, 1, 1)}
def show(*texts):
    for text in texts:
        try:
            print(LIB.parse(text, settings=SETTINGS))
        except ZeroDivisionError as error:
            print(error)

from LIB.languages import dictionary
dictionary.ALWAYS_KEEP_TOKENS.append("~")
show("~ 12 March 2024", "12 March 2024", "12 ~ March")
""",
    "changed order of languages": r"""
import datetime
import LIB
SETTINGS = {"RELATIVE_BASE": datetime.datetime(2026, 1, 1)}
def show(*texts):
    for text in texts:
        try:
            print(LIB.parse(text, settings=SETTINGS))
        except ZeroDivisionError as error:
            print(error)

from LIB.languages.loader import language_order
language_order.remove("fr")
language_order.insert(0, "fr")
for text in ("10/02/2020", "2 mars 2020", "02.03.2020", "mar 3"):
    print(LIB.date.DateDataParser(settings=SETTINGS).get_date_data(text))
""",
    "replaced method of one parser": r"""
import datetime
import LIB
SETTINGS = {"RELATIVE_BASE": datetime.datetime(2026, 1, 1)}
def show(*texts):
    for text in texts:
        try:
            print(LIB.parse(text, settings=SETTINGS))
        except ZeroDivisionError as error:
            print(error)

parser = LIB.date.DateDataParser(settings=SETTINGS)
print(parser.get_date_data("12 March 2024"))
parser._parse_using_applicable_locales = lambda *args, **kwargs: None
print(parser.get_date_data("12 March 2024"))
""",
    "replaced methods of shared objects": r"""
import datetime
import LIB
SETTINGS = {"RELATIVE_BASE": datetime.datetime(2026, 1, 1)}
def show(*texts):
    for text in texts:
        try:
            print(LIB.parse(text, settings=SETTINGS))
        except ZeroDivisionError as error:
            print(error)

from LIB.date_parser import date_parser
from LIB.freshness_date_parser import freshness_date_parser
date_parser.parse = lambda *args, **kwargs: 1 / 0
show("12 March 2024", "2 days ago")
del date_parser.parse
freshness_date_parser.get_date_data = lambda *args, **kwargs: 1 / 0
show("12 March 2024", "2 days ago")
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("dateparser"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_dateparser")).split()
    assert upstream == same == "1.5.1"
    assert own == version("oxiport-dateparser")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize(
    "kind",
    [
        "shared",
        pytest.param(
            "isolated",
            marks=pytest.mark.skipif(
                sys.version_info >= (3, 12),
                reason="`regex`, which dateparser needs, does not support isolated interpreters",
            ),
        ),
    ],
)
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_dateparser") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_dateparser")).replace("oxiport_dateparser", "dateparser")
    assert ours == run(code.replace("LIB", "dateparser"))
