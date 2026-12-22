# oxiport-sqlparse

A drop-in replacement for [sqlparse](https://github.com/andialbrecht/sqlparse) with its core written in Rust. It has the
same functions, classes, arguments, error messages and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/sqlparse/) shows every benchmark and the main differences.

```sh
pip install oxiport-sqlparse
```

```diff
-import sqlparse
+import oxiport_sqlparse as sqlparse
```

```python
sqlparse.split("select 1; select 2;")
sqlparse.format("select a, b from t where a = 1", reindent=True, keyword_case="upper")
statement = sqlparse.parse("select a, b from t")[0]
```

The command-line tool is `oxiport-sqlformat` or `python -m oxiport_sqlparse`.

sqlparse 0.6.1 is the last release of the original: its author has ended maintenance. This package keeps the behaviour of
that release.

## Speed

| Operation | sqlparse | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Split one query | 0.417 ms | 0.0076 ms | 55x |
| Split a script of 100 queries | 47.3 ms | 0.257 ms | 184x |
| Format one query | 1.69 ms | 0.0341 ms | 49x |
| Format a script of 100 queries | 179 ms | 2.38 ms | 75x |
| Format an INSERT with 500 rows | 97.2 ms | 1.62 ms | 60x |
| Upper-case the keywords of one query | 0.434 ms | 0.0132 ms | 33x |
| Upper-case the keywords of 100 queries | 47.9 ms | 0.307 ms | 156x |
| Parse one query | 1.31 ms | 0.0483 ms | 27x |
| Parse a script of 100 queries | 139 ms | 6.4 ms | 22x |
| List the tokens of 100 queries | 32.7 ms | 1.27 ms | 26x |
| Upper-case a name with ö (Python code) | 0.0484 ms | 0.0343 ms | 1.4x |
| Start Python and import the library | 126 ms | 131 ms | 1x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, sqlparse 0.6.1, on Dec 22, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. Starting
Python alone takes about 50 ms.

`parse` gains less than the others because it still has to build a Python object for every token. Some unusual input goes
through the original Python code at about its speed. COMPAT.md lists those cases.

## Compatibility

All 538 passing upstream tests of sqlparse 0.6.1 also pass here, unmodified. Random SQL and random options are also
compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/sqlparse/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer.

## Credits and license

The API and the Python code come from [sqlparse](https://github.com/andialbrecht/sqlparse) by Andi Albrecht and
contributors.

Released under the BSD-3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
