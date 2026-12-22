from __future__ import annotations

import importlib.metadata
import subprocess
import sys
from collections.abc import Callable
from contextlib import AbstractContextManager
from datetime import datetime, timedelta
from types import ModuleType
from typing import Any
from zoneinfo import ZoneInfo

import icalendar
import pytest
from icalendar import Calendar, Component, Event, vText
from icalendar.parser.ical.component import ComponentIcalParser

ORDINARY_CALENDAR = (
    b"BEGIN:VCALENDAR\r\n"
    b"VERSION:2.0\r\n"
    b"PRODID:-//Test//Oxiport//EN\r\n"
    b"BEGIN:VEVENT\r\n"
    b"UID:1@example.com\r\n"
    b"DTSTAMP:20260101T120000Z\r\n"
    b"DTSTART:20260102T090000Z\r\n"
    b"DTEND:20260102T100000Z\r\n"
    b"SUMMARY:Hello\\, world\r\n"
    b"CATEGORIES:Work,Personal\r\n"
    b'ATTENDEE;CN="Doe, Jane":mailto:jane@example.com\r\n'
    b"SEQUENCE:1\r\n"
    b"RRULE:FREQ=DAILY;COUNT=3\r\n"
    b"END:VEVENT\r\n"
    b"END:VCALENDAR\r\n"
)

TIMEZONE_CALENDAR = (
    b"BEGIN:VCALENDAR\r\n"
    b"VERSION:2.0\r\n"
    b"PRODID:-//Test//TZ//EN\r\n"
    b"BEGIN:VEVENT\r\n"
    b"UID:tz-1@example.com\r\n"
    b"DTSTAMP:20260115T140000Z\r\n"
    b"DTSTART;TZID=America/New_York:20260115T090000\r\n"
    b"DTEND;TZID=America/New_York:20260115T100000\r\n"
    b"SUMMARY:Timezone check\r\n"
    b"END:VEVENT\r\n"
    b"END:VCALENDAR\r\n"
)


def test_rust_core_used(monkeypatch: pytest.MonkeyPatch) -> None:
    def fail_parse_line(self: ComponentIcalParser, line: Any) -> None:
        raise AssertionError(f"Python fallback called for {line!r}")

    monkeypatch.setattr(ComponentIcalParser, "parse_content_line", fail_parse_line)
    cal = Calendar.from_ical(ORDINARY_CALENDAR)
    event = cal.events[0]
    assert str(event["SUMMARY"]) == "Hello, world"
    assert [str(item) for item in event["CATEGORIES"].cats] == ["Work", "Personal"]
    assert str(event["ATTENDEE"]) == "mailto:jane@example.com"
    assert event["ATTENDEE"].params["CN"] == "Doe, Jane"
    assert int(event["SEQUENCE"]) == 1
    assert event["RRULE"]["FREQ"] == ["DAILY"]
    assert event["RRULE"]["COUNT"] == [3]
    assert event["DTSTART"].dt == datetime(2026, 1, 2, 9, 0, tzinfo=ZoneInfo("UTC"))
    assert b"SUMMARY:Hello\\, world\r\n" in cal.to_ical()


def test_custom_type_registered_with_types_factory(monkeypatch: pytest.MonkeyPatch) -> None:
    class CustomNote(vText):
        pass

    factory = Component.types_factory
    monkeypatch.setitem(factory, "x-custom-note", CustomNote)
    monkeypatch.setitem(factory.types_map, "x-custom-note", "x-custom-note")

    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//Custom//EN\r\n"
        b"BEGIN:VEVENT\r\n"
        b"UID:custom-1@example.com\r\n"
        b"X-CUSTOM-NOTE:Hello\\, world\r\n"
        b"END:VEVENT\r\n"
        b"END:VCALENDAR\r\n"
    )
    cal = Calendar.from_ical(raw)
    note = cal.events[0]["X-CUSTOM-NOTE"]
    assert type(note) is CustomNote
    assert str(note) == "Hello, world"
    assert b"X-CUSTOM-NOTE:Hello\\, world\r\n" in cal.to_ical()


def test_event_subclass_override_add(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[tuple[str, str]] = []

    class EventWithAdd(Event):
        name = "X-EV-ADD"

        def add(
            self,
            name: str,
            value: Any,
            parameters: Any = None,
            encode: bool = True,
        ) -> None:
            calls.append((name.upper(), str(value)))
            super().add(name, value, parameters=parameters, encode=encode)

    monkeypatch.setitem(Calendar._get_component_factory(), "X-EV-ADD", EventWithAdd)
    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//SubAdd//EN\r\n"
        b"BEGIN:X-EV-ADD\r\n"
        b"SUMMARY:Meet\r\n"
        b"SEQUENCE:3\r\n"
        b"END:X-EV-ADD\r\n"
        b"END:VCALENDAR\r\n"
    )
    cal = Calendar.from_ical(raw)
    sub = cal.subcomponents[0]
    assert isinstance(sub, EventWithAdd)
    assert ("SUMMARY", "Meet") in calls
    assert ("SEQUENCE", "3") in calls
    assert int(sub["SEQUENCE"]) == 3


def test_event_subclass_override_setitem(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[tuple[str, str]] = []

    class EventWithSetItem(Event):
        name = "X-EV-SET"

        def __setitem__(self, key: str, value: Any) -> None:
            calls.append((str(key).upper(), str(value)))
            super().__setitem__(key, value)

    monkeypatch.setitem(Calendar._get_component_factory(), "X-EV-SET", EventWithSetItem)
    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//SubSet//EN\r\n"
        b"BEGIN:X-EV-SET\r\n"
        b"SUMMARY:Meet\r\n"
        b"SEQUENCE:4\r\n"
        b"END:X-EV-SET\r\n"
        b"END:VCALENDAR\r\n"
    )
    cal = Calendar.from_ical(raw)
    sub = cal.subcomponents[0]
    assert isinstance(sub, EventWithSetItem)
    assert ("SUMMARY", "Meet") in calls
    assert ("SEQUENCE", "4") in calls
    assert int(sub["SEQUENCE"]) == 4


def test_event_subclass_override_property_items() -> None:
    calls: list[bool] = []

    class EventWithPropertyItems(Event):
        def property_items(
            self,
            recursive: bool = True,
            sorted: bool = True,
        ) -> list[tuple[str, object]]:
            calls.append(sorted)
            items = super().property_items(recursive=recursive, sorted=sorted)
            return [*items[:-1], ("X-EXTRA", vText("yes")), items[-1]]

    event = EventWithPropertyItems()
    event.add("summary", "Meet")
    out = event.to_ical(sorted=True)
    assert calls == [True]
    assert b"X-EXTRA:yes\r\n" in out
    assert b"SUMMARY:Meet\r\n" in out


def test_event_subclass_override_content_line() -> None:
    calls: list[str] = []

    class EventWithContentLine(Event):
        def content_line(self, name: str, value: Any, sorted: bool = True) -> Any:
            calls.append(name)
            if name == "SUMMARY":
                value = vText("Overridden")
            return super().content_line(name, value, sorted=sorted)

    event = EventWithContentLine()
    event.add("summary", "Original")
    out = event.to_ical(sorted=True)
    assert "SUMMARY" in calls
    assert b"SUMMARY:Overridden\r\n" in out
    assert b"Original" not in out


def test_patched_vtext_to_ical(monkeypatch: pytest.MonkeyPatch) -> None:
    original_to_ical = vText.to_ical

    def patched_to_ical(self: vText) -> bytes:
        return b"PATCHED:" + original_to_ical(self)

    monkeypatch.setattr(vText, "to_ical", patched_to_ical)
    cal = Calendar()
    cal.add("version", "2.0")
    cal.add("prodid", "-//Test//Patch//EN")
    event = Event()
    event.add("summary", "hello")
    cal.add_component(event)
    assert b"SUMMARY:PATCHED:hello\r\n" in cal.to_ical()


def test_bom_stripped_when_written() -> None:
    cal = Calendar()
    cal.add("version", "2.0")
    cal.add("prodid", "-//Test//BOM//EN")
    event = Event()
    event.add("summary", "\ufeffHello")
    cal.add_component(event)
    for is_sorted in (True, False):
        out = cal.to_ical(sorted=is_sorted)
        assert b"\xef\xbb\xbf" not in out
        assert b"SUMMARY:Hello\r\n" in out


def test_deep_nesting_writes(
    original: Callable[[], AbstractContextManager[ModuleType]],
) -> None:
    def case(module: ModuleType) -> object:
        depth = 5000
        root = module.Calendar()
        current: Any = root
        for _ in range(depth):
            child = module.Component()
            child.name = "X-LEVEL"
            current.add_component(child)
            current = child
        return root.to_ical()

    port_out = case(icalendar)
    with original() as orig:
        orig_out = case(orig)
    assert port_out == orig_out
    assert isinstance(port_out, bytes)
    assert port_out.startswith(b"BEGIN:VCALENDAR\r\n")
    assert port_out.endswith(b"END:VCALENDAR\r\n")
    assert port_out.count(b"BEGIN:X-LEVEL\r\n") == 5000
    assert port_out.count(b"END:X-LEVEL\r\n") == 5000


def test_original_icalendar_not_imported() -> None:
    code = (
        "import sys, oxiport_icalendar; "
        "loaded = [n for n in sys.modules if n == 'icalendar' or n.startswith('icalendar.')]; "
        "assert not loaded, loaded"
    )
    subprocess.run([sys.executable, "-c", code], check=True)


def test_versions() -> None:
    assert icalendar.__oxiport_version__ == importlib.metadata.version("oxiport-icalendar")
    assert icalendar.__version__ == "7.3.3"


def test_timezone_providers() -> None:
    pytest.importorskip("pytz")
    try:
        icalendar.use_zoneinfo()
        zi_cal = Calendar.from_ical(TIMEZONE_CALENDAR)
        zi_event = zi_cal.events[0]
        zi_start = zi_event["DTSTART"].dt
        zi_stamp = zi_event["DTSTAMP"].dt
        assert isinstance(zi_start.tzinfo, ZoneInfo)
        assert zi_start.tzinfo.key == "America/New_York"
        assert zi_start.utcoffset() == timedelta(hours=-5)
        assert isinstance(zi_stamp.tzinfo, ZoneInfo)
        assert zi_stamp.tzinfo.key == "UTC"
        zi_bytes = zi_cal.to_ical()

        icalendar.use_pytz()
        pytz_cal = Calendar.from_ical(TIMEZONE_CALENDAR)
        pytz_event = pytz_cal.events[0]
        pytz_start = pytz_event["DTSTART"].dt
        pytz_stamp = pytz_event["DTSTAMP"].dt
        assert type(pytz_start.tzinfo).__module__.startswith("pytz")
        assert pytz_start.tzinfo.zone == "America/New_York"
        assert pytz_start.utcoffset() == timedelta(hours=-5)
        assert type(pytz_stamp.tzinfo).__module__.startswith("pytz")
        assert pytz_stamp.utcoffset() == timedelta(0)
        assert pytz_cal.to_ical() == zi_bytes
    finally:
        icalendar.use_zoneinfo()
