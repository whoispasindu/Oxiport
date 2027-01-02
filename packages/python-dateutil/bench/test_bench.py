"""Benchmarks comparing oxiport-python-dateutil against python-dateutil."""

import datetime

import pytest

import oxiport_dateutil as port

START = datetime.datetime(2024, 1, 1, 9, 0)
D1 = datetime.date(2024, 1, 31)
D2 = datetime.date(2020, 3, 15)


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("dateutil")


def cases(module):
    weekly = module.rrule.rrule(module.rrule.WEEKLY, count=100, dtstart=START)
    last_friday = module.rrule.rrule(module.rrule.MONTHLY, count=100, byweekday=module.rrule.FR(-1), dtstart=START)
    hourly = module.rrule.rrule(module.rrule.HOURLY, count=1000, dtstart=START)
    one_month = module.relativedelta.relativedelta(months=1)
    return {
        "parse_iso": lambda: module.parser.parse("2024-03-15T14:30:45.123456+02:00"),
        "parse_rfc2822": lambda: module.parser.parse("Thu, 25 Sep 2003 10:49:41 -0300"),
        "parse_words": lambda: module.parser.parse("Friday, 15 March 2024 at 2:30:45 PM"),
        "parse_fuzzy": lambda: module.parser.parse("Today is January 1, 2047 at 8:21:00AM in the morning", fuzzy=True),
        "isoparse": lambda: module.parser.isoparse("2024-03-15T14:30:45.123456+02:00"),
        "rrule_weekly_100": lambda: list(weekly),
        "rrule_last_friday_100": lambda: list(last_friday),
        "rrule_hourly_1000": lambda: list(hourly),
        "relativedelta_add": lambda: D1 + one_month,
        "relativedelta_diff": lambda: module.relativedelta.relativedelta(D1, D2),
    }


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize(
    "op",
    [
        "parse_iso",
        "parse_rfc2822",
        "parse_words",
        "parse_fuzzy",
        "isoparse",
        "rrule_weekly_100",
        "rrule_last_friday_100",
        "rrule_hourly_1000",
        "relativedelta_add",
        "relativedelta_diff",
    ],
)
def test_bench(benchmark, original, which, op):
    module = port if which == "port" else original
    benchmark(cases(module)[op])
