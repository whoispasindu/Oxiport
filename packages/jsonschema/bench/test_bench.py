"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_jsonschema

original = pytest.importorskip("jsonschema")

ORDER = {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "type": "object",
    "properties": {
        "id": {"type": "integer", "minimum": 1},
        "customer": {"$ref": "#/$defs/customer"},
        "lines": {"type": "array", "minItems": 1, "items": {"$ref": "#/$defs/line"}},
        "status": {"enum": ["new", "paid", "sent"]},
        "note": {"anyOf": [{"type": "null"}, {"type": "string", "maxLength": 200}]},
    },
    "required": ["id", "customer", "lines", "status"],
    "additionalProperties": False,
    "$defs": {
        "customer": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "minLength": 1},
                "email": {"type": "string", "pattern": "^[^@]+@[^@]+$"},
                "tags": {"type": "array", "items": {"type": "string"}, "uniqueItems": True},
            },
            "required": ["name", "email"],
        },
        "line": {
            "type": "object",
            "properties": {
                "sku": {"type": "string", "pattern": "^[A-Z]{3}-[0-9]+$"},
                "count": {"type": "integer", "exclusiveMinimum": 0},
                "price": {"type": "number", "minimum": 0},
            },
            "required": ["sku", "count", "price"],
            "additionalProperties": False,
        },
    },
}


def make_order(number: int, lines: int) -> dict:
    return {
        "id": number,
        "customer": {"name": "Ann", "email": "ann@example.com", "tags": ["a", "b"]},
        "lines": [{"sku": f"ABC-{index}", "count": 2, "price": 9.5} for index in range(lines)],
        "status": "paid",
        "note": None,
    }


SMALL, LARGE, WRONG = make_order(1, 3), make_order(1, 1000), make_order(1, 1000)
WRONG["lines"][500]["count"] = 0
UNEVALUATED = {"allOf": [ORDER["$defs"]["line"] | {"additionalProperties": True}], "unevaluatedProperties": False}


@pytest.fixture(params=[original, oxiport_jsonschema], ids=["original", "port"])
def module(request):
    return request.param


@pytest.mark.parametrize(("name", "data"), [("small", SMALL), ("large", LARGE)])
def test_is_valid(benchmark, module, name, data):
    validator = module.Draft202012Validator(ORDER)
    assert benchmark(lambda: validator.is_valid(data))


def test_one_number(benchmark, module):
    validator = module.Draft202012Validator({"type": "integer"})

    def check():
        for number in range(100):
            validator.is_valid(number)

    benchmark(check)


def test_errors_small(benchmark, module):
    validator = module.Draft202012Validator(ORDER)
    data = {**SMALL, "status": "lost", "id": 0}
    assert len(benchmark(lambda: list(validator.iter_errors(data)))) == 2


def test_errors_large(benchmark, module):
    validator = module.Draft202012Validator(ORDER)
    assert len(benchmark(lambda: list(validator.iter_errors(WRONG)))) == 1


def test_validate(benchmark, module):
    benchmark(lambda: module.validate(SMALL, ORDER))


@pytest.mark.parametrize("draft", ["Draft7Validator", "Draft202012Validator"])
def test_check_schema(benchmark, module, draft):
    schema = {key: value for key, value in ORDER.items() if key != "$schema"}
    benchmark(lambda: getattr(module, draft).check_schema(schema))


def test_new_validator(benchmark, module):
    benchmark(lambda: module.Draft202012Validator(ORDER).is_valid(SMALL))


def test_formats(benchmark, module):
    checker = module.FormatChecker()
    schema = {"items": {"properties": {"day": {"format": "date"}, "email": {"format": "email"}}}}
    validator = module.Draft202012Validator(schema, format_checker=checker)
    data = [{"day": "2024-02-29", "email": "a@example.com"}] * 200
    assert benchmark(lambda: validator.is_valid(data))


def test_unevaluated(benchmark, module):
    validator = module.Draft202012Validator({"items": UNEVALUATED})
    assert benchmark(lambda: validator.is_valid(LARGE["lines"][:200]))


def test_own_keyword(benchmark, module):
    cls = module.validators.extend(module.Draft202012Validator, {"note": lambda *arguments: None})
    validator = cls({**ORDER, "note": "mine"})
    assert benchmark(lambda: validator.is_valid(LARGE))


@pytest.mark.parametrize("name", ["original", "port"])
def test_import(benchmark, name):
    library = "jsonschema" if name == "original" else "oxiport_jsonschema"
    command = [sys.executable, "-c", f"import {library}"]
    benchmark.pedantic(lambda: subprocess.run(command, check=True), rounds=10, warmup_rounds=1)
