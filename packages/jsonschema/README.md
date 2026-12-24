# oxiport-jsonschema

A drop-in replacement for [jsonschema](https://github.com/python-jsonschema/jsonschema) that checks valid data in Rust.
It has the same functions, classes, drafts, options, errors and messages.

The [website](https://oxiport.whoispasindu.workers.dev/tools/jsonschema/) shows every benchmark and the main differences.

```sh
pip install oxiport-jsonschema
```

```diff
-import jsonschema
+import oxiport_jsonschema as jsonschema
```

```python
schema = {"type": "object", "properties": {"price": {"type": "number"}}, "required": ["price"]}

jsonschema.validate({"price": 34.99}, schema)

validator = jsonschema.Draft202012Validator(schema)
validator.is_valid({"price": "free"})
# False
[error.message for error in validator.iter_errors({"price": "free"})]
# ["'free' is not of type 'number'"]
```

## Speed

| Operation | jsonschema | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `jsonschema.validate`, a small order | 3.86 ms | 0.167 ms | 23x |
| `check_schema`, draft 2020-12 | 3.58 ms | 0.156 ms | 23x |
| 400 dates and email addresses | 1.37 ms | 0.075 ms | 18x |
| `is_valid`, an order with 1,000 lines | 25.3 ms | 1.52 ms | 17x |
| `unevaluatedProperties` in 200 objects | 10.7 ms | 0.866 ms | 12x |
| `is_valid`, an order with 3 lines | 0.127 ms | 0.0132 ms | 9.6x |
| `check_schema`, draft 7 | 0.297 ms | 0.0319 ms | 9.3x |
| Make a validator and check a small order | 0.135 ms | 0.0165 ms | 8.2x |
| 1,000 lines with your own keyword | 25 ms | 3.1 ms | 8.1x |
| `iter_errors`, one mistake in 1,000 lines | 26.7 ms | 6.35 ms | 4.2x |
| `iter_errors`, 2 mistakes in a small order | 0.138 ms | 0.0347 ms | 4x |
| `is_valid` of one number | 0.00104 ms | 0.00104 ms | 1x |
| Start Python and import the library | 325 ms | 337 ms | 0.96x |

## How it works

Rust goes through the schema and the data together and finds the parts that are valid. The original Python code, which
is part of this package, then looks only at the rest and makes the errors. This is why messages, paths, order and
`best_match` are the same as before. Valid data gains the most, and data in which almost everything is wrong gains the
least.

All drafts from 3 to 2020-12 run in Rust, with `$ref`, `$dynamicRef`, `$recursiveRef`, `$anchor`, registries of
`referencing`, and the formats that need no other package. Keywords, types and formats of your own work too. The Python
code calls them, and Rust still checks what is around them.

Other packages import `jsonschema`. To use them with the port, let that name stand for it before you
import them:

```python
import importlib, sys
import oxiport_jsonschema

sys.modules["jsonschema"] = oxiport_jsonschema
for name in ("_format", "_keywords", "_legacy_keywords", "_types", "_utils", "exceptions", "protocols", "validators"):
    sys.modules[f"jsonschema.{name}"] = importlib.import_module(f"oxiport_jsonschema.{name}")
```

## Compatibility

All upstream tests of jsonschema 4.26.0 also pass here, unmodified, with the official JSON Schema Test Suite. Random
schemas, data, references and changed classes are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/jsonschema/COMPAT.md) lists the known differences.

The optional groups `format` and `format-nongpl` install the packages for more formats, as in the original.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [jsonschema](https://github.com/python-jsonschema/jsonschema) by Julian
Berman and contributors. The tests use the
[JSON Schema Test Suite](https://github.com/json-schema-org/JSON-Schema-Test-Suite).

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
