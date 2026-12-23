# oxiport-json-repair

A drop-in replacement for [json-repair](https://github.com/mangiucugna/json_repair) with its parser written in Rust. It
has the same functions, arguments, logs and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/json-repair/) shows every benchmark and the main differences.

```sh
pip install oxiport-json-repair
```

```diff
-import json_repair
+import oxiport_json_repair as json_repair
```

```python
json_repair.loads("{name: 'Ann', \"tags\": [red, 'green',], age: 31")
# {'name': 'Ann', 'tags': ['red', 'green'], 'age': 31}

json_repair.repair_json('Here you go: ```json\n{"done": true, "items": [1, 2,\n```')
# '{"done": true, "items": [1, 2]}'
```

## Speed

| Operation | json-repair | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `load` of a file, missing quotes and commas | 10.8 ms | 0.204 ms | 53x |
| `loads` without any quotes | 5.74 ms | 0.121 ms | 47x |
| `loads` with single quotes | 8.95 ms | 0.295 ms | 30x |
| `loads` with missing quotes and commas | 4.62 ms | 0.206 ms | 22x |
| `repair_json` with missing quotes and commas | 4.63 ms | 0.213 ms | 22x |
| `repair_json` with `logging=True` | 4.92 ms | 0.261 ms | 19x |
| `loads` of text that is cut off | 3.81 ms | 0.259 ms | 15x |
| `loads` of a chat answer with JSON in it | 1.04 ms | 0.0862 ms | 12x |
| `loads` of 49 characters | 0.027 ms | 0.0035 ms | 7.7x |
| `repair_json` of valid JSON | 0.134 ms | 0.135 ms | 0.99x |
| `loads` of valid JSON | 0.0599 ms | 0.0625 ms | 0.96x |
| `loads` with a schema | 9.05 ms | 9.04 ms | 1x |
| Start Python and import the library | 164 ms | 163 ms | 1x |

The texts have 3 to 13 KB unless the table says otherwise. Measured on an Intel Core i5-13420H, Windows 11, CPython
3.12.15, json-repair 0.64.10, on Dec 24, 2026. Run `pytest bench` to measure it yourself. Both libraries ran on the same
processor cores, and the table shows the lower of two runs. Starting Python alone takes about 37 ms.

JSON that is already valid is read by Python's own fast `json` module with both libraries, and repairs with a `schema` use
the original Python code. Neither is faster here.

## Compatibility

All 552 upstream tests of json-repair 0.64.10 that test the results of the library also pass here, unmodified. Random
damaged JSON, options and files are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/json-repair/COMPAT.md) lists the known differences.

For repairs with a `schema`, install `oxiport-json-repair[schema]`.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the repair rules and the Python code come from [json-repair](https://github.com/mangiucugna/json_repair) by
Stefano Baccianella and contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
