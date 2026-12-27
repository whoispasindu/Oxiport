# Compatibility with unidiff 1.0.1

The tests in `tests/upstream` come from the unidiff 1.0.1 release. The test fixture directs their imports to the port.
All 69 upstream tests pass on Python 3.9, 3.12, and 3.15. Python 3.15 reports deprecation warnings from the upstream
tests that use `codecs.open`. Differential tests compare the two libraries on the same inputs.

## Known differences

- Python classes belong to `oxiport_unidiff.patch`. Pickles and tracebacks use that name.
- `VERSION` and `__version__.__version__` report 1.0.1. `__oxiport_version__` reports 0.1.0.
- The command is named `oxiport-unidiff`. Other programs that import `unidiff` still get the original package.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guard checks replaced bindings. An in-place edit to a function's `__code__` keeps its original binding.

## Python paths

Subclasses, generators, other custom iterators, and changes to watched functions or constants use the original methods.
Custom streams can run Python code when they yield a line. The Python parser lets that code observe the patch and make
changes between lines. Lone surrogates, numbers outside Rust's range, uncommon codecs, and several rare header forms
also use the Python parser. Parse errors come from that parser. Source and target views of short hunks use Python.

In programs with subinterpreters, the Rust extension runs in its home interpreter. The other interpreters use Python.
