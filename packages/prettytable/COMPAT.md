# Compatibility with prettytable 3.19.0

The 342 upstream tests pass unmodified on CPython 3.11, 3.12 and 3.15. The test harness points upstream imports at the
port. The release includes all fixtures used by those tests.

## Known differences

- Classes live in `oxiport_prettytable`. Tracebacks and pickles use that module name.
- `__version__` is 3.19.0. `__oxiport_version__` is 0.1.0.
- Replacing guarded methods, properties or functions sends the affected call through Python. Editing a function's
  `__code__` in place or replacing a built-in can bypass that check.
- Debuggers and profilers see the Python hooks. Rust bypasses the internal Python width cache for printable ASCII,
  so the private cache's counters can differ.

Pickle protocols 2 and higher can raise `AttributeError` during a round trip in both libraries. The unpickler may set
dictionary items before restoring `ObservableDict.callback`. Protocol 1 works when the table's values and callbacks
are picklable. The default table uses lambdas that the standard pickler cannot save.

Wrapped terminal hyperlinks can get fresh IDs from `wcwidth` on each render. The port uses the same generator.
Comparison tests normalize these IDs and also test the order in which IDs are requested.

## Python paths

- `ColorTable`, user subclasses, custom formatters, unusual cell values, numbers outside Rust's range and strings
  with lone surrogates.
- Table factories, JSON output, individual row insertion and batches that infer field names.
- CSV writer options beyond the default dialect and ordinary one-character delimiters.
- Interpreters that cannot use the Rust library use the bundled Python code.
