"""Benchmarks for parsing, validation, matching, iteration, and ranges."""

import zoneinfo
from datetime import datetime, timezone

import pytest

import oxiport_croniter as port

BASE_NAIVE = datetime(2024, 1, 15, 10, 3)
BASE_UTC = datetime(2024, 1, 15, 10, 3, tzinfo=timezone.utc)
BASE_ZI = datetime(2024, 1, 15, 10, 3, tzinfo=zoneinfo.ZoneInfo("America/New_York"))
RANGE_START = datetime(2024, 1, 1, 0, 0)
RANGE_STOP = datetime(2024, 2, 1, 0, 0)

COMPLEX_EXPR = "0,15,30,45 8-17/2 1-15,L jan-dec/2 mon-fri 0-59/10"


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("croniter")


def run_next_100(module, expr, base):
    itr = module.croniter(expr, base)
    for _ in range(100):
        itr.get_next(datetime)


def make_ops(module):
    return {
        "init_every_5m": lambda: module.croniter("*/5 * * * *", BASE_NAIVE),
        "init_complex": lambda: module.croniter(COMPLEX_EXPR, BASE_NAIVE),
        "is_valid": lambda: module.croniter.is_valid(COMPLEX_EXPR),
        "match": lambda: module.croniter.match("*/5 9-17 * * mon-fri", BASE_NAIVE),
        "next100_5m_naive": lambda: run_next_100(module, "*/5 * * * *", BASE_NAIVE),
        "next100_weekdays_9_naive": lambda: run_next_100(module, "0 9 * * mon-fri", BASE_NAIVE),
        "next100_13th_or_fri_naive": lambda: run_next_100(module, "0 0 13 * fri", BASE_NAIVE),
        "next100_2nd_fri_naive": lambda: run_next_100(module, "0 0 * * fri#2", BASE_NAIVE),
        "next100_5m_utc": lambda: run_next_100(module, "*/5 * * * *", BASE_UTC),
        "next100_weekdays_9_utc": lambda: run_next_100(module, "0 9 * * mon-fri", BASE_UTC),
        "next100_13th_or_fri_utc": lambda: run_next_100(module, "0 0 13 * fri", BASE_UTC),
        "next100_2nd_fri_utc": lambda: run_next_100(module, "0 0 * * fri#2", BASE_UTC),
        "next100_5m_zoneinfo": lambda: run_next_100(module, "*/5 * * * *", BASE_ZI),
        "next100_weekdays_9_zoneinfo": lambda: run_next_100(module, "0 9 * * mon-fri", BASE_ZI),
        "next100_13th_or_fri_zoneinfo": lambda: run_next_100(module, "0 0 13 * fri", BASE_ZI),
        "next100_2nd_fri_zoneinfo": lambda: run_next_100(module, "0 0 * * fri#2", BASE_ZI),
        "range_month_hours": lambda: list(module.croniter_range(RANGE_START, RANGE_STOP, "0 * * * *")),
    }


OPS = list(make_ops(port))


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize("op", OPS)
def test_bench(benchmark, original, which, op):
    module = port if which == "port" else original
    benchmark(make_ops(module)[op])
