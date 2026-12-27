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
| `load` of a file, missing quotes and commas | 9.97 ms | 0.197 ms | 51x |
| `loads` without any quotes | 5.4 ms | 0.122 ms | 44x |
| `loads` with single quotes | 8.34 ms | 0.283 ms | 29x |
| `loads` with missing quotes and commas | 4.34 ms | 0.199 ms | 22x |
| `repair_json` with missing quotes and commas | 4.35 ms | 0.204 ms | 21x |
| `repair_json` with `logging=True` | 4.5 ms | 0.246 ms | 18x |
| `loads` of text that is cut off | 3.52 ms | 0.251 ms | 14x |
| `loads` of a chat answer with JSON in it | 1 ms | 0.0843 ms | 12x |
| `loads` of 49 characters | 0.0267 ms | 0.0034 ms | 7.9x |
| `repair_json` of valid JSON | 0.125 ms | 0.127 ms | 0.99x |
| `loads` of valid JSON | 0.0601 ms | 0.0617 ms | 0.97x |
| `loads` with a schema | 8 ms | 7.97 ms | 1x |
| Start Python and import the library | 128 ms | 131 ms | 0.98x |

The texts have 3 to 13 KB unless the table says otherwise. Measured on an Intel Core i5-13420H, Windows 11, CPython
3.12.15, json-repair 0.64.11, on Dec 27, 2026. Run `pytest bench` to measure it yourself. Both libraries ran on the same
processor cores, and the table shows the lower of two runs. Starting Python alone takes about 37 ms.

JSON that is already valid is read by Python's own fast `json` module with both libraries, and repairs with a `schema` use
the original Python code. Neither is faster here.

## Compatibility

All 640 upstream tests of json-repair 0.64.11 that test the results of the library also pass here, unmodified. Random
damaged JSON, options and files are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/json-repair/COMPAT.md) lists the known differences.

For repairs with a `schema`, install `oxiport-json-repair[schema]`.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the repair rules and the Python code come from [json-repair](https://github.com/mangiucugna/json_repair) by
Stefano Baccianella and contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
