"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r'''
import LIB
LINES = """BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:1
SUMMARY:Party
DTSTART:20260101T100000Z
PRIORITY:3
RRULE:FREQ=WEEKLY;COUNT=3;BYMONTH=2
CATEGORIES:A,B
END:VEVENT
END:VCALENDAR
"""
calendar = LIB.Calendar.from_ical(LINES)
event = calendar.subcomponents[0]
print(repr(calendar), calendar.to_ical(), repr(event["DTSTART"].dt), event["RRULE"], LIB.__version__)
'''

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
    "replaced methods of one component": r'''
import LIB
LINES = """BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:1
SUMMARY:Party
DTSTART:20260101T100000Z
PRIORITY:3
RRULE:FREQ=WEEKLY;COUNT=3;BYMONTH=2
CATEGORIES:A,B
END:VEVENT
END:VCALENDAR
"""
calendar = LIB.Calendar.from_ical(LINES)
event = calendar.subcomponents[0]

event.sorted_keys = lambda: ["UID", "SUMMARY"]
print(calendar.to_ical())
event.keys = lambda: ["UID"]
print(calendar.to_ical(sorted=False))
calendar.content_line = lambda name, value, sorted=True: LIB.parser.Contentline(name + ":z")
print(calendar.to_ical())
calendar.property_items = lambda **options: [("X", LIB.vText("y"))]
print(calendar.to_ical())
''',
    "replaced methods of one value": r'''
import LIB
LINES = """BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:1
SUMMARY:Party
DTSTART:20260101T100000Z
PRIORITY:3
RRULE:FREQ=WEEKLY;COUNT=3;BYMONTH=2
CATEGORIES:A,B
END:VEVENT
END:VCALENDAR
"""
calendar = LIB.Calendar.from_ical(LINES)
event = calendar.subcomponents[0]

for name in ("DTSTART", "PRIORITY", "RRULE", "CATEGORIES"):
    event[name].to_ical = lambda name=name: ("new " + name).encode()
    print(calendar.to_ical())
''',
    "changed types of a rule": r'''
import LIB
LINES = """BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:1
SUMMARY:Party
DTSTART:20260101T100000Z
PRIORITY:3
RRULE:FREQ=WEEKLY;COUNT=3;BYMONTH=2
CATEGORIES:A,B
END:VEVENT
END:VCALENDAR
"""
calendar = LIB.Calendar.from_ical(LINES)
event = calendar.subcomponents[0]

class Mine(LIB.vText):
    def to_ical(self):
        return b"mine"
LIB.vRecur.types["COUNT"] = Mine
print(event["RRULE"].to_ical(), calendar.to_ical())
print(type(LIB.Calendar.from_ical(LINES).subcomponents[0]["RRULE"]["COUNT"][0]).__name__)
LIB.vRecur.types["COUNT"] = LIB.vInt
print(calendar.to_ical())
''',
    "replaced function": r'''
import LIB
LINES = """BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:1
SUMMARY:Party
DTSTART:20260101T100000Z
PRIORITY:3
RRULE:FREQ=WEEKLY;COUNT=3;BYMONTH=2
CATEGORIES:A,B
END:VEVENT
END:VCALENDAR
"""
calendar = LIB.Calendar.from_ical(LINES)
event = calendar.subcomponents[0]

from LIB.parser import content_line
old = content_line._foldline
content_line._foldline = lambda line: line.lower()
print(calendar.to_ical())
content_line._foldline = old
print(calendar.to_ical())
''',
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("icalendar"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_icalendar")).split()
    assert upstream == same == "7.3.3"
    assert own == version("oxiport-icalendar")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize(
    "kind",
    [
        "shared",
        pytest.param(
            "isolated",
            marks=pytest.mark.skipif(
                sys.version_info[:2] == (3, 12),
                reason="Python 3.12's own `datetime` does not support isolated interpreters",
            ),
        ),
    ],
)
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_icalendar") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_icalendar")).replace("oxiport_icalendar", "icalendar")
    assert ours == run(code.replace("LIB", "icalendar"))
