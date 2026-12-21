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
| Split one query | 0.412 ms | 0.0062 ms | 66x |
| Split a script of 100 queries | 44.5 ms | 0.252 ms | 177x |
| Format one query | 1.68 ms | 0.029 ms | 58x |
| Format a script of 100 queries | 182 ms | 2.29 ms | 79x |
| Format an INSERT with 500 rows | 96.5 ms | 2.35 ms | 41x |
| Upper-case the keywords of one query | 0.441 ms | 0.0089 ms | 50x |
| Upper-case the keywords of 100 queries | 48.8 ms | 0.288 ms | 170x |
| Parse one query | 1.35 ms | 0.0462 ms | 29x |
| Parse a script of 100 queries | 136 ms | 6.25 ms | 22x |
| List the tokens of 100 queries | 32.4 ms | 1.29 ms | 25x |
| Upper-case a name with ö (Python code) | 0.0483 ms | 0.028 ms | 1.7x |
| Start Python and import the library | 131 ms | 134 ms | 1x |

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
