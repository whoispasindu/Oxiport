"""Exercise the native Rust paths and the original Python fallbacks."""

import datetime
import importlib
import subprocess
import sys
from io import BytesIO, StringIO

import pytest

import oxiport_dateutil as port
from oxiport_dateutil import _fast, parser, relativedelta, rrule, tz
from oxiport_dateutil.parser import _parser

isoparser = importlib.import_module("oxiport_dateutil.parser.isoparser")


def test_versions_and_metadata():
    assert port.__version__ == "4.0.0"
    assert port.__oxiport_version__ == "0.1.0"
    assert isoparser.isoparser.isoparse.__name__ == "isoparse"
    assert isoparser.isoparser.parse_isodate.__name__ == "parse_isodate"
    assert isoparser.isoparser.parse_isotime.__name__ == "parse_isotime"
    assert isoparser.isoparser.parse_tzstr.__name__ == "parse_tzstr"
    assert hasattr(isoparser.isoparser.isoparse, "__wrapped__")
    assert isoparser.isoparser.isoparse.__doc__ is not None


def test_parse_native_and_result_slots():
    default = datetime.datetime(2003, 9, 25)
    made = _fast.parsing.parse(_parser.DEFAULTPARSER, "Thu, 25 Sep 2003 10:49:41 -0300", default, {})
    assert made is not None
    ret, res, skipped = made
    assert ret == datetime.datetime(2003, 9, 25, 10, 49, 41)
    assert skipped is None
    assert type(res) is _parser.parser._result
    assert (res.year, res.month, res.day, res.weekday) == (2003, 9, 25, 3)
    assert (res.hour, res.minute, res.second, res.microsecond) == (10, 49, 41, 0)
    assert res.tzoffset == -10800
    assert res.any_unused_tokens is None
    assert res.century_specified is True

    dt, tokens = parser.parse("Today is January 1, 2047 at 8:21:00AM", fuzzy_with_tokens=True)
    assert dt == datetime.datetime(2047, 1, 1, 8, 21)
    assert tokens == ("Today is ", " ", " ", "at ")


def test_parse_fold_and_weekday_shift():
    folded = datetime.datetime(2020, 11, 1, 1, 30, fold=1)
    assert parser.parse("2020-11-01", default=folded).fold == 1
    assert parser.parse("Wed", default=folded) == datetime.datetime(2020, 11, 4, 1, 30)
    assert parser.parse("Wed", default=folded).fold == 0


def test_parse_declines_unusual_inputs_cleanly():
    default = datetime.datetime(2003, 9, 25)
    p = _parser.DEFAULTPARSER
    assert _fast.parsing.parse(p, b"2020-01-01", default, {}) is None
    assert _fast.parsing.parse(p, StringIO("2020-01-01"), default, {}) is None
    assert _fast.parsing.parse(p, "2020-01-01\x00", default, {}) is None
    assert _fast.parsing.parse(p, "2020-01-01 " + "a" * 1000, default, {"fuzzy": True}) is None
    assert _fast.parsing.parse(p, "2016-12-21 04.2h", default, {}) is None
    assert _fast.parsing.parse(p, "inf", default, {}) is None
    assert _fast.parsing.parse(p, "2020-01-01", default, {"unknown": True}) is None

    assert parser.parse("2016-12-21 04.2h") == datetime.datetime(2016, 12, 21, 4, 12)
    with pytest.raises(parser.ParserError):
        parser.parse("inf")
    with pytest.raises(parser.ParserError):
        parser.parse("2023-02-29")

    custom_info = parser.parserinfo()
    custom_info._months["mrz"] = 2
    assert _fast.parsing.parse(parser.parser(custom_info), "2020-01-01", default, {}) is None


def test_isoparser_native_and_fallbacks():
    ip = isoparser.DEFAULT_ISOPARSER
    assert _fast.iso.isoparse(ip, "2020-02-29T12:34:56.789Z") == datetime.datetime(
        2020, 2, 29, 12, 34, 56, 789000, tzinfo=tz.UTC
    )
    assert _fast.iso.isoparse(ip, b"2014-04-10T24:00:00.000") == datetime.datetime(2014, 4, 11, 0, 0)
    assert _fast.iso.parse_isodate(ip, "2020-W01-1") == datetime.date(2019, 12, 30)
    assert _fast.iso.parse_isodate(ip, "2016-060") == datetime.date(2016, 2, 29)
    assert _fast.iso.parse_isotime(ip, "24:00:00") == datetime.time(0, 0, 0)
    assert _fast.iso.parse_tzstr(ip, "+00:00") is tz.UTC
    assert ip.parse_tzstr("+00:00", False) == tz.tzoffset(None, 0)
    assert ip.parse_tzstr(str_in="+00:00", zero_as_utc=False) == tz.tzoffset(None, 0)
    with pytest.raises(TypeError, match="str_in"):
        ip.isoparse(dt_str="2024-01-01")

    assert _fast.iso.isoparse(ip, StringIO("2020-01-01")) is None
    assert _fast.iso.isoparse(ip, BytesIO(b"2020-01-01")) is None
    assert _fast.iso.isoparse(ip, "2020-01-01é") is None
    assert parser.isoparse(StringIO("2020-01-01")) == datetime.datetime(2020, 1, 1)
    with pytest.raises(ValueError):
        parser.isoparse("2020-01-01é")


def test_rrule_native_and_mid_iteration_fallback():
    rule = rrule.rrule(rrule.MONTHLY, count=3, byweekday=rrule.FR(-1), dtstart=datetime.datetime(2024, 1, 1, 9, 0))
    made = _fast.rules.occurrences(rule)
    assert made is not None
    items = list(made)
    assert made.finished is True
    assert made.total == 3
    assert items == [
        datetime.datetime(2024, 1, 26, 9, 0),
        datetime.datetime(2024, 2, 23, 9, 0),
        datetime.datetime(2024, 3, 29, 9, 0),
    ]
    assert rule.count() == 3

    zero = rrule.rrule(rrule.DAILY, count=0, dtstart=datetime.datetime(2024, 1, 1))
    assert list(zero) == []
    assert zero.count() == 0

    easter_rule = rrule.rrule(rrule.YEARLY, count=2, byeaster=0, dtstart=datetime.datetime(2024, 1, 1))
    assert list(easter_rule) == [datetime.datetime(2024, 3, 31), datetime.datetime(2025, 4, 20)]
    assert _fast.rules.occurrences(easter_rule) is not None

    parsed_rule = rrule.rrulestr("FREQ=DAILY;COUNT=2", dtstart=datetime.datetime(2024, 1, 1))
    assert list(parsed_rule) == [datetime.datetime(2024, 1, 1), datetime.datetime(2024, 1, 2)]
    assert _fast.rules.occurrences(parsed_rule) is not None

    bad = rrule.rrule(rrule.MINUTELY, interval=120, byhour=1, dtstart=datetime.datetime(2020, 1, 1, 0, 0))
    with pytest.raises(ValueError, match="Invalid combination of interval and byhour"):
        list(bad)

    overflow = iter(rrule.rrule(rrule.WEEKLY, dtstart=datetime.datetime(9999, 12, 29), byweekday=range(7)))
    assert [next(overflow).day for _ in range(3)] == [29, 30, 31]
    with pytest.raises(ValueError, match="10000"):
        next(overflow)


def test_relativedelta_native_and_vars_order():
    d = datetime.date(2003, 1, 31)
    rd = relativedelta.relativedelta(months=1)
    assert _fast.deltas.add(rd, d) == datetime.date(2003, 2, 28)
    assert d + rd == datetime.date(2003, 2, 28)

    with_time = relativedelta.relativedelta(months=1, hour=10)
    assert _fast.deltas.add(with_time, d) == datetime.datetime(2003, 2, 28, 10, 0)

    folded = datetime.datetime(2020, 11, 1, 1, 30, fold=1)
    shifted = folded + relativedelta.relativedelta(days=1)
    assert shifted == datetime.datetime(2020, 11, 2, 1, 30)
    assert shifted.fold == 0

    diff = relativedelta.relativedelta(
        datetime.datetime(2003, 1, 31, 23, 59, 59),
        datetime.datetime(2003, 3, 1, 0, 0, 0),
    )
    assert diff == relativedelta.relativedelta(months=-1, seconds=-1)
    assert list(vars(diff)) == [
        "years",
        "months",
        "days",
        "leapdays",
        "hours",
        "minutes",
        "seconds",
        "microseconds",
        "year",
        "month",
        "day",
        "weekday",
        "hour",
        "minute",
        "second",
        "microsecond",
        "_has_time",
    ]

    neg_us = relativedelta.relativedelta(
        datetime.datetime(2020, 1, 1, 0, 0, 0, 0),
        datetime.datetime(2020, 1, 1, 0, 0, 0, 1),
    )
    assert (neg_us.seconds, neg_us.microseconds) == (-1, 999999)


def test_guards_and_builtins(monkeypatch):
    monkeypatch.setattr("builtins._", 1, raising=False)
    default = datetime.datetime(2003, 9, 25)
    assert _fast.parsing.parse(_parser.DEFAULTPARSER, "2024-01-02", default, {}) is not None
    assert _fast.iso.isoparse(isoparser.DEFAULT_ISOPARSER, "2024-01-02") is not None
    assert _fast.rules.occurrences(rrule.rrule(rrule.DAILY, count=1, dtstart=default)) is not None
    assert _fast.deltas.add(relativedelta.relativedelta(days=1), default) is not None

    monkeypatch.setattr(_parser.parser, "__doc__", "Custom doc.")
    assert _fast.parsing.parse(_parser.DEFAULTPARSER, "2024-01-02", default, {}) is not None

    monkeypatch.setattr(_parser, "_timelex", object())
    assert _fast.parsing.parse(_parser.DEFAULTPARSER, "2024-01-02", default, {}) is None

    monkeypatch.setattr(isoparser.isoparser, "_parse_isodate", lambda self, s: ([1999, 1, 1], len(s)))
    assert parser.isoparse("2024-01-02") == datetime.datetime(1999, 1, 1)


def test_replaced_datetime_class_disables_native(monkeypatch):
    class FakeDatetime(datetime.datetime):
        pass

    default = datetime.datetime(2024, 1, 1)
    monkeypatch.setattr(datetime, "datetime", FakeDatetime)
    assert _fast.parsing.parse(_parser.DEFAULTPARSER, "2024-01-02", default, {}) is None
    assert _fast.rules.occurrences(rrule.rrule(rrule.DAILY, count=1, dtstart=default)) is None
    assert _fast.deltas.add(relativedelta.relativedelta(days=1), default) is None


@pytest.mark.parametrize(
    "line",
    [
        "from oxiport_dateutil import zoneinfo",
        "import oxiport_dateutil.zoneinfo",
        "import oxiport_dateutil; oxiport_dateutil.zoneinfo",
        "from oxiport_dateutil.zoneinfo import rebuild",
    ],
)
def test_zoneinfo_warning_names_the_importing_code(line):
    done = subprocess.run([sys.executable, "-W", "always", "-c", line], capture_output=True, text=True, check=True)
    assert done.stderr.startswith("<string>:1: DeprecationWarning")


def test_weekday_far_outside_a_month_raises_the_original_error():
    rule = rrule.rrule(rrule.MONTHLY, dtstart=datetime.datetime(9990, 1, 1), byweekday=rrule.MO(53))
    with pytest.raises(IndexError):
        list(rule)
