"""Compare oxiport_croniter against upstream croniter across random and rare inputs."""

import datetime
import random
import zoneinfo

import dateutil.tz
import pytest
import pytz

import oxiport_croniter as port

MONTH_NAMES = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
DOW_NAMES = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"]
RANGES = ((0, 59), (0, 23), (1, 31), (1, 12), (0, 6), (0, 59), (1970, 2099))


def err_shape(exc):
    return type(exc).__name__, str(exc)


def run_expand(lib, expr, second_at_beginning, strict):
    try:
        return ("ok", lib.croniter.expand(expr, second_at_beginning=second_at_beginning, strict=strict))
    except Exception as exc:
        return ("err", err_shape(exc))


def run_steps(lib, expr, start, steps, is_prev, ret_type, day_or=True, cron_bug=False):
    try:
        itr = lib.croniter(expr, start, day_or=day_or, implement_cron_bug=cron_bug, max_years_between_matches=6)
        out = []
        for _ in range(steps):
            val = itr.get_prev(ret_type) if is_prev else itr.get_next(ret_type)
            if isinstance(val, datetime.datetime):
                out.append((val.isoformat(), val.fold, itr.cur))
            else:
                out.append((val, itr.cur))
        return ("ok", out)
    except Exception as exc:
        return ("err", err_shape(exc))


def random_field(rng, idx):
    lo, hi = RANGES[idx]
    kind = rng.randrange(10)
    if kind == 0:
        return "*"
    if kind == 1 and idx in (2, 4):
        return "?"
    if kind == 2:
        return f"*/{rng.choice([1, 2, 3, 5, 7, 15, 60])}"
    if kind == 3:
        a = rng.randint(lo, hi)
        b = rng.randint(lo, hi)
        if idx == 6 and a > b:
            a, b = b, a
        step = rng.choice([None, 1, 2, 3, 5, 10])
        return f"{a}-{b}" if step is None else f"{a}-{b}/{step}"
    if kind == 4:
        a = rng.randint(lo, hi)
        return f"{a}/{rng.choice([1, 2, 3, 5, 15])}"
    if kind == 5 and idx == 2:
        return rng.choice(["L", "l", "15W", "W1", "31-L", "28-l/2", "1,15,L"])
    if kind == 6 and idx == 3:
        a, b = rng.choice(MONTH_NAMES), rng.choice(MONTH_NAMES)
        return rng.choice([a, f"{a}-{b}", f"{a}-{b}/2", f"{a.upper()}/3"])
    if kind == 7 and idx == 4:
        a, b = rng.choice(DOW_NAMES), rng.choice(DOW_NAMES)
        return rng.choice([a, "7", "0-7", f"{a}-{b}", f"{a}#2", f"L{rng.randint(0, 6)}"])
    parts = [str(rng.randint(lo, hi)) for _ in range(rng.randint(1, 4))]
    return ",".join(parts)


@pytest.mark.parametrize("seed", [7, 42, 199])
def test_random_expand(seed, original):
    rng = random.Random(seed)
    for _ in range(80):
        ncols = rng.choice([5, 5, 6, 7])
        expr = " ".join(random_field(rng, i) for i in range(ncols))
        if rng.randrange(12) == 0:
            expr = rng.choice(["@daily", "@hourly", "@weekly", "@monthly", "@yearly", "@annually", "@midnight"])
        sab = bool(rng.randrange(2))
        strict = rng.randrange(4) == 0
        assert run_expand(port, expr, sab, strict) == run_expand(original, expr, sab, strict)
        assert port.croniter.is_valid(expr, second_at_beginning=sab, strict=strict) == original.croniter.is_valid(
            expr, second_at_beginning=sab, strict=strict
        )


@pytest.mark.parametrize("seed", [11, 88])
def test_random_iteration_naive_and_fixed(seed, original):
    rng = random.Random(seed)
    zones = [
        None,
        datetime.timezone.utc,
        datetime.timezone(datetime.timedelta(hours=5, minutes=30)),
        datetime.timezone(datetime.timedelta(hours=-4)),
        dateutil.tz.tzutc(),
    ]
    for _ in range(50):
        ncols = rng.choice([5, 5, 6])
        expr = " ".join(random_field(rng, i) for i in range(ncols))
        tz = rng.choice(zones)
        start = datetime.datetime(
            rng.randint(1999, 2028),
            rng.randint(1, 12),
            rng.randint(1, 28),
            rng.randint(0, 23),
            rng.randint(0, 59),
            rng.randint(0, 59),
            rng.choice([0, 0, 1, 500, 999999]),
            tzinfo=tz,
        )
        is_prev = bool(rng.randrange(2))
        ret_type = rng.choice([datetime.datetime, float])
        day_or = bool(rng.randrange(2))
        cron_bug = rng.randrange(4) == 0
        assert run_steps(port, expr, start, 6, is_prev, ret_type, day_or, cron_bug) == run_steps(
            original, expr, start, 6, is_prev, ret_type, day_or, cron_bug
        )


@pytest.mark.parametrize(
    ("zone_name", "start_tuple"),
    [
        ("America/New_York", (2024, 3, 10, 1, 30)),
        ("America/New_York", (2024, 11, 3, 0, 30)),
        ("Europe/Athens", (2013, 10, 27, 2, 0)),
        ("Australia/Lord_Howe", (2021, 4, 4, 1, 20)),
        ("Pacific/Chatham", (2023, 4, 2, 2, 30)),
    ],
)
@pytest.mark.parametrize("expr", ["*/30 * * * *", "0 * * * *", "15 2 * * *", "0 0 13 * fri"])
@pytest.mark.parametrize("is_prev", [False, True])
def test_dst_transitions(zone_name, start_tuple, expr, is_prev, original):
    zi_start = datetime.datetime(*start_tuple, tzinfo=zoneinfo.ZoneInfo(zone_name))
    assert run_steps(port, expr, zi_start, 8, is_prev, datetime.datetime) == run_steps(
        original, expr, zi_start, 8, is_prev, datetime.datetime
    )
    pytz_tz = pytz.timezone(zone_name)
    pytz_start = pytz_tz.localize(datetime.datetime(*start_tuple))
    assert run_steps(port, expr, pytz_start, 8, is_prev, datetime.datetime) == run_steps(
        original, expr, pytz_start, 8, is_prev, datetime.datetime
    )


@pytest.mark.parametrize(
    "expr",
    [
        "",
        "* * * *",
        "-5 * * * *",
        "*/0 * * * *",
        "0 0 0 * *",
        "0 0 31 2 *",
        "0 0 * * 5,5#3",
        "0 0 15w,16 * *",
        "0\u00a00 * * *",
        "\ud800 * * * *",
        "٥ * * * *",
        "0 0 * * *,0",
        "0 0 1 1 * 0 2026-2025",
    ],
)
def test_rare_and_invalid_expressions(expr, original):
    assert run_expand(port, expr, False, False) == run_expand(original, expr, False, False)
    assert run_expand(port, expr, False, True) == run_expand(original, expr, False, True)


def test_match_and_range_parity(original):
    start = datetime.datetime(2024, 1, 1, 0, 0)
    stop = datetime.datetime(2024, 1, 4, 0, 0)
    for expr in ("0 */6 * * *", "0 9 * * mon-fri", "0 0 13 * fri", "0 0 * * fri#1", "0 9 1W * *"):
        assert list(port.croniter_range(start, stop, expr)) == list(original.croniter_range(start, stop, expr))
        assert port.croniter.match(expr, start) == original.croniter.match(expr, start)
