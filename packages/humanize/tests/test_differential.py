"""Compares the port with the original on random arguments, in every language."""

from __future__ import annotations

import datetime as dt
import math
import random
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_humanize as port

original = pytest.importorskip("humanize")

LOCALES = [None, *sorted(path.name for path in (Path(port.__file__).parent / "locale").iterdir())]
FORMATS = ["%.1f", "%.0f", "%0.2f", "%.3f", "%d", "%.10f", "%5.1f", "%s", "%e", "x"]
UNITS = ["microseconds", "milliseconds", "seconds", "minutes", "hours", "days", "months", "years"]
ODD = ["", "1_000", " 12 ", "1e5", "-0", "1,234.5", "1.234,5", "nan", None, True, math.inf, -0.0, 5e-324, 2**63, [1]]


def number(rng: random.Random) -> Any:
    kind = rng.randrange(8)
    sign = rng.choice([1, -1])
    if kind == 0:
        return sign * 10 ** rng.randrange(40) + rng.randrange(-2, 3)
    if kind == 1:
        return sign * 1024 ** rng.randrange(12) + rng.randrange(-2, 3)
    if kind == 2:
        return sign * rng.random() * 10.0 ** rng.randrange(-35, 40)
    if kind == 3:
        return sign * rng.randrange(4000) / rng.choice([2, 4, 8, 5, 10, 3, 1000])
    if kind == 4:
        return math.nextafter(rng.choice([10.0, 1000.0, 1024.0]) ** rng.randrange(-9, 12), rng.choice([0, math.inf]))
    if kind == 5:
        return rng.choice(ODD)
    value = rng.randrange(10 ** rng.randrange(1, 15))
    return value if kind == 6 else str(value / rng.choice([1, 100]))


def span(rng: random.Random) -> Any:
    if rng.random() < 0.3:
        return number(rng)
    days = rng.choice([0, 0, rng.randrange(-800, 800), rng.randrange(-(10**6), 10**6)])
    unit = rng.choice([1, 60, 3600, 86400])
    return dt.timedelta(
        days, unit * rng.randrange(-70, 70) + rng.randrange(-1, 2), rng.choice([0, rng.randrange(10**6)])
    )


def moment(rng: random.Random) -> dt.datetime:
    zone = rng.choice([None, None, dt.timezone.utc, dt.timezone(dt.timedelta(hours=-7))])
    return dt.datetime(2026, 6, 1, tzinfo=zone) + dt.timedelta(rng.randrange(-900, 900), rng.randrange(86400))


def some(rng: random.Random, **options: Callable[[], Any]) -> dict[str, Any]:
    return {name: make() for name, make in options.items() if rng.random() < 0.4}


def calls(rng: random.Random) -> list[tuple[str, tuple[Any, ...], dict[str, Any]]]:
    def flag() -> bool:
        return rng.random() < 0.5

    def small() -> int:
        return rng.randrange(-1, 18)

    def unit() -> str:
        return rng.choice(UNITS)

    def style() -> str:
        return rng.choice(FORMATS)

    def hidden() -> list[str]:
        return [unit() for _ in range(rng.randrange(4))]

    day = rng.choice([moment(rng), moment(rng).date(), dt.date.today() + dt.timedelta(rng.randrange(-2, 3))])
    return [
        ("naturalsize", (number(rng),), some(rng, binary=flag, gnu=flag, format=style)),
        ("intcomma", (number(rng),), some(rng, ndigits=small)),
        ("intword", (number(rng),), some(rng, format=style)),
        ("apnumber", (rng.choice([number(rng), rng.randrange(12)]),), {}),
        ("ordinal", (number(rng),), some(rng, gender=lambda: rng.choice(["male", "female"]))),
        ("fractional", (number(rng),), {}),
        ("scientific", (number(rng),), some(rng, precision=small)),
        ("metric", (number(rng),), some(rng, unit=lambda: rng.choice(["", "V", "°"]), precision=small)),
        ("clamp", (number(rng),), some(rng, floor=rng.random, ceil=lambda: 1 + rng.random())),
        ("naturaldelta", (span(rng),), some(rng, months=flag, minimum_unit=unit)),
        ("naturaltime", (moment(rng),), {"when": moment(rng), **some(rng, months=flag, minimum_unit=unit)}),
        ("naturaltime", (span(rng),), some(rng, months=flag, future=flag, minimum_unit=unit)),
        ("naturalday", (day,), some(rng, format=lambda: rng.choice(["%Y", "%A %d", ""]))),
        ("naturaldate", (day,), {}),
        ("precisedelta", (span(rng),), some(rng, minimum_unit=unit, suppress=hidden, format=style)),
    ]


def outcome(module: ModuleType, name: str, arguments: tuple[Any, ...], options: dict[str, Any]) -> tuple[Any, str]:
    try:
        result = getattr(module, name)(*arguments, **options)
    except Exception as error:
        return type(error), str(error)
    return type(result), str(result)


@pytest.mark.parametrize("locale", LOCALES, ids=str)
def test_same_as_the_original(locale: str | None):
    rng = random.Random(str(locale))
    port.activate(locale)
    original.activate(locale)
    try:
        for _ in range(400):
            for call in calls(rng):
                assert outcome(port, *call) == outcome(original, *call), call
    finally:
        port.deactivate()
        original.deactivate()
