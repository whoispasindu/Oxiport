"""Exercise the native paths and the original Python fallback."""

import copy
import datetime
import pickle
import sys
import zoneinfo

import dateutil.tz
import pytest
import pytz

import oxiport_croniter as port
from oxiport_croniter import _fast, cron_m


def test_version_and_python_objects():
    assert port.__oxiport_version__ == "0.1.0"
    assert not hasattr(port, "__version__")
    itr = port.croniter("*/5 * * * *", datetime.datetime(2024, 1, 15, 10, 3))
    assert list(vars(itr)) == [
        "_ret_type",
        "_day_or",
        "_implement_cron_bug",
        "second_at_beginning",
        "_expand_from_start_time",
        "_max_years_btw_matches_explicitly_set",
        "_max_years_between_matches",
        "tzinfo",
        "start_time",
        "dst_start_time",
        "cur",
        "expanded",
        "nth_weekday_of_month",
        "expressions",
        "nearest_weekday",
        "fields",
        "_is_prev",
    ]
    assert port.croniter.__module__ == "oxiport_croniter.croniter"
    for copied in (copy.copy(itr), copy.deepcopy(itr), pickle.loads(pickle.dumps(itr))):
        assert copied.get_next(datetime.datetime) == datetime.datetime(2024, 1, 15, 10, 5)


def test_expand_native_cases():
    exp, nth, exprs, nearest = _fast.library.expand(port.croniter, "*/15 0-5,10 * * mon-fri", None, False, None, False)
    assert exp == [[0, 15, 30, 45], [0, 1, 2, 3, 4, 5, 10], ["*"], ["*"], [1, 2, 3, 4, 5]]
    assert nth == {}
    assert exprs == ["*/15", "0-5,10", "*", "*", "mon-fri"]
    assert nearest == set()

    exp2, _, exprs2, _ = _fast.library.expand(port.croniter, "@DAILY", None, True, None, False)
    assert exp2 == [[0], [0], ["*"], ["*"], ["*"]]
    assert exprs2 == ["0", "0", "*", "*", "*"]

    exp3, _, exprs3, _ = _fast.library.expand(port.croniter, "59/15 1-1 31-l 4-1/3 0-7", None, False, None, False)
    assert exp3 == [[59], ["*"], [31], [1, 4, 7, 10], [0, 1, 2, 3, 4, 5, 6]]
    assert exprs3 == ["59/15", "1-1", "31-l", "4-1/3", "0-7"]

    exp4, _, exprs4, _ = _fast.library.expand(port.croniter, "0 0 1-31 * ?", None, False, None, False)
    assert exp4[2] == list(range(1, 32))
    assert exp4[4] == ["*"]
    assert exprs4[4] == "?"

    exp5, _, exprs5, _ = _fast.library.expand(port.croniter, "10 0 0 * * * 2026-2026", None, True, None, False)
    assert exp5[5] == [10]
    assert exp5[6] == [2026]
    assert exprs5 == ["0", "0", "*", "*", "*", "10", "2026-2026"]

    first = _fast.library.expand(port.croniter, "0 0 * * *", None, False, None, False)
    second = _fast.library.expand(port.croniter, "0 0 * * *", None, False, None, False)
    assert first[0] is not second[0]
    assert first[1] is not second[1]
    assert first[2] is not second[2]
    assert first[3] is not second[3]


@pytest.mark.parametrize(
    ("expr", "hash_id", "from_ts", "strict"),
    [
        ("0 0 * * 1#2", None, None, False),
        ("0 0 15w * *", None, None, False),
        ("H * * * *", b"abc", None, False),
        ("R * * * *", None, None, False),
        ("0 0 1 * *", None, 1700000000.0, False),
        ("0 0 1 * *", None, None, True),
        ("*,0 * * * *", None, None, False),
        ("0/2/3 * * * *", None, None, False),
        ("0 0 * * " + "0" * 1000, None, None, False),
        ("٥ * * * *", None, None, False),
        ("1000000000 * * * *", None, None, False),
        ("0 0 1 1 * 0 2026-2025", None, None, False),
    ],
)
def test_expand_declines_unusual_and_special(expr, hash_id, from_ts, strict):
    assert _fast.library.expand(port.croniter, expr, hash_id, False, from_ts, strict) is None


def test_following_native_naive_and_fixed_zones():
    base = datetime.datetime(2024, 1, 15, 10, 3)
    itr = port.croniter("*/5 * * * *", base)
    dt, ts = _fast.library.following(itr, False, datetime.datetime)
    assert dt == datetime.datetime(2024, 1, 15, 10, 5)
    assert ts == port.datetime_to_timestamp(dt)

    none_dt, ts2 = _fast.library.following(itr, False, float)
    assert none_dt is None
    assert ts2 == ts

    tz = datetime.timezone(datetime.timedelta(hours=5, minutes=30))
    aware = datetime.datetime(2024, 1, 15, 10, 3, tzinfo=tz)
    itr_tz = port.croniter("*/5 * * * *", aware)
    prev_dt, prev_ts = _fast.library.following(itr_tz, True, datetime.datetime)
    assert prev_dt == datetime.datetime(2024, 1, 15, 10, 0, tzinfo=tz, fold=1)
    assert prev_dt.fold == 1
    assert prev_ts == port.datetime_to_timestamp(prev_dt)

    itr_utc = port.croniter("0 9 * * mon-fri", datetime.datetime(2024, 1, 15, 8, 0, tzinfo=dateutil.tz.tzutc()))
    got_dt, _ = _fast.library.following(itr_utc, False, datetime.datetime)
    assert got_dt == datetime.datetime(2024, 1, 15, 9, 0, tzinfo=dateutil.tz.tzutc())


def test_following_native_special_schedules():
    itr_union = port.croniter("0 0 13 * fri", datetime.datetime(2024, 9, 1))
    assert itr_union.get_next(datetime.datetime) == datetime.datetime(2024, 9, 6)
    assert itr_union.get_next(datetime.datetime) == datetime.datetime(2024, 9, 13)

    itr_nth = port.croniter("0 9 * * fri#2", datetime.datetime(2024, 1, 1))
    assert _fast.library.following(itr_nth, False, datetime.datetime)[0] == datetime.datetime(2024, 1, 12, 9, 0)

    itr_w = port.croniter("0 9 15W * *", datetime.datetime(2024, 6, 1))
    assert _fast.library.following(itr_w, False, datetime.datetime)[0] == datetime.datetime(2024, 6, 14, 9, 0)

    itr_last = port.croniter("0 0 L * *", datetime.datetime(2024, 2, 1))
    assert _fast.library.following(itr_last, False, datetime.datetime)[0] == datetime.datetime(2024, 2, 29, 0, 0)


def test_zoneinfo_fast_path_and_dst_decline():
    tz = zoneinfo.ZoneInfo("America/New_York")
    quiet = port.croniter("*/15 * * * *", datetime.datetime(2024, 1, 15, 10, 3, tzinfo=tz))
    got, _ = _fast.library.following(quiet, False, datetime.datetime)
    assert got == datetime.datetime(2024, 1, 15, 10, 15, tzinfo=tz)

    before_gap = port.croniter("30 2 * * *", datetime.datetime(2024, 3, 10, 1, 30, tzinfo=tz))
    assert _fast.library.following(before_gap, False, datetime.datetime) is None
    assert before_gap.get_next(datetime.datetime).isoformat() == "2024-03-10T03:00:00-04:00"


def test_pytz_and_dateutil_use_inner_search_hook():
    tz = pytz.timezone("America/New_York")
    itr = port.croniter("0 9 * * mon-fri", tz.localize(datetime.datetime(2024, 1, 15, 8, 0)))
    assert _fast.library.following(itr, False, datetime.datetime) is None
    found = _fast.library.search(itr, datetime.datetime(2024, 1, 15, 8, 1), itr.expanded, {}, False)
    assert found == datetime.datetime(2024, 1, 15, 9, 0)
    assert itr.get_next(datetime.datetime).isoformat() == "2024-01-15T09:00:00-05:00"

    du_tz = dateutil.tz.gettz("Europe/London")
    itr2 = port.croniter("0 9 * * *", datetime.datetime(2024, 1, 15, 8, 0, tzinfo=du_tz))
    assert _fast.library.following(itr2, False, datetime.datetime) is None
    assert itr2.get_next(datetime.datetime).isoformat() == "2024-01-15T09:00:00+00:00"


def test_guards_and_mutated_state(monkeypatch):
    monkeypatch.setattr("builtins._", 1, raising=False)
    monkeypatch.setattr(port.croniter, "__doc__", "updated")
    assert _fast.library.expand(port.croniter, "*/5 * * * *", None, False, None, False) is not None

    with monkeypatch.context() as mp:
        mp.setitem(port.croniter.ALPHACONV[3], "jan", 2)
        assert _fast.library.expand(port.croniter, "0 0 1 jan *", None, False, None, False) is None
        assert port.croniter.expand("0 0 1 jan *")[0][3] == [2]

    with monkeypatch.context() as mp:
        mp.setattr(cron_m, "OVERFLOW32B_MODE", True)
        itr = port.croniter("*/5 * * * *", datetime.datetime(2024, 1, 15, 10, 3))
        assert _fast.library.following(itr, False, datetime.datetime) is None
        assert itr.get_next(datetime.datetime) == datetime.datetime(2024, 1, 15, 10, 5)

    with monkeypatch.context() as mp:

        class FakeDatetime(datetime.datetime):
            pass

        mp.setattr(datetime, "datetime", FakeDatetime)
        itr = port.croniter("*/5 * * * *", 1705312980.0)
        assert _fast.library.following(itr, False, float) is None

    itr = port.croniter("*/5 * * * *", datetime.datetime(2024, 1, 15, 10, 3))
    called = []
    orig_calc = itr._calc

    def spy(*args, **kwargs):
        called.append(True)
        return orig_calc(*args, **kwargs)

    itr._calc = spy
    assert _fast.library.following(itr, False, datetime.datetime) is None
    assert itr.get_next(datetime.datetime) == datetime.datetime(2024, 1, 15, 10, 5)
    assert called == [True]


def test_subclasses_and_exact_types():
    class SubCron(port.croniter):
        pass

    class SubStr(str):
        pass

    assert _fast.library.expand(SubCron, "*/5 * * * *", None, False, None, False) is None
    assert _fast.library.expand(port.croniter, SubStr("*/5 * * * *"), None, False, None, False) is None
    sub = SubCron("*/5 * * * *", datetime.datetime(2024, 1, 15, 10, 3))
    assert _fast.library.following(sub, False, datetime.datetime) is None
    assert sub.get_next(datetime.datetime) == datetime.datetime(2024, 1, 15, 10, 5)

    itr = port.croniter("*/5 * * * *", 1705312980)
    itr.cur = True
    assert _fast.library.following(itr, False, float) is None

    itr2 = port.croniter("0 0 * * *", datetime.datetime(9999, 12, 31, 23, 59))
    assert _fast.library.following(itr2, False, datetime.datetime) is None
    with pytest.raises(OSError if sys.platform == "win32" else port.CroniterBadDateError):
        itr2.get_next(datetime.datetime)
