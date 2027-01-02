# oxiport-genson

A Rust-powered drop-in replacement for [GenSON](https://github.com/wolverdude/genson) 1.4.0.
It builds JSON Schemas from JSON-compatible Python values.

```sh
pip install oxiport-genson
```

```diff
-from genson import SchemaBuilder
+from oxiport_genson import SchemaBuilder
```

```python
builder = SchemaBuilder(schema_uri=False)
builder.add_object({"id": 1, "name": "Ada"})
builder.add_object({"id": 2, "active": True})
print(builder.to_schema())
```

```json
{
  "type": "object",
  "properties": {
    "id": {"type": "integer"},
    "name": {"type": "string"},
    "active": {"type": "boolean"}
  },
  "required": ["id"]
}
```

Run `oxiport-genson` or `python -m oxiport_genson` from the command line.
The [package page](https://oxiport.whoispasindu.workers.dev/tools/genson/) has the release details.

## Speed

| Operation | GenSON | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| List of 500 records | 1.37 ms | 0.194 ms | 7.1x |
| Nested API response | 0.452 ms | 0.0669 ms | 6.8x |
| One record with 100 fields | 0.185 ms | 0.0914 ms | 2x |
| 500 records, one `add_object` each | 1.34 ms | 0.874 ms | 1.5x |
| Small object, `add_object` and `to_schema` | 0.0074 ms | 0.0055 ms | 1.3x |
| `to_schema`, large schema | 1.17 ms | 0.933 ms | 1.3x |
| `add_schema`, seed schema | 3.48 ms | 3.53 ms | 0.98x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. `add_schema` stays in Python
and runs at the original's speed.

## Compatibility

The port keeps the Python classes and their state. Rust merges ordinary input and renders stock schema trees.
Python handles seed schemas, custom strategies, warnings, and errors. Wheels target CPython 3.10 and newer.
See [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/genson/COMPAT.md) for the Python paths.

The API, Python code, and tests come from [GenSON](https://github.com/wolverdude/genson) by Jon Wolverton and its
contributors. Both projects use the MIT license. The Rust dependency notices are in
`THIRD-PARTY-LICENSES.txt`.
