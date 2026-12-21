from __future__ import annotations

import importlib
from collections import OrderedDict
from collections.abc import Callable, Iterator
from contextlib import AbstractContextManager
from datetime import datetime, timedelta
from types import ModuleType
from typing import Any

import icalendar
import pytest

Original = Callable[[], AbstractContextManager[ModuleType]]


def run_case(
    module: ModuleType,
    case: Callable[[ModuleType], object],
) -> tuple[bool, object]:
    try:
        return True, case(module)
    except Exception as exc:
        return False, type(exc).__name__


def assert_matches(
    original: Original,
    case: Callable[[ModuleType], object],
) -> tuple[bool, object]:
    port_result = run_case(icalendar, case)
    with original() as orig:
        orig_result = run_case(orig, case)
    assert port_result == orig_result
    return port_result


def test_value_to_ical_mutates_component(original: Original) -> None:
    def case(module: ModuleType) -> object:
        cal = module.Calendar()
        event = module.Event()

        class Mutating(module.vText):
            def to_ical(self) -> bytes:
                event["X-LIST"].append(module.vText("late"))
                extra = module.Event()
                extra.add("SUMMARY", "added-late")
                cal.subcomponents.append(extra)
                return super().to_ical()

        event.add("X-LIST", [Mutating("first"), module.vText("second")])
        cal.add_component(event)
        return cal.to_ical(), len(event["X-LIST"]), len(cal.subcomponents)

    ok, result = assert_matches(original, case)
    assert ok
    assert isinstance(result, tuple)
    out, list_len, sub_len = result
    assert isinstance(out, bytes)
    assert b"X-LIST:first\r\n" in out
    assert b"late" not in out
    assert b"added-late" not in out
    assert list_len == 3
    assert sub_len == 2


def test_list_subclass_custom_iter(original: Original) -> None:
    def case(module: ModuleType) -> object:
        class ReversedList(list[Any]):
            def __iter__(self) -> Iterator[Any]:
                return super().__reversed__()

        event = module.Event()
        event["X-ITEM"] = ReversedList([module.vText("a"), module.vText("b")])
        return event.to_ical()

    ok, out = assert_matches(original, case)
    assert ok
    assert out == b"BEGIN:VEVENT\r\nX-ITEM:b\r\nX-ITEM:a\r\nEND:VEVENT\r\n"


def test_vmonth_negative_in_rrule(original: Original) -> None:
    def case(module: ModuleType) -> object:
        event = module.Event()
        event.add("RRULE", module.vRecur(FREQ="YEARLY", BYMONTH=[module.vMonth(-5)]))
        return event.to_ical()

    ok, exc_name = assert_matches(original, case)
    assert not ok
    assert exc_name == "ValueError"


def test_lowercase_key_via_ordered_dict(original: Original) -> None:
    def case(module: ModuleType) -> object:
        event = module.Event()
        OrderedDict.__setitem__(event, "summary", module.vText("hello"))
        return event.to_ical()

    ok, exc_name = assert_matches(original, case)
    assert not ok
    assert exc_name == "KeyError"


def test_event_canonical_order_instance_override(original: Original) -> None:
    def case(module: ModuleType) -> object:
        cal = module.Calendar()
        first = module.Event()
        first.canonical_order = ("X-FIRST", "UID", "SUMMARY")
        first.add("SUMMARY", "one")
        first.add("UID", "1@example.com")
        first.add("X-FIRST", "top")
        second = module.Event()
        second.add("SUMMARY", "two")
        second.add("UID", "2@example.com")
        second.add("X-FIRST", "bottom")
        cal.add_component(first)
        cal.add_component(second)
        return cal.to_ical(sorted=True)

    ok, out = assert_matches(original, case)
    assert ok
    assert out == (
        b"BEGIN:VCALENDAR\r\n"
        b"BEGIN:VEVENT\r\n"
        b"X-FIRST:top\r\n"
        b"UID:1@example.com\r\n"
        b"SUMMARY:one\r\n"
        b"END:VEVENT\r\n"
        b"BEGIN:VEVENT\r\n"
        b"SUMMARY:two\r\n"
        b"UID:2@example.com\r\n"
        b"X-FIRST:bottom\r\n"
        b"END:VEVENT\r\n"
        b"END:VCALENDAR\r\n"
    )


def test_params_always_quoted_instance_override(original: Original) -> None:
    def case(module: ModuleType) -> object:
        event = module.Event()
        val = module.vText("hello", params={"X-TITLE": "plain"})
        val.params.always_quoted = ()
        event.add("SUMMARY", val, encode=False)
        other = module.vText("world", params={"X-TITLE": "plain"})
        event.add("DESCRIPTION", other, encode=False)
        return event.to_ical()

    ok, out = assert_matches(original, case)
    assert ok
    assert isinstance(out, bytes)
    assert b"SUMMARY;X-TITLE=plain:hello\r\n" in out
    assert b'DESCRIPTION;X-TITLE="plain":world\r\n' in out


def test_vint_max_patched(original: Original, monkeypatch: pytest.MonkeyPatch) -> None:
    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//VInt//EN\r\n"
        b"BEGIN:VEVENT\r\n"
        b"SEQUENCE:10\r\n"
        b"END:VEVENT\r\n"
        b"END:VCALENDAR\r\n"
    )

    def case(module: ModuleType) -> object:
        with monkeypatch.context() as mp:
            mp.setattr(module.vInt, "max", 5)
            cal = module.Calendar.from_ical(raw)
            return cal.events[0].errors, cal.to_ical()

    ok, result = assert_matches(original, case)
    assert ok
    assert isinstance(result, tuple)
    assert result[0] == [("SEQUENCE", "Integer 10 is outside the RFC 5545 range [-2147483648, 5]")]


def test_vrecur_canonical_order_replaced(
    original: Original,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def case(module: ModuleType) -> object:
        event = module.Event()
        event.add("RRULE", module.vRecur(FREQ="DAILY", COUNT=3, INTERVAL=2))
        with monkeypatch.context() as mp:
            mp.setattr(module.vRecur, "canonical_order", ("COUNT", "INTERVAL", "FREQ"))
            return event.to_ical()

    ok, out = assert_matches(original, case)
    assert ok
    assert out == b"BEGIN:VEVENT\r\nRRULE:COUNT=3;INTERVAL=2;FREQ=DAILY\r\nEND:VEVENT\r\n"


def test_vtext_get_value_from_content_line_added_then_removed(
    original: Original,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//GVFCL//EN\r\n"
        b"BEGIN:VEVENT\r\n"
        b"SUMMARY:Hello\\, world\r\n"
        b"END:VEVENT\r\n"
        b"END:VCALENDAR\r\n"
    )

    def case(module: ModuleType) -> object:
        with monkeypatch.context() as mp:
            mp.setattr(
                module.vText,
                "get_value_from_content_line",
                classmethod(lambda cls, line: f"HOOKED:{line}"),
                raising=False,
            )
            while_added = str(module.Calendar.from_ical(raw).events[0]["SUMMARY"])
        after_removed = str(module.Calendar.from_ical(raw).events[0]["SUMMARY"])
        return (while_added, after_removed)

    ok, result = assert_matches(original, case)
    assert ok
    assert result == ("HOOKED:SUMMARY:Hello\\, world", "Hello, world")


def test_spaced_end_vtimezone_clears_zone_cache(original: Original) -> None:
    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//SpacedEnd//EN\r\n"
        b"BEGIN:VEVENT\r\n"
        b"UID:before@example.com\r\n"
        b"DTSTART;TZID=X-Oxiport-Spaced-End-TZ:20260115T090000\r\n"
        b"END:VEVENT\r\n"
        b"BEGIN:VTIMEZONE\r\n"
        b"TZID:X-Oxiport-Spaced-End-TZ\r\n"
        b"BEGIN:STANDARD\r\n"
        b"DTSTART:19700101T000000\r\n"
        b"TZOFFSETFROM:+0330\r\n"
        b"TZOFFSETTO:+0330\r\n"
        b"TZNAME:XST\r\n"
        b"END:STANDARD\r\n"
        b"E ND:VTIMEZONE\r\n"
        b"BEGIN:VEVENT\r\n"
        b"UID:after@example.com\r\n"
        b"DTSTART;TZID=X-Oxiport-Spaced-End-TZ:20260115T090000\r\n"
        b"END:VEVENT\r\n"
        b"END:VCALENDAR\r\n"
    )

    def case(module: ModuleType) -> object:
        module.use_zoneinfo()
        try:
            cal = module.Component.from_ical(raw)
            events = cal.walk("VEVENT")
            return [event["DTSTART"].dt.utcoffset() for event in events]
        finally:
            module.use_zoneinfo()

    ok, offsets = assert_matches(original, case)
    assert ok
    assert offsets == [None, timedelta(hours=3, minutes=30)]


def test_switch_to_pytz_mid_calendar(
    original: Original,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pytest.importorskip("pytz")
    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//Switch//EN\r\n"
        b"BEGIN:VEVENT\r\n"
        b"UID:before@example.com\r\n"
        b"DTSTAMP:20260115T140000Z\r\n"
        b"DTSTART;TZID=America/New_York:20260115T090000\r\n"
        b"END:VEVENT\r\n"
        b"BEGIN:X-SWITCH-TZ\r\n"
        b"END:X-SWITCH-TZ\r\n"
        b"BEGIN:VEVENT\r\n"
        b"UID:after@example.com\r\n"
        b"DTSTAMP:20260115T140000Z\r\n"
        b"DTSTART;TZID=America/New_York:20260115T090000\r\n"
        b"END:VEVENT\r\n"
        b"END:VCALENDAR\r\n"
    )

    def case(module: ModuleType) -> object:
        class SwitchToPytz(module.Component):
            name = "X-SWITCH-TZ"

            def __init__(self, *args: Any, **kwargs: Any) -> None:
                super().__init__(*args, **kwargs)
                module.use_pytz()

        module.use_zoneinfo()
        try:
            with monkeypatch.context() as mp:
                mp.setitem(module.Calendar._get_component_factory(), "X-SWITCH-TZ", SwitchToPytz)
                cal = module.Calendar.from_ical(raw)
            return [
                (
                    type(event["DTSTART"].dt.tzinfo).__module__.split(".")[0],
                    event["DTSTART"].dt.utcoffset(),
                    type(event["DTSTAMP"].dt.tzinfo).__module__.split(".")[0],
                    event["DTSTAMP"].dt.utcoffset(),
                )
                for event in cal.events
            ]
        finally:
            module.use_zoneinfo()

    ok, result = assert_matches(original, case)
    assert ok
    assert result == [
        ("zoneinfo", timedelta(hours=-5), "zoneinfo", timedelta(0)),
        ("pytz", timedelta(hours=-5), "pytz", timedelta(0)),
    ]


def test_patched_zoneinfo_localize(
    original: Original,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    raw = (
        b"BEGIN:VCALENDAR\r\n"
        b"VERSION:2.0\r\n"
        b"PRODID:-//Test//Localize//EN\r\n"
        b"BEGIN:VEVENT\r\n"
        b"UID:loc@example.com\r\n"
        b"DTSTAMP:20260115T140000Z\r\n"
        b"DTSTART;TZID=America/New_York:20260115T090000\r\n"
        b"END:VEVENT\r\n"
        b"END:VCALENDAR\r\n"
    )

    def case(module: ModuleType) -> object:
        module.use_zoneinfo()
        try:
            zone_cls = importlib.import_module(f"{module.__name__}.timezone.zoneinfo").ZONEINFO
            orig_localize = zone_cls.localize
            calls: list[str] = []

            def patched_localize(self: Any, dt: datetime, tz: Any) -> datetime:
                calls.append(str(tz))
                return orig_localize(self, dt, tz)

            with monkeypatch.context() as mp:
                mp.setattr(zone_cls, "localize", patched_localize)
                cal = module.Calendar.from_ical(raw)
            return (
                calls,
                cal.events[0]["DTSTART"].dt.utcoffset(),
                cal.events[0]["DTSTAMP"].dt.utcoffset(),
            )
        finally:
            module.use_zoneinfo()

    ok, result = assert_matches(original, case)
    assert ok
    assert result == (["UTC", "America/New_York"], timedelta(hours=-5), timedelta(0))
