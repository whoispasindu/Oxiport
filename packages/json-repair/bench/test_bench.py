"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import io
import json
import subprocess
import sys

import pytest

import oxiport_json_repair

original = pytest.importorskip("json_repair")

ROWS = [
    {
        "id": i,
        "name": f"Item number {i}",
        "tags": ["red", "green"],
        "price": i * 1.5,
        "ok": True,
        "note": "some text with, commas",
    }
    for i in range(100)
]
VALID = json.dumps(ROWS)
SCHEMA = {
    "type": "array",
    "items": {"type": "object", "properties": {"id": {"type": "integer"}, "price": {"type": "number"}}},
}
TEXTS = {
    "missing quotes and commas": VALID.replace('"ok"', "ok").replace(', "note"', ' "note"'),
    "single quotes": VALID.replace('"', "'"),
    "no quotes": json.dumps(ROWS[:30]).replace('"', ""),
    "cut off": VALID[:-300],
    "chat answer": f"Sure! Here it is:\n```json\n{json.dumps(ROWS[:30])[:-2]}\n```\nHope that helps",
    "short": '{"name": "Ann", "age": 31, "tags": ["a", "b",], }',
}


@pytest.fixture(params=[original, oxiport_json_repair], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("name", TEXTS)
def test_loads(benchmark, module, name):
    benchmark(module.loads, TEXTS[name])


def test_repair_json(benchmark, module):
    benchmark(module.repair_json, TEXTS["missing quotes and commas"])


def test_repair_json_with_a_log(benchmark, module):
    benchmark(module.repair_json, TEXTS["missing quotes and commas"], logging=True)


def test_load(benchmark, module):
    benchmark(lambda: module.load(io.StringIO(TEXTS["missing quotes and commas"])))


def test_loads_valid(benchmark, module):
    benchmark(module.loads, VALID)


def test_repair_json_valid(benchmark, module):
    benchmark(module.repair_json, VALID)


def test_loads_with_a_schema(benchmark, module):
    pytest.importorskip("jsonschema")
    benchmark(module.loads, TEXTS["missing quotes and commas"], schema=SCHEMA)


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)
