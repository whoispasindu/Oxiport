from __future__ import annotations

from datetime import datetime, timedelta
from types import ModuleType
from typing import Any
from zoneinfo import ZoneInfo

import icalendar
import pytest

import oxiport_icalendar

MODULES: dict[str, ModuleType] = {"original": icalendar, "oxiport": oxiport_icalendar}
TZ = ZoneInfo("America/New_York")
UTC = ZoneInfo("UTC")
STAMP = datetime(2026, 1, 1, 12, 0, tzinfo=UTC)
EVENT_TIMES = [
    (
        datetime(2026, 1, 1, 9, 0, tzinfo=TZ) + timedelta(days=i),
        datetime(2026, 1, 1, 10, 0, tzinfo=TZ) + timedelta(days=i),
    )
    for i in range(500)
]


def _make_ical(count: int) -> bytes:
    lines = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Benchmark//Oxiport//EN",
        "CALSCALE:GREGORIAN",
    ]
    for i in range(count):
        start, end = EVENT_TIMES[i]
        lines.extend(
            [
                "BEGIN:VEVENT",
                f"UID:event-{i}@example.com",
                "DTSTAMP:20260101T120000Z",
                f"DTSTART;TZID=America/New_York:{start.strftime('%Y%m%dT%H%M%S')}",
                f"DTEND;TZID=America/New_York:{end.strftime('%Y%m%dT%H%M%S')}",
                f"SUMMARY:Meeting {i}\\, team sync\\; Q1 planning",
                "DESCRIPTION:Discuss roadmap items\\nReview milestones\\nConfirm owners",
                f"LOCATION:Room {i % 20}",
                "CATEGORIES:Work,Planning",
                'ATTENDEE;CN="Doe, Jane":mailto:jane@example.com',
                f"SEQUENCE:{i % 5}",
            ]
        )
        if i % 5 == 0:
            lines.append("RRULE:FREQ=WEEKLY;COUNT=4")
        lines.append("END:VEVENT")
    lines.append("END:VCALENDAR")
    return ("\r\n".join(lines) + "\r\n").encode("utf-8")


ICAL_500 = _make_ical(500)
ICAL_1 = _make_ical(1)


@pytest.fixture(params=MODULES)
def library(request: pytest.FixtureRequest) -> ModuleType:
    return MODULES[request.param]


def test_read_500_events(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "read 500 events"
    benchmark(library.Calendar.from_ical, ICAL_500)


def test_read_1_event(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "read 1 event"
    benchmark(library.Calendar.from_ical, ICAL_1)


def test_write_500_events(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "write 500 events"
    cal = library.Calendar.from_ical(ICAL_500)
    benchmark(cal.to_ical)


def test_write_1_event(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "write 1 event"
    cal = library.Calendar.from_ical(ICAL_1)
    benchmark(cal.to_ical)


def test_build_and_write_500_events(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "build and write 500 events"

    def run() -> bytes:
        cal = library.Calendar()
        cal.add("version", "2.0")
        cal.add("prodid", "-//Benchmark//Oxiport//EN")
        cal.add("calscale", "GREGORIAN")
        for i in range(500):
            start, end = EVENT_TIMES[i]
            event = library.Event()
            event.add("uid", f"event-{i}@example.com")
            event.add("dtstamp", STAMP)
            event.add("dtstart", start)
            event.add("dtend", end)
            event.add("summary", f"Meeting {i}, team sync; Q1 planning")
            event.add("description", "Discuss roadmap items\nReview milestones\nConfirm owners")
            event.add("location", f"Room {i % 20}")
            event.add("categories", ["Work", "Planning"])
            event.add("attendee", "mailto:jane@example.com", parameters={"CN": "Doe, Jane"})
            event.add("sequence", i % 5)
            cal.add_component(event)
        return cal.to_ical()

    benchmark(run)


def test_walk_500_events(benchmark: Any, library: ModuleType) -> None:
    benchmark.group = "walk 500 events and read start/end"
    cal = library.Calendar.from_ical(ICAL_500)

    def run() -> list[tuple[Any, Any]]:
        return [(event.start, event.end) for event in cal.walk("VEVENT")]

    benchmark(run)
