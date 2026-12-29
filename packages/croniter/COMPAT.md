# Compatibility with croniter 8.0.1

307 of 307 upstream tests pass on Windows, where 6 more are skipped, as they are for the original. `tests/upstream` holds
the tests of the croniter 8.0.1 release, and `tests/conftest.py` points their imports at the port.

Differential tests compare the port and the original on random and edge-case inputs.

## Known differences

- Python classes belong to `oxiport_croniter.croniter`. Pickles and tracebacks use that name.
- `__oxiport_version__` reports 0.1.0. The original package has no `__version__`.
- Other programs that import `croniter` still get the original package.
- Python on Windows cannot turn times before 1970 or after 3000 into local time. The port raises the same `OSError` as
  the original there.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guard checks replaced bindings and in-place edits to watched tables. An in-place edit to a function's `__code__`
  keeps its original binding.

## Python paths

The original Python code handles parsing for hashed and random expressions (`H`, `R`), `strict=True`,
`expand_from_start_time=True`, `#` and `W` day syntax, expressions longer than 999 characters, non-ASCII text, numbers
longer than 9 digits, `*` inside a list, and every expression that raises an error.

For date searches, Rust handles naive times, fixed-offset `datetime.timezone`, `dateutil.tz.tzutc`, and
`zoneinfo.ZoneInfo` when no daylight saving change is near. Near a clock change, and for `pytz`, `dateutil.tz.gettz`, or
custom time zone classes, Rust finds the matching wall clock time and the original Python code resolves the time zone.

Subclasses of `croniter`, subclasses of built-in types, replaced methods or constants, instance attributes that shadow
methods, and replaced `datetime` module classes (such as freezegun) use the original Python methods.

In programs with subinterpreters, the Rust extension runs in its home interpreter. Other interpreters use Python.
