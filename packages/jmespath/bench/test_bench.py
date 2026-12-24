"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_jmespath

original = pytest.importorskip("jmespath")

RESERVATIONS = {
    "reservations": [
        {
            "instances": [
                {
                    "id": f"i-{number}-{each}",
                    "state": {"name": "running" if (number + each) % 3 else "stopped"},
                    "size": (number * 7 + each) % 100,
                    "tags": [{"key": "Env", "value": "prod"}, {"key": "Name", "value": f"host{number}"}],
                }
                for each in range(4)
            ]
        }
        for number in range(250)
    ]
}
INSTANCES = [instance for reservation in RESERVATIONS["reservations"] for instance in reservation["instances"]]
CASES = {
    "filter_and_reshape": (
        "reservations[].instances[?state.name=='running'].{id: id, name: tags[?key=='Name'] | [0].value}",
        RESERVATIONS,
    ),
    "projection": ("reservations[].instances[].id", RESERVATIONS),
    "sort_by": ("sort_by(instances, &size)[-5:].id", {"instances": INSTANCES}),
    "max_by": ("max_by(instances, &size).id", {"instances": INSTANCES}),
    "sum": ("sum(numbers)", {"numbers": list(range(100_000))}),
    "small_list": ("items[*].name", {"items": [{"name": str(number)} for number in range(20)]}),
    "one_element": ("items[*].name", {"items": [{"name": "a"}]}),
    "field": ("a.b.c", {"a": {"b": {"c": 1}}}),
}
SHORT = ("small_list", "one_element", "field")


@pytest.fixture(params=[original, oxiport_jmespath], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize("name", CASES)
def test_search(benchmark, module, name):
    expression, data = CASES[name]
    compiled = module.compile(expression)

    def search():
        for _ in range(rounds):
            compiled.search(data)

    rounds = 1000 if name in SHORT else 1
    benchmark(search)


@pytest.mark.parametrize("name", ["field", "filter_and_reshape"])
def test_compile(benchmark, module, name):
    expression = CASES[name][0]

    def compile_anew():
        for _ in range(100):
            module.parser.Parser.purge()
            module.compile(expression)

    benchmark(compile_anew)


def test_import(benchmark, module):
    code = f"import {module.__name__} as library; library.search('a', {{'a': 1}})"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
