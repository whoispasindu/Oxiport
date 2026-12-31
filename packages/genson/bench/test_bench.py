"""Benchmarks for schema inference, serialization, and seed schemas."""

import pytest

import oxiport_genson as port


def infer(module, value):
    builder = module.SchemaBuilder()
    builder.add_object(value)
    return builder.to_schema()


def infer_records(module, rows):
    builder = module.SchemaBuilder()
    for row in rows:
        builder.add_object(row)
    return builder.to_schema()


def seed(module, schema):
    builder = module.SchemaBuilder()
    builder.add_schema(schema)
    return builder


def calls(module):
    rows = [{"id": index, "active": True, "tags": ["sample", "record"], "score": 1.25} for index in range(500)]
    fields = {f"field{index}": index for index in range(100)}
    response = {
        "data": {
            "account": {
                "groups": [
                    {
                        "id": index,
                        "resources": {
                            "nodes": [
                                {"id": item, "meta": {"name": "example", "flags": [True, False], "ratio": 1.25}}
                                for item in range(6)
                            ],
                        },
                    }
                    for index in range(20)
                ],
            },
        },
    }
    large = {f"section{index}": fields for index in range(20)}
    builder = module.SchemaBuilder()
    builder.add_object(large)
    schema = builder.to_schema()
    return {
        "small": lambda: infer(module, {"name": "hello", "active": True}),
        "list_500": lambda: infer(module, rows),
        "records_500": lambda: infer_records(module, rows),
        "api_response": lambda: infer(module, response),
        "fields_100": lambda: infer(module, fields),
        "to_schema": builder.to_schema,
        "add_schema": lambda: seed(module, schema),
    }


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize(
    "op", ["small", "list_500", "records_500", "api_response", "fields_100", "to_schema", "add_schema"]
)
def test_bench(benchmark, which, op):
    module = port if which == "port" else pytest.importorskip("genson")
    benchmark(calls(module)[op])
