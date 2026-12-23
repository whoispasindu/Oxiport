"""Whole programs: the command, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import datetime
import LIB
print(LIB.intcomma(1234567.25), LIB.naturalsize(3000), LIB.metric(1500, "V"), LIB.fractional(1.3), LIB.apnumber(5))
LIB.activate("ru_RU")
print(LIB.naturaldelta(4000), LIB.precisedelta(datetime.timedelta(400, 5, 7000)), LIB.intword(1200000))
print(LIB.naturaltime(datetime.datetime.now() - datetime.timedelta(3)), LIB.naturalday(datetime.date.today()))
for call in [lambda: LIB.naturalsize("x"), lambda: LIB.naturaldelta(1, minimum_unit="hours")]:
    try:
        call()
    except Exception as error:
        print(type(error).__name__, error)
LIB.deactivate()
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
    code = "import oxiport_humanize; print(oxiport_humanize.__oxiport_version__, oxiport_humanize.__version__)"
    assert run("-c", code).decode().split() == [version("oxiport-humanize"), "4.17.0"]


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports datetime")
    code = WORK.replace("LIB", "oxiport_humanize") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 3
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("humanize")
    ours = run("-c", WORK.replace("LIB", "oxiport_humanize"))
    assert ours == run("-c", WORK.replace("LIB", "humanize"))
