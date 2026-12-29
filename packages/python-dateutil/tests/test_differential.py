"""Differential tests comparing oxiport_dateutil against python-dateutil."""

import datetime
import random

import pytest

import oxiport_dateutil as port


def _err(exc):
    return type(exc).__name__, str(exc)


def _norm_tz(tzobj):
    if tzobj is None:
        return None
    name = type(tzobj).__name__
    if name == "tzutc":
        return ("tzutc",)
    if name == "tzoffset":
        return ("tzoffset", tzobj._name, tzobj._offset)
    return (name, tzobj.utcoffset(datetime.datetime(2020, 1, 1)))


def _norm_value(val):
    if isinstance(val, datetime.datetime):
        return (
            "datetime",
            val.year,
            val.month,
            val.day,
            val.hour,
            val.minute,
            val.second,
            val.microsecond,
            val.fold,
            _norm_tz(val.tzinfo),
        )
    if isinstance(val, datetime.date):
        return ("date", val.year, val.month, val.day)
    if isinstance(val, datetime.time):
        return ("time", val.hour, val.minute, val.second, val.microsecond, val.fold, _norm_tz(val.tzinfo))
    if isinstance(val, tuple):
        return tuple(_norm_value(x) for x in val)
    if isinstance(val, list):
        return [_norm_value(x) for x in val]
    if hasattr(val, "utcoffset"):
        return _norm_tz(val)
    return val


def _run(lib, fn):
    try:
        return ("ok", _norm_value(fn(lib)))
    except Exception as exc:
        return ("err", _err(exc))


@pytest.mark.parametrize("seed", [3, 41, 199])
def test_differential_parse(seed, original):
    rng = random.Random(seed)
    months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Sept", "Oct", "Nov", "Dec"]
    wdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    seps = ["-", "/", ".", " "]
    zones = ["", " Z", " z", " UTC", " GMT", " +0530", " -03:00", " +00:00", " GMT+3", " -0300 (BRST)"]
    default = datetime.datetime(2020, 1, 31, 12, 34, 56, fold=seed % 2)
    for _ in range(80):
        y = rng.choice([2024, 1999, 99, 31, 1, 2000])
        m = rng.randint(1, 13)
        d = rng.randint(1, 31)
        h = rng.randint(0, 24)
        mi = rng.randint(0, 59)
        s = rng.randint(0, 59)
        sep = rng.choice(seps)
        kind = rng.randrange(6)
        if kind == 0:
            text = f"{y:04d}{sep}{m:02d}{sep}{d:02d}T{h:02d}:{mi:02d}:{s:02d}{rng.choice(zones)}"
        elif kind == 1:
            text = f"{rng.choice(wdays)}, {d} {rng.choice(months)} {y} {h:02d}:{mi:02d}:{s:02d}{rng.choice(zones)}"
        elif kind == 2:
            ampm = rng.choice(["am", "pm", "a.m.", "p.m."])
            text = f"{rng.choice(months)} {d}, {y} {rng.randint(0, 12)}:{mi:02d} {ampm}"
        elif kind == 3:
            text = f"{d:02d}{sep}{m:02d}{sep}{y % 100:02d} {h}h{mi}m{s}.{rng.randint(0, 999999)}s"
        elif kind == 4:
            text = f"Meeting on {rng.choice(wdays)} {rng.choice(months)} {d} {y} at {h:02d}:{mi:02d}"
        else:
            text = f"{y:04d}{m:02d}{d:02d}T{h:02d}{mi:02d}{s:02d},{rng.randint(0, 999):03d}"
        df = rng.choice([False, True, None])
        yf = rng.choice([False, True, None])
        fwt = kind == 4 and rng.randrange(2) == 1
        fuzzy = kind == 4

        def work(lib, t=text, df=df, yf=yf, fuzzy=fuzzy, fwt=fwt):
            return lib.parser.parse(t, default=default, dayfirst=df, yearfirst=yf, fuzzy=fuzzy, fuzzy_with_tokens=fwt)

        assert _run(port, work) == _run(original, work), text


@pytest.mark.parametrize(
    "text",
    [
        "",
        "inf",
        "NaN",
        "2020-01-01\x00",
        "2016-12-21 04.2h",
        "10 h 36.5",
        "20080227T21:26:01.1234567890123456789",
        "2020-01-01 \ud800",
        "Jan of 05",
        "December.0031.30",
        "9999-12-31 Thu",
        "0001-01-01",
    ],
)
def test_differential_parse_rare(text, original):
    default = datetime.datetime(2020, 1, 31)
    assert _run(port, lambda lib: lib.parser.parse(text, default=default)) == _run(
        original, lambda lib: lib.parser.parse(text, default=default)
    )


@pytest.mark.parametrize("seed", [7, 53])
def test_differential_isoparse(seed, original):
    rng = random.Random(seed)
    tzs = ["", "Z", "z", "+00:00", "-00:00", "+05:30", "-0500", "+12", "+24:00", "-05:60"]
    seps = ["T", " ", "_", "-"]
    for _ in range(100):
        y = rng.choice([1, 2000, 2004, 2016, 2020, 2023, 9999])
        kind = rng.randrange(5)
        if kind == 0:
            dstr = f"{y:04d}-{rng.randint(1, 13):02d}-{rng.randint(1, 31):02d}"
        elif kind == 1:
            dstr = f"{y:04d}{rng.randint(1, 12):02d}{rng.randint(1, 31):02d}"
        elif kind == 2:
            dstr = f"{y:04d}-W{rng.randint(0, 54):02d}-{rng.randint(1, 8)}"
        elif kind == 3:
            dstr = f"{y:04d}-{rng.randint(0, 367):03d}"
        else:
            dstr = f"{y:04d}-{rng.randint(1, 12):02d}"
        if rng.randrange(2):
            h = rng.choice([0, 12, 23, 24])
            mi = rng.choice([0, 30, 59])
            s = rng.choice([0, 15, 59])
            frac = rng.choice(["", ".5", ",123456789", ".000"])
            full = f"{dstr}{rng.choice(seps)}{h:02d}:{mi:02d}:{s:02d}{frac}{rng.choice(tzs)}"
        else:
            full = dstr
        for val in (full, full.encode("ascii")):
            assert _run(port, lambda lib, v=val: lib.parser.isoparse(v)) == _run(
                original, lambda lib, v=val: lib.parser.isoparse(v)
            ), val


@pytest.mark.parametrize("seed", [11, 29])
def test_differential_rrule(seed, original):
    rng = random.Random(seed)
    freqs = [0, 1, 2, 3, 4, 5, 6]
    for _ in range(60):
        freq = rng.choice(freqs)
        counted = rng.randrange(2)
        dtstart = datetime.datetime(
            rng.choice([9991, 9992] if counted else [2019, 2020, 2023, 2024]),
            rng.randint(1, 12),
            rng.randint(1, 28),
            rng.randint(0, 23),
            rng.randint(0, 59),
            rng.randint(0, 59),
        )
        kwargs = {
            "dtstart": dtstart,
            "interval": rng.randint(1, 4),
            "wkst": rng.randint(0, 6),
        }
        if counted:
            kwargs["count"] = rng.randint(0, 12)
        else:
            delta_days = 400 if freq <= 1 else (40 if freq <= 3 else 2)
            kwargs["until"] = dtstart + datetime.timedelta(days=delta_days)
        if freq <= 3 and rng.randrange(3) == 0:
            kwargs["bymonth"] = rng.sample(range(1, 13), rng.randint(1, 3))
        if freq <= 1 and rng.randrange(3) == 0:
            kwargs["byweekday"] = [rng.randint(0, 6)]
        if freq == 0 and rng.randrange(4) == 0:
            kwargs["byweekno"] = rng.sample([-1, 1, 2, 20, 52, 53], rng.randint(1, 2))
        if freq <= 2 and rng.randrange(4) == 0:
            kwargs["byyearday"] = rng.sample([-366, -1, 1, 60, 365], rng.randint(1, 2))
        if freq <= 3 and rng.randrange(4) == 0:
            kwargs["bysetpos"] = rng.sample([-2, -1, 1, 2], rng.randint(1, 2))
        if freq == 0 and rng.randrange(5) == 0:
            kwargs["byeaster"] = rng.sample([-2, 0, 1, 49], rng.randint(1, 2))

        def work(lib, f=freq, kw=kwargs):
            rule = lib.rrule.rrule(f, **kw)
            items = list(rule)
            return items, rule.count()

        assert _run(port, work) == _run(original, work), (freq, kwargs)


@pytest.mark.parametrize("seed", [17, 89])
def test_differential_relativedelta(seed, original):
    rng = random.Random(seed)
    for _ in range(100):
        dt1 = datetime.datetime(
            rng.randint(1900, 2100),
            rng.randint(1, 12),
            rng.randint(1, 28),
            rng.randint(0, 23),
            rng.randint(0, 59),
            rng.randint(0, 59),
            rng.choice([0, 1, 500000, 999999]),
            fold=rng.randint(0, 1),
        )
        dt2 = datetime.datetime(
            rng.randint(1900, 2100),
            rng.randint(1, 12),
            rng.randint(1, 28),
            rng.randint(0, 23),
            rng.randint(0, 59),
            rng.randint(0, 59),
            rng.choice([0, 1, 500000, 999999]),
            fold=rng.randint(0, 1),
        )

        def diff_work(lib, a=dt1, b=dt2):
            rd = lib.relativedelta.relativedelta(a, b)
            return list(vars(rd).items())

        def diff_date_work(lib, a=dt1, b=dt2):
            return list(vars(lib.relativedelta.relativedelta(a.date(), b.date())).items())

        assert _run(port, diff_work) == _run(original, diff_work)
        assert _run(port, diff_date_work) == _run(original, diff_date_work)

        rd_kw = {
            "years": rng.randint(-5, 5),
            "months": rng.randint(-18, 18),
            "days": rng.randint(-40, 40),
            "leapdays": rng.choice([0, -1, 1]),
            "hours": rng.randint(-30, 30),
            "minutes": rng.randint(-90, 90),
            "seconds": rng.randint(-90, 90),
            "microseconds": rng.randint(-2000000, 2000000),
            "day": rng.choice([None, 0, 1, 15, 31]),
        }
        wd_arg = rng.choice([None, (0, 1), (4, -1), (6, 2)])

        def add_work(lib, base=dt1, kw=rd_kw, wd=wd_arg):
            full = dict(kw)
            if wd is not None:
                full["weekday"] = lib.relativedelta.weekdays[wd[0]](wd[1])
            return base + lib.relativedelta.relativedelta(**full)

        assert _run(port, add_work) == _run(original, add_work)
