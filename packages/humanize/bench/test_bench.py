"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import datetime as dt
import subprocess
import sys

import pytest

import oxiport_humanize

original = pytest.importorskip("humanize")

NOW = dt.datetime.now()
TODAY = dt.date.today()
SPANS = [dt.timedelta(days=i % 900, seconds=i * 977 % 86400, microseconds=i * 1000) for i in range(1000)]
NUMBERS = [i * 7919 + 1000 for i in range(1000)]
FLOATS = [i * 97.35 for i in range(1000)]
CASES = {
    "precisedelta": SPANS,
    "fractional": FLOATS,
    "naturaltime": [NOW - span for span in SPANS],
    "naturaldelta": SPANS,
    "metric": FLOATS,
    "scientific": FLOATS,
    "naturalsize": NUMBERS,
    "intword": NUMBERS,
    "intcomma": NUMBERS,
    "ordinal": NUMBERS,
    "apnumber": [i % 12 for i in range(1000)],
    "naturaldate": [TODAY - dt.timedelta(i) for i in range(1000)],
    "clamp": FLOATS,
}


@pytest.fixture(params=[original, oxiport_humanize], ids=["original", "port"])
def module(request):
    yield request.param
    request.param.deactivate()


def call_each(function, values):
    for value in values:
        function(value)


@pytest.mark.parametrize("name", CASES)
def test_calls(benchmark, module, name):
    benchmark(call_each, getattr(module, name), CASES[name])


@pytest.mark.parametrize("name", ["precisedelta", "naturaltime", "naturalsize", "intcomma"])
def test_calls_in_french(benchmark, module, name):
    module.activate("fr_FR")
    benchmark(call_each, getattr(module, name), CASES[name])


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)
