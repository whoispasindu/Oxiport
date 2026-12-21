# oxiport-json5

A drop-in replacement for [json5](https://github.com/dpranke/pyjson5) with its core written in Rust. It has the same
functions, classes, arguments, error messages and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/json5/) shows every benchmark and the main differences.

```sh
pip install oxiport-json5
```

```diff
-import json5
+import oxiport_json5 as json5
```

```python
data = json5.loads("{name: 'app', /* port */ port: 8080,}")
json5.dumps(data, indent=2)
```

The command-line tool is `oxiport-json5` or `python -m oxiport_json5`.

## Speed

| Operation | json5 | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Read a 26-line config with comments | 3.32 ms | 0.0048 ms | 692x |
| Read 30 KB of records | 393 ms | 0.464 ms | 848x |
| Read 25 KB of long strings | 104 ms | 0.0272 ms | 3822x |
| Read 1,000 numbers | 58.1 ms | 0.109 ms | 534x |
| Find the error in a broken config | 3.02 ms | 0.0039 ms | 775x |
| Write the config with indent=2 | 0.0362 ms | 0.0064 ms | 5.7x |
| Write 212 records | 3.51 ms | 0.409 ms | 8.6x |
| Write 100 strings with PREFER_SINGLE | 0.418 ms | 0.0141 ms | 30x |
| Write 100 records with dates and default=str | 0.778 ms | 0.286 ms | 2.7x |
| Write 200 OrderedDicts | 0.985 ms | 0.142 ms | 6.9x |
| Start Python and read the config | 88.6 ms | 87 ms | 1x |
| Write one number | 0.001 ms | 0.0014 ms | 0.71x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, json5 0.17.3, on Dec 21, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. Starting
Python alone takes about 50 ms.

Writing a single number or a very short string takes about one microsecond longer than before. Objects other than `str`,
`int`, `float`, `bool`, `None`, `dict`, `OrderedDict`, `defaultdict`, `list` and `tuple` go through the original Python
code one by one, and so do subclasses of `JSON5Encoder`, so they gain little or nothing.

## Compatibility

All 79 upstream tests of json5 0.17.3 pass unmodified. Random documents, broken documents and Python objects are also
compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/json5/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API and the fallback code come from [json5](https://github.com/dpranke/pyjson5) by Dirk Pranke and
contributors, copyright Google Inc.

Released under the Apache-2.0 license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
