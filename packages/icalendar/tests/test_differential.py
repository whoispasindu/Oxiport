from __future__ import annotations

import random
from collections.abc import Callable
from contextlib import AbstractContextManager
from datetime import date, datetime, time, timedelta
from pathlib import Path
from types import ModuleType
from typing import Any

import icalendar

OriginalFactory = Callable[[], AbstractContextManager[ModuleType]]

CALENDARS_DIR = Path(__file__).parent / "upstream" / "calendars"
CALENDAR_FILES = sorted(CALENDARS_DIR.rglob("*.ics"))

TEXT_TOKENS = (
    "plain",
    "Hello\\, world",
    "a\\;b\\;c",
    "line1\\nline2",
    "line1\\Nline2",
    "slash\\\\here",
    "colon:value",
    "caf\u00e9",
    "\u65e5\u672c\u8a9e",
    "\U0001f4c5",
    "\ufeffleading bom",
    "quote \"here\" and 'there'",
    "caret ^^ and ^n",
    "",
    "trailing space ",
    "x" * 70,
    "y" * 74,
    "\u00e9" * 40,
    "a" * 72 + "\\n" + "b" * 10,
    "a" * 72 + "^n" + "b" * 10,
)

PARAM_CHOICES = (
    'CN="Doe, Jane"',
    'CN="O\'Brien; Bob"',
    "CN=Simple",
    'CN="A ^^ B ^\' C"',
    'CN="line1^nline2"',
    'ALTREP="https://example.com/a:b,c"',
    'MEMBER="mailto:a@example.com","mailto:b@example.com"',
    "LANGUAGE=en-US",
    "ROLE=REQ-PARTICIPANT",
    "RSVP=TRUE",
    "X-EMPTY=",
    'X-QUOTED="plain"',
    "x-lower=MixedCase",
    "X-SPACE = spaced",
    "X-MULTI=one,two,three",
)

TIMEZONES = (
    "UTC",
    "America/New_York",
    "Europe/Berlin",
    "Asia/Tokyo",
    "Etc/GMT+5",
    "X-Missing-Zone/Nowhere",
)

DURATIONS = (
    "PT0S",
    "PT15M",
    "PT1H30M",
    "-PT45M",
    "P1D",
    "P2DT3H4M5S",
    "P3W",
    "-P1DT2H",
)

RULES = (
    "FREQ=DAILY;COUNT=5",
    "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE,FR;WKST=SU",
    "FREQ=MONTHLY;BYMONTHDAY=1,15,-1;UNTIL=20261231T235959Z",
    "FREQ=YEARLY;BYMONTH=1,6,12;BYDAY=1MO,-1FR",
    "FREQ=HOURLY;BYHOUR=9,17;BYMINUTE=0,30;COUNT=10",
    "FREQ=MONTHLY;BYDAY=2TU;UNTIL=20270601",
    "COUNT=3;INTERVAL=1;FREQ=WEEKLY",
    "RSCALE=GREGORIAN;FREQ=YEARLY;BYMONTH=3;SKIP=FORWARD",
)

BROKEN_LINES = (
    "BROKENLINE",
    ":missing-name",
    "BAD NAME:value",
    "SUMMARY;:empty-param",
    "SUMMARY;NOEQUALS:value",
    'SUMMARY;CN="unclosed:value',
    'SUMMARY;CN=a"b:value',
    "SUMMARY;CN=bad\x01char:value",
    "DTSTART:NOT-A-DATE",
    "DTSTART;VALUE=DATE:20261399",
    "SEQUENCE:notanint",
    "PRIORITY:abc",
    "RRULE:FREQ=BOGUS",
    "RDATE:",
    "EXDATE:",
    "END:VEVENT",
)


def _normalize_tz(tz: Any) -> Any:
    if tz is None:
        return None
    key = getattr(tz, "key", None)
    if key is not None:
        return ("key", key)
    zone = getattr(tz, "zone", None)
    if zone is not None:
        return ("zone", zone)
    return (type(tz).__name__, str(tz))


def _normalize_value(value: Any) -> Any:
    if isinstance(value, list):
        return [_normalize_value(item) for item in value]
    if isinstance(value, tuple):
        return tuple(_normalize_value(item) for item in value)
    cls_name = type(value).__name__
    if cls_name == "vBroken":
        return (
            "vBroken",
            str(value),
            value.expected_type,
            value.property_name,
            type(value.parse_error).__name__,
            str(value.parse_error),
        )
    if cls_name in ("vText", "vUri", "vCalAddress", "vUnknown", "vFrequency", "vWeekday"):
        return (cls_name, str(value), getattr(value, "encoding", None))
    if cls_name == "vMonth":
        return (cls_name, int(value), getattr(value, "_leap", None))
    if cls_name == "vInt":
        return (cls_name, int(value))
    if cls_name == "vBoolean":
        return (cls_name, bool(value))
    if cls_name == "vFloat":
        return (cls_name, float(value))
    if cls_name == "vCategory":
        return ("vCategory", [_normalize_value(item) for item in value.cats])
    if cls_name == "vDDDTypes":
        return ("vDDDTypes", _normalize_value(value.dt), _normalize_params(value.params))
    if cls_name == "vDDDLists":
        return (
            "vDDDLists",
            [_normalize_value(item) for item in value.dts],
            _normalize_params(value.params),
        )
    if cls_name == "vRecur":
        return ("vRecur", [(k, _normalize_value(v)) for k, v in value.items()])
    if isinstance(value, datetime):
        return (
            "datetime",
            value.year,
            value.month,
            value.day,
            value.hour,
            value.minute,
            value.second,
            value.microsecond,
            value.fold,
            _normalize_tz(value.tzinfo),
            value.utcoffset(),
        )
    if isinstance(value, date):
        return ("date", value.year, value.month, value.day)
    if isinstance(value, time):
        return (
            "time",
            value.hour,
            value.minute,
            value.second,
            value.microsecond,
            value.fold,
            _normalize_tz(value.tzinfo),
        )
    if isinstance(value, timedelta):
        return ("timedelta", value.days, value.seconds, value.microseconds)
    if isinstance(value, dict):
        return (cls_name, [(k, _normalize_value(v)) for k, v in value.items()])
    if isinstance(value, bytes):
        return ("bytes", value)
    return (cls_name, str(value))


def _normalize_params(params: Any) -> list[tuple[str, Any]]:
    return [(key, _normalize_value(val)) for key, val in params.items()]


def _normalize_component(comp: Any) -> dict[str, Any]:
    props: list[tuple[str, Any]] = []
    for key, value in comp.items():
        if isinstance(value, list):
            items = [(_normalize_value(v), _normalize_params(v.params)) for v in value]
            props.append((key, ("list", items)))
        else:
            props.append((key, (_normalize_value(value), _normalize_params(value.params))))
    return {
        "name": comp.name,
        "props": props,
        "subcomponents": [_normalize_component(sub) for sub in comp.subcomponents],
        "errors": list(comp.errors),
    }


def _fold_raw(rng: random.Random, line: str) -> str:
    if len(line) < 20 or rng.random() >= 0.45:
        return line
    sep = rng.choice(("\r\n ", "\r\n\t", "\n ", "\n\t", "\r\n\r\n "))
    pos = rng.randint(5, len(line) - 5)
    return f"{line[:pos]}{sep}{line[pos:]}"


def _build_params(rng: random.Random, count: int) -> str:
    if count == 0:
        return ""
    chosen = rng.sample(PARAM_CHOICES, k=min(count, len(PARAM_CHOICES)))
    return ";" + ";".join(chosen)


def _random_moment(rng: random.Random) -> tuple[str, str]:
    year = rng.randint(2020, 2030)
    month = rng.randint(1, 12)
    day = rng.randint(1, 28)
    hour = rng.randint(0, 23)
    minute = rng.choice((0, 15, 30, 45))
    mode = rng.choice(("utc", "floating", "date", "tzid"))
    if mode == "utc":
        return "", f"{year:04d}{month:02d}{day:02d}T{hour:02d}{minute:02d}00Z"
    if mode == "floating":
        return "", f"{year:04d}{month:02d}{day:02d}T{hour:02d}{minute:02d}00"
    if mode == "date":
        return ";VALUE=DATE", f"{year:04d}{month:02d}{day:02d}"
    tzid = rng.choice(TIMEZONES)
    return f";TZID={tzid}", f"{year:04d}{month:02d}{day:02d}T{hour:02d}{minute:02d}00"


def _build_vtimezone(tzid: str) -> list[str]:
    return [
        "BEGIN:VTIMEZONE",
        f"TZID:{tzid}",
        "BEGIN:STANDARD",
        "DTSTART:19701101T020000",
        "TZOFFSETFROM:-0400",
        "TZOFFSETTO:-0500",
        "TZNAME:EST",
        "RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU",
        "END:STANDARD",
        "BEGIN:DAYLIGHT",
        "DTSTART:19700308T020000",
        "TZOFFSETFROM:-0500",
        "TZOFFSETTO:-0400",
        "TZNAME:EDT",
        "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU",
        "END:DAYLIGHT",
        "END:VTIMEZONE",
    ]


def _build_event(rng: random.Random, index: int, custom_tzid: str | None) -> list[str]:
    lines = ["BEGIN:VEVENT", f"UID:diff-{index}@example.com", "DTSTAMP:20260101T120000Z"]
    if custom_tzid is not None:
        lines.append(f"DTSTART;TZID={custom_tzid}:20260615T090000")
        lines.append(f"DTEND;TZID={custom_tzid}:20260615T100000")
    else:
        p_start, v_start = _random_moment(rng)
        lines.append(f"DTSTART{p_start}:{v_start}")
        if rng.random() < 0.5:
            p_end, v_end = _random_moment(rng)
            lines.append(f"DTEND{p_end}:{v_end}")
        else:
            lines.append(f"DURATION:{rng.choice(DURATIONS)}")
    for prop in ("SUMMARY", "DESCRIPTION", "LOCATION"):
        if rng.random() < 0.8:
            name = prop.lower() if rng.random() < 0.15 else prop
            params = _build_params(rng, rng.randint(0, 2))
            lines.append(f"{name}{params}:{rng.choice(TEXT_TOKENS)}")
    if rng.random() < 0.6:
        cats = ",".join(rng.choice(TEXT_TOKENS[:8]) for _ in range(rng.randint(1, 3)))
        lines.append(f"CATEGORIES{_build_params(rng, rng.randint(0, 1))}:{cats}")
    for _ in range(rng.randint(0, 2)):
        lines.append(f"ATTENDEE{_build_params(rng, rng.randint(0, 2))}:mailto:u{index}@example.com")
    if rng.random() < 0.5:
        lines.append(f"ORGANIZER{_build_params(rng, rng.randint(0, 1))}:mailto:org@example.com")
    if rng.random() < 0.5:
        lines.append(f"URL:https://example.com/events/{index}")
    if rng.random() < 0.5:
        lines.append(f"SEQUENCE:{rng.choice((-1, 0, 1, 7, 42))}")
    if rng.random() < 0.5:
        rname = "rrule" if rng.random() < 0.15 else "RRULE"
        lines.append(f"{rname}:{rng.choice(RULES)}")
    if rng.random() < 0.3:
        lines.append("RDATE:20260401T100000Z,20260402T100000Z")
    if rng.random() < 0.25:
        lines.append("EXDATE;VALUE=DATE:20260403,20260404")
    if rng.random() < 0.35:
        lines.append(f"X-CUSTOM-{rng.randint(1, 5)}{_build_params(rng, rng.randint(0, 2))}:{rng.choice(TEXT_TOKENS)}")
    if rng.random() < 0.3:
        lines.extend(
            [
                "BEGIN:VALARM",
                "ACTION:DISPLAY",
                f"TRIGGER:{rng.choice(DURATIONS)}",
                f"DESCRIPTION:{rng.choice(TEXT_TOKENS[:6])}",
                "END:VALARM",
            ]
        )
    lines.append("END:VEVENT")
    return lines


def _generate_samples() -> list[str | bytes]:
    rng = random.Random(20261221)
    samples: list[str | bytes] = []

    for index in range(340):
        lines = ["BEGIN:VCALENDAR", "VERSION:2.0", f"PRODID:-//Diff//Case {index}//EN"]
        custom_tzid = f"X-Diff-TZ-{index}" if index % 10 == 0 else None
        forward_tz = custom_tzid is not None and (index % 20 == 0)
        if custom_tzid is not None and not forward_tz:
            lines.extend(_build_vtimezone(custom_tzid))
        event_count = rng.randint(1, 2)
        for ev_idx in range(event_count):
            lines.extend(_build_event(rng, index * 10 + ev_idx, custom_tzid))
        if rng.random() < 0.2:
            lines.extend(
                [
                    "BEGIN:VTODO",
                    f"UID:todo-{index}@example.com",
                    "DTSTAMP:20260101T120000Z",
                    f"SUMMARY:{rng.choice(TEXT_TOKENS[:10])}",
                    f"PRIORITY:{rng.randint(0, 9)}",
                    "END:VTODO",
                ]
            )
        if rng.random() < 0.15:
            lines.extend(
                [
                    "BEGIN:VFREEBUSY",
                    f"UID:fb-{index}@example.com",
                    "DTSTAMP:20260101T120000Z",
                    "FREEBUSY:20260102T090000Z/20260102T100000Z,20260102T110000Z/PT30M",
                    "END:VFREEBUSY",
                ]
            )
        if rng.random() < 0.15:
            lines.extend(
                [
                    "BEGIN:X-CUSTOM-COMP",
                    f"X-DATA:{rng.choice(TEXT_TOKENS[:8])}",
                    "END:X-CUSTOM-COMP",
                ]
            )
        if forward_tz and custom_tzid is not None:
            lines.extend(_build_vtimezone(custom_tzid))
        lines.append("END:VCALENDAR")

        if rng.random() < 0.2:
            lines.insert(rng.randint(1, len(lines) - 1), "")
        folded = [_fold_raw(rng, line) for line in lines]
        eol = rng.choice(("\r\n", "\n"))
        raw_text = eol.join(folded) + eol
        if index % 4 == 0:
            prefix = b"\xef\xbb\xbf" if index % 8 == 0 else b""
            samples.append(prefix + raw_text.encode("utf-8"))
        else:
            samples.append(raw_text)

    for index in range(52):
        broken = BROKEN_LINES[index % len(BROKEN_LINES)]
        target = rng.choice(("VCALENDAR", "VEVENT", "VTODO"))
        if broken == "END:VEVENT" and index % 2 == 0:
            raw_text = "END:VEVENT\r\n"
        elif index % 9 == 0:
            raw_text = "SUMMARY:orphan\r\n"
        elif target == "VCALENDAR":
            raw_text = f"BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{broken}\r\nEND:VCALENDAR\r\n"
        else:
            raw_text = (
                "BEGIN:VCALENDAR\r\n"
                "VERSION:2.0\r\n"
                f"BEGIN:{target}\r\n"
                f"UID:bad-{index}@example.com\r\n"
                f"{broken}\r\n"
                f"END:{target}\r\n"
                "END:VCALENDAR\r\n"
            )
        samples.append(raw_text.encode("utf-8") if index % 2 == 0 else raw_text)

    samples.extend(
        [
            "",
            b"",
            "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\nBEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n",
            b"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n",
            b"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nSUMMARY:\xff\xfe\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nSUMMARY:a\rb\r\nc\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nSUMMARY:end\\\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            (
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n"
                "DTSTART:20260101T000000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
            ),
        ]
    )
    return samples


def _parse_and_dump(module: ModuleType, raw: str | bytes) -> tuple[Any, ...]:
    try:
        cal = module.Calendar.from_ical(raw)
    except Exception as exc:
        return ("error", type(exc).__name__, str(exc))
    return (
        "ok",
        cal.to_ical(sorted=True),
        cal.to_ical(sorted=False),
        _normalize_component(cal),
    )


def _upstream_bytes(module: ModuleType, raw: bytes) -> tuple[Any, ...]:
    try:
        cal = module.Calendar.from_ical(raw)
    except Exception as exc:
        return ("error", type(exc).__name__, str(exc))
    return ("ok", cal.to_ical(sorted=True), cal.to_ical(sorted=False))


def test_differential_generated_calendars(original: OriginalFactory) -> None:
    samples = _generate_samples()
    assert len(samples) == 400
    with original() as orig:
        orig_results = [_parse_and_dump(orig, raw) for raw in samples]
    port_results = [_parse_and_dump(icalendar, raw) for raw in samples]
    for index, (raw, port_res, orig_res) in enumerate(zip(samples, port_results, orig_results, strict=True)):
        assert port_res == orig_res, f"case {index} differed\nraw={raw!r}\nport={port_res!r}\norig={orig_res!r}"


def test_differential_upstream_calendars(original: OriginalFactory) -> None:
    assert CALENDAR_FILES
    payloads = [(path.name, path.read_bytes()) for path in CALENDAR_FILES]
    with original() as orig:
        orig_results = [_upstream_bytes(orig, raw) for _, raw in payloads]
    port_results = [_upstream_bytes(icalendar, raw) for _, raw in payloads]
    for (name, _), port_res, orig_res in zip(payloads, port_results, orig_results, strict=True):
        assert port_res == orig_res, f"{name} differed\nport={port_res!r}\norig={orig_res!r}"
