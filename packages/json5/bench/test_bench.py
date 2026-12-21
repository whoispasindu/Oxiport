"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import contextlib
import json
import subprocess
import sys
from collections import OrderedDict
from datetime import datetime
from typing import Any

import pytest

import oxiport_json5

original = pytest.importorskip("json5")

MODULES = {"original": original, "port": oxiport_json5}

CONFIG_TEXT = """\
// Application configuration
{
  name: 'oxiport-demo',
  version: 2,
  debug: false,
  /* Network settings */
  host: "127.0.0.1",
  port: 8080,
  timeout: 30.5,
  flags: 0x0f,
  origins: [
    'https://example.com',
    'https://api.example.com',
  ],
  database: {
    url: "postgres://localhost/app",
    poolSize: 16,
    ssl: true,
    retry: null,
  },
  logging: {
    level: 'info',
    format: "json",
    file: null,
  },
}
"""
CONFIG = oxiport_json5.loads(CONFIG_TEXT)
BROKEN_CONFIG = CONFIG_TEXT.replace("file: null,", "file: ,")

RECORDS = [
    {
        "id": i,
        "name": f"record-{i:04d}",
        "active": i % 2 == 0,
        "score": round((i * 1.37) % 100, 2),
        "tags": ["alpha", "beta", f"g{i % 5}"],
        "meta": {"group": i % 10, "region": "us-east-1" if i % 2 == 0 else "eu-west-1"},
    }
    for i in range(212)
]
RECORDS_JSON = json.dumps(RECORDS)

LONG_STRINGS_JSON = json.dumps([f"item-{i:03d}-" + ("abcdefghij" * 30) for i in range(80)])
NUMBERS_JSON = json.dumps([i if i % 3 else round(i * 0.125, 3) for i in range(1000)])

QUOTE_DATA = [
    f"entry {i}: \"double\" and 'single' quotes, plain text here" if i % 2 else f"simple string {i} without escapes"
    for i in range(100)
]

DATETIME_RECORDS = [
    {"id": i, "created": datetime(2026, 1, (i % 28) + 1, i % 24, i % 60, 0), "label": f"evt-{i}"} for i in range(100)
]

ORDERED_DATA = OrderedDict(
    (f"k{i:03d}", OrderedDict((("a", i), ("b", f"val-{i}"), ("c", i % 2 == 0)))) for i in range(200)
)


@pytest.fixture(params=MODULES)
def library(request: pytest.FixtureRequest) -> Any:
    return MODULES[request.param]


def test_read_config(benchmark: Any, library: Any) -> None:
    benchmark.group = "read a small commented config"
    benchmark(library.loads, CONFIG_TEXT)


def test_read_records(benchmark: Any, library: Any) -> None:
    benchmark.group = "read 30 KB of records"
    benchmark(library.loads, RECORDS_JSON)


def test_read_long_strings(benchmark: Any, library: Any) -> None:
    benchmark.group = "read mostly long strings"
    benchmark(library.loads, LONG_STRINGS_JSON)


def test_read_numbers(benchmark: Any, library: Any) -> None:
    benchmark.group = "read 1000 numbers"
    benchmark(library.loads, NUMBERS_JSON)


def test_find_error(benchmark: Any, library: Any) -> None:
    benchmark.group = "find error in a broken config"

    def run() -> None:
        with contextlib.suppress(ValueError):
            library.loads(BROKEN_CONFIG)

    benchmark(run)


def test_write_config(benchmark: Any, library: Any) -> None:
    benchmark.group = "write config with indent=2"
    benchmark(library.dumps, CONFIG, indent=2)


def test_write_records(benchmark: Any, library: Any) -> None:
    benchmark.group = "write 30 KB of records"
    benchmark(library.dumps, RECORDS)


def test_write_prefer_single(benchmark: Any, library: Any) -> None:
    benchmark.group = "write with quote_style PREFER_SINGLE"
    style = library.QuoteStyle.PREFER_SINGLE
    benchmark(library.dumps, QUOTE_DATA, quote_style=style)


def test_write_datetime(benchmark: Any, library: Any) -> None:
    benchmark.group = "write records with datetime via default=str"
    benchmark(library.dumps, DATETIME_RECORDS, default=str)


def test_write_ordered_dicts(benchmark: Any, library: Any) -> None:
    benchmark.group = "write OrderedDict of 200 OrderedDicts"
    benchmark(library.dumps, ORDERED_DATA)


def test_write_number(benchmark: Any, library: Any) -> None:
    benchmark.group = "write one number"
    benchmark(library.dumps, 42)


def test_process(benchmark: Any, library: Any) -> None:
    benchmark.group = "start Python and read the config"
    code = f"import {library.__name__} as j; j.loads({CONFIG_TEXT!r})"
    command = [sys.executable, "-c", code]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=15, warmup_rounds=1)
