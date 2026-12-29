# Compatibility with python-dateutil 4.0.0

4,936 of 4,942 upstream tests pass. The other six cannot pass under a new package name. On Windows, 384 tests are skipped
and 17 are expected failures, as they are for the original. `tests/upstream` holds the tests of the python-dateutil 4.0.0
release, and `tests/conftest.py` points their `dateutil` imports at `oxiport_dateutil`. Differential tests compare the two libraries on random and edge-case inputs.

## Deselected upstream tests

Six tests in `tests/upstream/test_imports.py` check properties of the package name `dateutil` itself and cannot pass
under a renamed package. `tests/conftest.py` deselects them:

- `test_version_matches_distribution_metadata`: looks up `importlib.metadata.version("python-dateutil")`, which is the
  original distribution's name rather than `oxiport-python-dateutil`.
- `test_import_without_six`: spawns a fresh Python subprocess that runs `from dateutil import ...`, bypassing the test
  harness.
- `test_lazy_import_zoneinfo`, `test_import_zone_info_direct`, `test_import_zone_info_from` and
  `test_import_zone_info_star`: remove `dateutil` from `sys.modules` to see the deprecation warning again, which does
  not remove `oxiport_dateutil`. `tests/test_port.py` checks the same warning in new processes.

## Tests that depend on the system

The original fails these four tests on some systems too, so `tests/conftest.py` allows them to fail there:

- `test_gettz_link` for `Europe/Monaco` and `test_dst_matches_tzdata_zi`, with the system's time zone files. Ubuntu
  24.04 stores old links such as `Europe/Monaco` as zones of their own. Both tests pass with the `tzdata` package.
- `test_gettz_local_abbreviation_without_time_zone_data`, when the local time zone is UTC or GMT.
- `test_tzlocal_local_time_trim_colon`, when there is no `/etc/localtime`, as in Alpine's Docker images.

## Known differences

- Python classes belong to `oxiport_dateutil.*`. Pickles and tracebacks use that module name.
- `__version__` reports `4.0.0`. `__oxiport_version__` reports `0.1.0`.
- Other packages that import `dateutil` directly still load the original library if it is installed.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guards check replaced module and class bindings. An in-place edit to a function's `__code__` keeps its binding.

## Python paths

Time zone lookups (`tz.gettz`, `astimezone`), `tz`, `easter`, `rrulestr` and all class constructors stay in Python.

The four Rust paths decline and fall back to the original Python code for:

- `parser.parse`: subclasses of `parser`, `parserinfo`, `str`, `bool` or `datetime`; custom or modified `parserinfo`
  tables or non-empty `TZOFFSET`; bytes or streams; non-ASCII strings, NUL characters, strings of 1,000 characters or
  more, numbers with more than 15 digits, fractional hours or minutes, `inf`/`nan`, extra keyword arguments, and any
  parse or date error.
- `isoparser`: subclasses of `isoparser`, `str` or `bytes`; streams; non-ASCII `str`; non-bool `zero_as_utc`; and any
  invalid ISO-8601 input.
- `rrule._iter`: subclasses of `rrule`; unexpected instance attributes; `dtstart` or `_timeset` entries with `fold=1`;
  `interval < 1` or very large intervals; `byeaster` offsets outside `-80..250`; weekday `n` outside `-53..53`; and
  mid-iteration errors such as year 10000 overflow or invalid `MINUTELY`/`SECONDLY` combinations (Rust stops with
  `finished=False` and Python resumes from that point).
- `relativedelta`: subclasses of `relativedelta`, `weekday`, `date` or `datetime`; floats, bools or overflows; two
  datetimes with different `tzinfo` objects in `relativedelta(dt1, dt2)`; and non-empty `__dict__` on `__init__`.
- Any call when `datetime.datetime`, `datetime.date`, `datetime.time` or `datetime.timedelta` has been replaced (for
  example by `freezegun`), or when a watched library function, method or constant has been replaced.

In programs with subinterpreters, the Rust extension runs only in its home interpreter. Other interpreters use Python.
